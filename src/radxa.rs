// Wireless CarPlay bridge board (Radxa ZERO 3W, Radxa OS): get it ready with clicks.
//   radxa-sd     after flashing Radxa OS: put the home Wi-Fi + SSH + name into the card's first-boot file (/config)
//   radxa-setup  board on the home Wi-Fi (or on the laptop's USB): install the upstream bridge + nbt-light, it
//                finishes by itself and restarts as the car's CarPlay Wi-Fi
//   radxa-check  read-only status (home Wi-Fi, laptop USB at 10.42.0.1, or the car Wi-Fi)
// Scripts: the package's radxa/ scripts (GPL-3.0, their own headers kept) unchanged + radxa/nbt-light.sh (ours).
use crate::radxa_card::{edit_before, wifi_ok};
use crate::radxa_diag::{bluetooth_name, sudo, todo as board_todo, NAME, SCRIPT};
use crate::{Nbt, Opts, R};
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::time::Duration;

pub use crate::radxa_setup::IMAGE;

fn sd_dirs() -> Vec<PathBuf> {
    if let Ok(d) = std::env::var("NBT_SD_DIR") {
        return Some(PathBuf::from(d)).filter(|d| d.is_dir()).into_iter().collect();
    }
    ('D'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).filter(|p| p.join("config.txt").exists() && (p.join("before.txt").exists() || p.join("hw_intfc.conf").exists())).collect()
}

/// Make SD card: the Radxa's system onto the card (erases it), then the Wi-Fi like Prepare SD card
fn make_sd(o: &Opts) -> R<()> {
    // a Wi-Fi name that cannot work is said before anything is erased
    let (ssid, pass) = (o.wifi.clone().unwrap_or_default(), std::env::var("NBT_WIFI_PASSWORD").unwrap_or_default());
    wifi_ok(&ssid, &pass)?;
    crate::sdcard::make(o, &ssid, &pass)?;
    ready(&ssid);
    Ok(())
}

fn ready(ssid: &str) {
    println!("SD card ready: first start joins \"{ssid}\", turns SSH on, name {NAME}.");
    println!("Next: SD card into the Radxa, power it (laptop USB or a phone charger, USB-C port marked OTG), wait 3 minutes, then Set up Radxa.");
}

fn prepare_sd(o: &Opts) -> R<()> {
    let ssid = o.wifi.clone().unwrap_or_default();
    let pass = std::env::var("NBT_WIFI_PASSWORD").unwrap_or_default();
    wifi_ok(&ssid, &pass)?;
    let dirs = sd_dirs();
    let dir = match dirs.as_slice() {
        [d] => d.clone(),
        [] => {
            // the usual case: Windows gives this partition no drive letter
            crate::sdcard::wifi(&ssid, &pass)?;
            ready(&ssid);
            return Ok(());
        }
        _ => return Err(format!("More than one Radxa SD card is in this laptop ({}): leave only one in.", dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", "))),
    };
    let before = dir.join("before.txt");
    let text = std::fs::read_to_string(&before).map_err(|_| format!("{} has no before.txt: this card already started once. Click Make SD card.", dir.display()))?;
    std::fs::write(&before, edit_before(&text, &ssid, &pass)).map_err(|e| format!("Cannot write {}: {e} (card write-protected?)", before.display()))?;
    ready(&ssid);
    Ok(())
}

/// the SSH hello line, if a server answers
fn banner(host: &str, port: u16, ms: u64) -> Option<String> {
    let addr = (host, port).to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(ms)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).ok()?;
    let b = String::from_utf8_lossy(&buf[..n]).into_owned();
    b.starts_with("SSH-").then_some(b)
}

/// Debian SSH servers on this laptop's home network (/24 of the address the laptop goes out with)
fn scan(port: u16) -> Vec<String> {
    let Some(me) = UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| s.connect("192.0.2.1:9").ok().and(s.local_addr().ok())) else { return vec![] };
    let std::net::IpAddr::V4(ip) = me.ip() else { return vec![] };
    if !ip.is_private() {
        return vec![];
    }
    let o = ip.octets();
    let threads: Vec<_> = (1..=254u8)
        .filter(|&d| d != o[3])
        .map(|d| {
            let h = format!("{}.{}.{}.{d}", o[0], o[1], o[2]);
            std::thread::spawn(move || banner(&h, port, 400).filter(|b| b.contains("Debian")).map(|_| h))
        })
        .collect();
    threads.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
}

fn radxa_password() -> String {
    std::env::var("NBT_RADXA_PASSWORD").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "rock".into())
}

fn connect(o: &Opts) -> R<(Nbt, String)> {
    let pw = radxa_password();
    let mut hosts: Vec<String> = if o.host_given {
        vec![o.host.clone()]
    } else {
        // laptop USB (the board's own network) first, then its names on the home Wi-Fi
        vec!["10.42.0.1".into(), format!("{NAME}.local"), "radxa-zero3.local".into()]
    };
    let mut tried: Vec<String> = Vec::new();
    for round in 0..2 {
        if round == 1 {
            if o.host_given {
                break;
            }
            println!("Looking for the Radxa on this network ...");
            hosts = scan(o.port);
        }
        for h in &hosts {
            if tried.contains(h) || banner(h, o.port, 1500).is_none() {
                continue;
            }
            tried.push(h.clone());
            match Nbt::connect(h, o.port, "rock", &pw, &o.host_key) {
                Ok(n) => {
                    println!("Radxa found at {h}");
                    return Ok((n, h.clone()));
                }
                Err(e) if e.starts_with("Login failed") || e.starts_with(crate::KEY_MISMATCH) => continue, // another Debian machine
                Err(e) => return Err(e),
            }
        }
    }
    Err(if tried.is_empty() {
        "No Radxa found. Same Wi-Fi as this laptop (the one put on the SD card), or its OTG port on this laptop's USB? Give it 3 minutes after power-on.".into()
    } else {
        format!("Found SSH at {} but user rock did not log in (password changed?).", tried.join(", "))
    })
}

fn setup(o: &Opts) -> R<()> {
    let (r, host) = connect(o)?;
    crate::radxa_setup::run(&r, &radxa_password(), &host, o.host_given, &mut |l| println!("{l}")).map(|_| ())
}

fn check(o: &Opts) -> R<()> {
    let (r, host) = connect(o)?;
    let pw = radxa_password();
    let out = r.read(&sudo(&pw, SCRIPT))?;
    println!("Radxa at {host}\n{out}");
    let todo = board_todo(&out);
    // the name the iPhone lists: what Bluetooth itself says (the host name or main.conf's), not a guess
    let bt = bluetooth_name(&out);
    if todo.is_empty() {
        println!("All good: plugged into the NBT, pair the iPhone with \"{bt}\" once (Settings > Bluetooth) and CarPlay starts by itself.");
    } else {
        println!("To do:\n{}", todo.iter().map(|t| format!("  - {t}")).collect::<Vec<_>>().join("\n"));
    }
    Ok(())
}

pub fn run(o: &Opts) -> R<()> {
    match o.action.as_str() {
        "radxa-make" => make_sd(o),
        "radxa-sd" => prepare_sd(o),
        "radxa-setup" => setup(o),
        _ => check(o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
