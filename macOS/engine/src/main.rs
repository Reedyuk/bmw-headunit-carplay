mod recovery;
#[path = "../../../src/unit_probe.rs"]
#[allow(dead_code)]
mod unit_probe;
#[path = "../../../src/ssh_profiles.rs"]
#[allow(dead_code)]
mod ssh_profiles;
#[path = "../../../src/evo_ops.rs"]
#[allow(dead_code)]
mod evo_ops;
#[path = "../../../src/radxa_card.rs"]
#[allow(dead_code)]
mod radxa_card;
#[path = "../../../src/radxa_diag.rs"]
#[allow(dead_code)]
mod radxa_diag;
#[path = "../../../src/card_image.rs"]
#[allow(dead_code)]
mod card_image;
#[path = "../../../src/radxa_setup.rs"]
#[allow(dead_code)]
mod radxa_setup;
mod disk_write;
mod media;
mod radxa;
mod nbt;
mod unit;
#[cfg(test)]
mod unit_tests;
pub(crate) use nbt::Nbt;
pub(crate) use ssh_profiles::LINK;
pub(crate) use unit_probe::{safe_name, sha256_hex};
pub(crate) type R<T> = Result<T, String>;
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

/// Stable automation contract: 0 result printed, 2 unknown or missing action, 3 input rejected or unreadable, 4 local interface read failed.
/// Input arrives on stdin only, so no argument ever carries a secret or a path.
fn main() {
    let action = std::env::args().nth(1);
    if !matches!(action.as_deref(), Some("inspect" | "link" | "unit" | "media" | "radxa" | "radxa-card" | "radxa-setup" | "media-restore" | "radxa-make")) {
        std::process::exit(2);
    }
    let mut data = Vec::new();
    if io::stdin().take(32 * 1024 * 1024 + 1).read_to_end(&mut data).is_err() || data.len() > 32 * 1024 * 1024 {
        std::process::exit(3);
    }
    let result = match action.as_deref() {
        Some("inspect") => inspect(data).map_err(|_| 3),
        Some("media") => std::str::from_utf8(&data).map_err(|_| 3).and_then(|xml| media::list(xml).map_err(|_| 3)),
        Some("radxa-card") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| radxa::card(&r)),
        Some("radxa") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| match radxa::board(&r) {
            Ok(v) => Ok(json!({"ok": true, "result": v})),
            Err((3, _)) => Err(3),
            Err((_, message)) => Ok(json!({"ok": false, "error": message})),
        }),
        Some("radxa-setup") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| match radxa::setup(&r) {
            Ok(v) => Ok(json!({"ok": true, "result": v})),
            Err((3, _)) => Err(3),
            Err((_, message)) => Ok(json!({"ok": false, "error": message})),
        }),
        Some("media-restore") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| match disk_write::restore(&disk_write::System, &r) {
            Ok(v) => Ok(json!({"ok": true, "result": v})),
            Err(message) => Ok(json!({"ok": false, "error": message})),
        }),
        Some("radxa-make") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| {
            let mut progress = |line: &str| eprintln!("{line}");
            match disk_write::make(&disk_write::System, &r, &disk_write::Image::official(), &mut progress) {
                Ok(v) => Ok(json!({"ok": true, "result": v})),
                Err(message) => Ok(json!({"ok": false, "error": message})),
            }
        }),
        Some("unit") => serde_json::from_slice::<Value>(&data).map_err(|_| 3).and_then(|r| match unit::run(&r) {
            Ok(v) => Ok(json!({"ok": true, "result": v})),
            Err((3, _)) => Err(3),
            Err((_, message)) => Ok(json!({"ok": false, "error": message})),
        }),
        _ => std::str::from_utf8(&data)
            .map_err(|_| 3)
            .and_then(|name| link(name).map_err(|_| 4)),
    };
    match result {
        Ok(value) if action.as_deref() == Some("unit") => println!("RESULT {value}"),
        Ok(value) => println!("{value}"),
        Err(code) => std::process::exit(code),
    }
}

#[path = "../../../src/diagnostics.rs"]
#[allow(dead_code)]
mod diagnostics;
#[path = "../../../src/unit_kind.rs"]
#[allow(dead_code)]
mod unit_kind;

use std::collections::BTreeMap;

fn load_logs(data: Vec<u8>) -> io::Result<BTreeMap<String, String>> {
    let mut logs = BTreeMap::new();
    if !data.starts_with(b"PK") {
        logs.insert(
            "plain".into(),
            String::from_utf8(data).map_err(|_| io::ErrorKind::InvalidData)?,
        );
        return Ok(logs);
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
    let mut remaining = 32 * 1024 * 1024;
    for (key, (_, index)) in selected {
        let mut bytes = Vec::new();
        archive
            .by_index(index)?
            .take(remaining + 1)
            .read_to_end(&mut bytes)?;
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or(io::ErrorKind::InvalidData)?;
        logs.insert(key, String::from_utf8_lossy(&bytes).into_owned());
    }
    Ok(logs)
}

fn inspect(data: Vec<u8>) -> io::Result<Value> {
    use diagnostics::*;
    let logs = load_logs(data)?;
    let source = |key: &str| {
        logs.get(key)
            .or_else(|| logs.get("plain"))
            .map(String::as_str)
            .unwrap_or_default()
    };
    let log = source("overview.txt");
    let mut findings = Vec::<String>::new();
    if let Some(error) = logs
        .get("plain")
        .and_then(|text| recovery::windows_error(text))
    {
        findings.push(error.into());
    }
    if let Some(unit) = unit_kind::unit_kind(log) {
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
    let errors = source("slog.txt")
        .matches("Error on Control Transfer")
        .count();
    if errors > 0 {
        findings.push(format!("USB control transfer errors • {errors}"))
    }
    let phone = source("carplay");
    if logs.contains_key("carplay")
        || phone.contains("acp:")
        || phone.contains("iPhone")
        || iphone_hint(phone, 0).is_some()
    {
        if let Some(h) = iphone_hint(phone, errors) {
            findings.push(format!("CarPlay • {}", recovery::phone_advice(h)));
        }
    }
    let steps = source("capture");
    let status = source("status.txt");
    if steps.contains("AA_STEP")
        || steps.contains("Protocol refused")
        || status.contains("replug_required")
        || status.contains("unsupported_device")
    {
        if let Some(h) = android_hint(steps, status, errors) {
            findings.push(format!("Android Auto • {}", recovery::phone_advice(h)));
        }
    }
    let knob = source("knob.log");
    if knob_hint(knob).is_some() {
        findings.push("iDrive • Controller link problem recorded".into());
    } else if knob_state(knob).is_some_and(|(_, state)| state == "up") {
        findings.push("iDrive • Controller link reported up".into());
    }
    Ok(json!({"findings":findings}))
}
