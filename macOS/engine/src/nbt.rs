//! The Mac side of the SSH link to a head unit: the same handshake settings, login and exec as the Windows installer
//! (../../src/ssh_profiles.rs), over a plain TCP connection to the address the user chose.
use crate::ssh_profiles::{exec, login, ssh_config, Client, LINK, SSH_PROFILES};
use crate::R;
use russh::client;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

pub(crate) struct Nbt {
    rt: tokio::runtime::Runtime,
    h: client::Handle<Client>,
}

impl Nbt {
    pub(crate) fn connect(host: &str, port: u16, user: &str, password: &str, host_key: &str) -> R<Nbt> {
        let addr = (host, port).to_socket_addrs().map_err(|e| format!("Bad address {host}: {e}"))?.next().ok_or("bad address")?;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let mut last = String::new();
        let mut handle = None;
        for profile in 0..SSH_PROFILES {
            let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(20))
                .map_err(|e| format!("No connection to {host}:{port} ({e}). Cable, IP address and ignition?"))?;
            let _ = tcp.set_nodelay(true);
            tcp.set_nonblocking(true).map_err(|e| e.to_string())?;
            let (rejection, seen) = (Arc::new(std::sync::OnceLock::new()), Arc::new(std::sync::OnceLock::new()));
            let verifier = Client { expected: host_key.trim().to_owned(), rejection: rejection.clone(), seen };
            let got = rt.block_on(async {
                let tcp = tokio::net::TcpStream::from_std(tcp).map_err(|e| e.to_string())?;
                tokio::time::timeout(Duration::from_secs(60), client::connect_stream(Arc::new(ssh_config(profile)), tcp, verifier))
                    .await
                    .map_err(|_| format!("{LINK} (SSH handshake timed out)"))?
                    .map_err(|e| format!("SSH handshake failed: {e}"))
            });
            if let Some(reason) = rejection.get() {
                return Err(reason.clone());
            }
            match got {
                Ok(h) => {
                    handle = Some(h);
                    break;
                }
                Err(e) if e.starts_with("SSH handshake failed") => last = e,
                Err(e) => return Err(e),
            }
        }
        let Some(mut h) = handle else {
            return Err(format!("{last}. No SSH settings matched the head unit."));
        };
        if !rt.block_on(login(&mut h, user, password))? {
            return Err("Login failed: the head unit did not accept this root password. Use the one that came with the unit's SSH unlock.".into());
        }
        Ok(Nbt { rt, h })
    }

    pub(crate) fn run(&self, cmd: &str, stdin: &[u8], check: bool) -> R<(i32, Vec<u8>)> {
        self.run_t(cmd, stdin, check, 180)
    }

    pub(crate) fn run_t(&self, cmd: &str, stdin: &[u8], check: bool, secs: u64) -> R<(i32, Vec<u8>)> {
        let (code, out, err) = self.rt.block_on(exec(&self.h, cmd, stdin, secs))?;
        if check && code != 0 {
            let msg = String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).into_owned();
            return Err(format!("Command failed ({code}): {cmd}\n{}", msg.trim()));
        }
        Ok((code, out))
    }

    pub(crate) fn read(&self, cmd: &str) -> R<String> {
        Ok(String::from_utf8_lossy(&self.run(cmd, b"", false)?.1).into_owned())
    }
}
