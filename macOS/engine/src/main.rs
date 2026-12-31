use nix::ifaddrs::getifaddrs;
use nix::net::if_::InterfaceFlags;
use serde_json::{json, Value};
use std::io::{self, Read};

fn link(name: &str) -> io::Result<Value> {
    let mut state = "missing";
    let mut ipv4 = false;
    let mut local = false;
    let mut stack = false;
    for interface in getifaddrs()? {
        let address = interface
            .address
            .as_ref()
            .and_then(|a| a.as_sockaddr_in())
            .map(|a| a.ip());
        if address.is_some() && interface.flags.contains(InterfaceFlags::IFF_UP) {
            stack = true;
        }
        if interface.interface_name != name {
            continue;
        }
        state = if interface
            .flags
            .contains(InterfaceFlags::IFF_UP | InterfaceFlags::IFF_RUNNING)
        {
            "up"
        } else {
            "down"
        };
        if let Some(ip) = address {
            ipv4 |= !ip.is_unspecified();
            local |= ip.is_link_local();
        }
    }
    Ok(json!({"state":state,"ipv4":ipv4,"linkLocal":local,"stack":stack}))
}

fn main() -> io::Result<()> {
    let mut data = Vec::new();
    io::stdin()
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut data)?;
    if data.len() > 32 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let result = match std::env::args().nth(1).as_deref() {
        Some("inspect") => inspect(data)?,
        Some("link") => link(std::str::from_utf8(&data).map_err(|_| io::ErrorKind::InvalidInput)?)?,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    println!("{result}");
    Ok(())
}

#[path = "../../../src/diagnostics.rs"]
#[allow(dead_code)]
mod diagnostics;
#[path = "../../../src/unit_kind.rs"]
#[allow(dead_code)]
mod unit_kind;

fn load_logs(data: Vec<u8>) -> io::Result<String> {
    if !data.starts_with(b"PK") {
        return String::from_utf8(data).map_err(|_| io::ErrorKind::InvalidData.into());
    }
    let mut archive = zip::ZipArchive::new(io::Cursor::new(data))?;
    if archive.len() > 512 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut selected = std::collections::BTreeMap::new();
    for (index, path) in archive.file_names().enumerate() {
        let path = path?;
        let name = path.rsplit('/').next().unwrap();
        if path.contains("logs.prev/") {
            continue;
        }
        let (key, seq) = match name {
            "overview.txt" | "slog.txt" | "knob.log" | "status.txt" => (name, 0u64),
            _ => {
                let Some((kind, n)) = name.strip_suffix(".log").and_then(|s| s.split_once('-'))
                else {
                    continue;
                };
                if !matches!(kind, "capture" | "carplay") {
                    continue;
                }
                let Ok(n) = n.parse() else { continue };
                (kind, n)
            }
        };
        let current = selected.entry(key.to_owned()).or_insert((seq, index));
        if seq > current.0 {
            *current = (seq, index)
        }
    }
    let mut bytes = Vec::new();
    const LIMIT: usize = 32 * 1024 * 1024;
    for (_, index) in selected.into_values() {
        bytes.push(b'\n');
        archive
            .by_index(index)?
            .take((LIMIT + 1 - bytes.len()) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn inspect(data: Vec<u8>) -> io::Result<Value> {
    use diagnostics::*;
    let log = load_logs(data)?;
    let mut findings = Vec::<String>::new();
    if let Some(unit) = unit_kind::unit_kind(&log) {
        findings.push(format!("Unit pattern in log • {unit:?}"));
    } else if log.lines().any(|l| l.starts_with("QNX ")) {
        findings.push("QNX system information present".into());
    }
    let mut storage = false;
    for line in log.lines() {
        if line.starts_with("Filesystem") {
            storage = line.contains("1024-blocks") || line.contains("1K-blocks");
            continue;
        }
        if !storage {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().take(6).collect();
        if fields.len() != 6 || !fields[4].ends_with('%') {
            storage = false;
            continue;
        }
        if fields[5] == "/" || line.split_whitespace().last() == Some("/") {
            if let Some(kb) = parse_df_avail(&fields.join(" ")) {
                findings.push(format!("Root volume • {kb} KiB available"));
                break;
            }
        }
    }
    let errors = log.matches("Error on Control Transfer").count();
    if errors > 0 {
        findings.push(format!("USB control transfer errors • {errors}"))
    }
    if log.contains("acp:") || log.contains("iPhone") || iphone_hint(&log, 0).is_some() {
        if let Some(h) = iphone_hint(&log, errors) {
            findings.push(format!("CarPlay • {}", h.split(':').next().unwrap()));
        }
    }
    if let Some(h) = android_hint(&log, &log, 0) {
        findings.push(format!("Android Auto • {}", h.split(':').next().unwrap()));
    }
    if knob_hint(&log).is_some() {
        findings.push("iDrive • Controller link problem recorded".into());
    } else if knob_state(&log).is_some_and(|(_, state)| state == "up") {
        findings.push("iDrive • Controller link reported up".into());
    }
    Ok(json!({"findings":findings}))
}
