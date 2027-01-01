//! `radxa` (read-only board diagnostics over SSH) and `radxa-card` (read-only check of a prepared card's first-boot file).
//! Neither changes anything: the board gets the one fixed reading script, the card file is only parsed. Secrets stay out of
//! every result: the board's own script cuts the car Wi-Fi password, and the login password is removed from the output.
use crate::nbt::Nbt;
use crate::radxa_card::{inspect, State};
use crate::radxa_diag::{bluetooth_name, service_active, set_up, sudo, todo, SCRIPT, SERVICES};
use crate::R;
use serde_json::{json, Value};

/// the lines under one "== title" heading of the script's output
fn section<'a>(out: &'a str, title: &str) -> Vec<&'a str> {
    out.lines().skip_while(|l| *l != format!("== {title}")).skip(1).take_while(|l| !l.starts_with("== ")).filter(|l| !l.trim().is_empty()).collect()
}

pub(crate) fn board(request: &Value) -> Result<Value, (i32, String)> {
    let text = |k: &str| request[k].as_str().unwrap_or("").to_string();
    let host = text("host");
    if host.is_empty() {
        return Err((3, "bad request".into()));
    }
    let port = request["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(22);
    let password = Some(text("password")).filter(|p| !p.is_empty()).unwrap_or_else(|| "rock".into());
    let done = || -> R<Value> {
        let nbt = Nbt::connect(&host, port, "rock", &password, &text("hostKey"))?;
        let raw = nbt.read(&sudo(&password, SCRIPT))?;
        let out = raw.replace(&password, "(hidden)");
        if !out.contains("== board") {
            return Err("rock cannot use sudo with this password: nothing was read.".into());
        }
        let model = section(&out, "board").first().map(|m| m.to_string()).unwrap_or_default();
        let todo = todo(&out);
        Ok(json!({
            "host": host,
            "model": model,
            "services": SERVICES.iter().map(|s| json!({"name": s, "active": service_active(&out, s)})).collect::<Vec<_>>(),
            "setUp": set_up(&out),
            "ssid": section(&out, "car Wi-Fi").iter().find_map(|l| l.strip_prefix("SSID=")),
            "usb": section(&out, "USB to the NBT").first().unwrap_or(&"unknown"),
            "bluetoothName": bluetooth_name(&out),
            "todo": todo,
            "healthy": todo.is_empty(),
            "output": out,
        }))
    };
    done().map_err(|e| (5, e))
}

/// `{"text": "<before.txt>"}`, or `{"text": null}` when the card has no before.txt
pub(crate) fn card(request: &Value) -> Result<Value, i32> {
    let Some(text) = request.get("text") else { return Err(3) };
    let Some(text) = text.as_str() else {
        return Ok(json!({"state": "missing", "problems": ["The card has no first-boot file: it already started once, or it is not a Radxa card. Make a new card first."]}));
    };
    let report = inspect(text);
    let state = match report.state {
        State::Ready => "ready",
        State::Blank => "blank",
        State::Partial => "partial",
        State::Incompatible => "incompatible",
    };
    Ok(json!({"state": state, "ssid": report.ssid, "passwordSet": report.password_set, "problems": report.problems}))
}
