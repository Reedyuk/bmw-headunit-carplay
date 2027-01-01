//! The SSH side both apps share: the head unit's host-key check, the SSH settings tried in turn, the login and one exec.
use russh::{cipher, client, kex, mac, ChannelMsg, Preferred};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;

/// the start of the error when the head unit's SSH key is not the one given
pub(crate) const KEY_MISMATCH: &str = "Not the head unit expected: its SSH key differs:";
pub(crate) const LINK: &str = "Link lost";

pub(crate) struct Client {
    pub(crate) expected: String,                         // the SHA256 fingerprint given (--host-key / NBT_HOST_KEY / the window), or empty
    pub(crate) rejection: Arc<std::sync::OnceLock<String>>,
    pub(crate) seen: Arc<std::sync::OnceLock<String>>,   // the fingerprint the head unit showed
}

impl client::Handler for Client {
    type Error = russh::Error;
    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let observed = key.public_key().fingerprint(russh::keys::HashAlg::Sha256).to_string();
        let _ = self.seen.set(observed.clone());
        // a fingerprint given is checked before any password is sent; none given: taken, and shown so it can be pinned next time
        if self.expected.is_empty() || observed == self.expected {
            return Ok(true);
        }
        let _ = self.rejection.set(format!("{KEY_MISMATCH} it shows {observed}, the one given is {}. Login stopped before the password was sent.", self.expected));
        Ok(false)
    }
}

/// SSH settings, tried in turn until the head unit accepts one (other units may differ):
///   0  modern + old fixed groups, no group exchange (car 2026-12-15, port 31: the NBT answered group exchange with a
///      1024-bit group, which russh refuses: "Key exchange init failed")
///   1  only what old OpenSSH / dropbear speak (SHA-1 groups, ssh-rsa / ssh-dss, CBC / 3DES, hmac-sha1)
///   2  russh's defaults (group exchange included) for a unit that offers nothing else
pub(crate) const SSH_PROFILES: usize = 3;
pub(crate) fn ssh_config(profile: usize) -> client::Config {
    let d = Preferred::default();
    fn plus<T: Clone + PartialEq>(base: &[T], old: &[T]) -> Vec<T> {
        let mut v = base.to_vec();
        v.extend(old.iter().filter(|o| !base.contains(o)).cloned());
        v
    }
    let old_kex = [kex::DH_G14_SHA1, kex::DH_G1_SHA1];
    let old_key = [russh::keys::Algorithm::Rsa { hash: None }, russh::keys::Algorithm::Dsa];
    let old_cipher = [cipher::AES_128_CTR, cipher::AES_192_CTR, cipher::AES_256_CTR, cipher::AES_128_CBC, cipher::AES_192_CBC, cipher::AES_256_CBC, cipher::TRIPLE_DES_CBC];
    let old_mac = [mac::HMAC_SHA1, mac::HMAC_SHA256, mac::HMAC_SHA512];
    let preferred = match profile {
        0 => {
            let modern: Vec<_> = d.kex.iter().filter(|k| **k != kex::DH_GEX_SHA256 && **k != kex::DH_GEX_SHA1).cloned().collect();
            Preferred {
                kex: Cow::Owned(plus(&modern, &old_kex)),
                key: Cow::Owned(plus(&d.key, &old_key)),
                cipher: Cow::Owned(plus(&d.cipher, &old_cipher)),
                mac: Cow::Owned(plus(&d.mac, &old_mac)),
                ..d
            }
        }
        1 => Preferred {
            kex: Cow::Owned(old_kex.to_vec()),
            key: Cow::Owned(old_key.to_vec()),
            cipher: Cow::Owned(old_cipher.to_vec()),
            mac: Cow::Owned(old_mac.to_vec()),
            ..d
        },
        _ => Preferred {
            kex: Cow::Owned(plus(&d.kex, &old_kex)),
            key: Cow::Owned(plus(&d.key, &old_key)),
            cipher: Cow::Owned(plus(&d.cipher, &old_cipher)),
            mac: Cow::Owned(plus(&d.mac, &old_mac)),
            ..d
        },
    };
    client::Config {
        inactivity_timeout: Some(Duration::from_secs(150)),
        keepalive_interval: Some(Duration::from_secs(15)),
        preferred,
        ..Default::default()
    }
}


/// the root login: the password, else the "none" login (an NBT EVO after its SSH unlock), else keyboard-interactive
pub(crate) async fn login(h: &mut client::Handle<Client>, user: &str, password: &str) -> Result<bool, String> {
    let mut ok = h.authenticate_password(user, password).await.map_err(|e| format!("{LINK} (login: {e})"))?.success();
            if !ok {
                // no root password at all (an NBT EVO after its SSH unlock): the "none" login
                ok = h.authenticate_none(user).await.map(|r| r.success()).unwrap_or(false);
            }
            if !ok {
                // some sshd builds take the password only as "keyboard-interactive": answer each prompt with it
                use russh::client::KeyboardInteractiveAuthResponse as K;
                if let Ok(mut r) = h.authenticate_keyboard_interactive_start(user, None::<String>).await {
                    for _ in 0..4 {
                        match r {
                            K::Success => { ok = true; break; }
                            K::InfoRequest { ref prompts, .. } => {
                                let answers = vec![password.to_string(); prompts.len()];
                                match h.authenticate_keyboard_interactive_respond(answers).await { Ok(n) => r = n, Err(_) => break }
                            }
                            K::Failure { .. } => break,
                        }
                    }
                }
            }
    Ok(ok)
}

/// one command on its own channel; (exit code, stdout, stderr). Done when the channel closes, not at the exit status.
pub(crate) async fn exec(h: &client::Handle<Client>, cmd: &str, stdin: &[u8], secs: u64) -> Result<(i32, Vec<u8>, Vec<u8>), String> {
    tokio::time::timeout(Duration::from_secs(secs), async {
                let link = |what: &str, e: russh::Error| format!("{LINK} ({what}: {e})");
                let mut ch = h.channel_open_session().await.map_err(|e| link("open", e))?;
                // an sshd started by an unlock tool may come with a bare PATH: the system's folders first
                // the HU Tool stick's SSH on an F10 NBT has PATH=/usr/bin:/bin:/usr/sbin:/sbin and no `head`; the unit's
                // own login adds /boot/bin and /opt/sys/bin (added last: the tools found first stay the same)
                let cmd = format!("PATH=/bin:/usr/bin:/sbin:/usr/sbin:/proc/boot:$PATH:/boot/bin:/opt/sys/bin; export PATH; {cmd}");
                ch.exec(true, cmd.as_str()).await.map_err(|e| link("exec", e))?;
                if !stdin.is_empty() {
                    ch.data(stdin).await.map_err(|e| link("send", e))?;
                }
                ch.eof().await.map_err(|e| link("eof", e))?;
                let (mut out, mut err, mut code) = (Vec::new(), Vec::new(), None);
                // done when the channel closes, not at the exit status: output can still follow it
                while let Some(msg) = ch.wait().await {
                    match msg {
                        ChannelMsg::Data { ref data } => out.extend_from_slice(data),
                        ChannelMsg::ExtendedData { ref data, .. } => err.extend_from_slice(data),
                        ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                        _ => {}
                    }
                }
                let code = code.ok_or_else(|| format!("{LINK} (no exit status)"))?;
        Ok::<_, String>((code as i32, out, err))
    })
    .await
    .map_err(|_| format!("{LINK} (timeout: {cmd})"))?
}
