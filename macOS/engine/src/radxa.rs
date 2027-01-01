//! `radxa` (read-only board diagnostics over SSH) and `radxa-card` (read-only check of a prepared card's first-boot file).
//! Neither changes anything: the board gets the one fixed reading script, the card file is only parsed. Secrets stay out of
//! every result: the board's own script cuts the car Wi-Fi password, and the login password is removed from the output.
use crate::nbt::Nbt;
use crate::radxa_card::{inspect, State};
use crate::radxa_diag::{bluetooth_name, service_active, set_up, setup_state, sudo, todo, SetupState, SCRIPT, SERVICES};
use crate::radxa_setup::{self, Started};
use crate::R;
use serde_json::{json, Value};

/// the lines under one "== title" heading of the script's output
fn section<'a>(out: &'a str, title: &str) -> Vec<&'a str> {
    out.lines().skip_while(|l| *l != format!("== {title}")).skip(1).take_while(|l| !l.starts_with("== ")).filter(|l| !l.trim().is_empty()).collect()
}

/// Where and how to reach a board, as every SSH request spells it. A missing host is a rejected request.
struct Login {
    host: String,
    port: u16,
    password: String,
    host_key: String,
}

impl Login {
    fn from(request: &Value) -> Result<Login, (i32, String)> {
        let text = |k: &str| request[k].as_str().unwrap_or("").to_string();
        let host = text("host");
        if host.is_empty() {
            return Err((3, "bad request".into()));
        }
        Ok(Login {
            host,
            port: request["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(22),
            password: Some(text("password")).filter(|p| !p.is_empty()).unwrap_or_else(|| "rock".into()),
            host_key: text("hostKey"),
        })
    }
}

pub(crate) fn board(request: &Value) -> Result<Value, (i32, String)> {
    let Login { host, port, password, host_key } = Login::from(request)?;
    let done = || -> R<Value> {
        let nbt = Nbt::connect(&host, port, "rock", &password, &host_key)?;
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
            "setup": match setup_state(&out) {
                SetupState::NotStarted => "notStarted".to_string(),
                SetupState::Unfinished => "unfinished".to_string(),
                SetupState::Completed => "completed".to_string(),
                SetupState::Failed(code) => format!("failed {code}"),
            },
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

/// `radxa-setup`: installs the bridge and starts the board's own finish job. "started" is all this can know: the board then
/// restarts, so whether it is ready comes from a later `radxa` reading (its `setup` and `healthy`).
pub(crate) fn setup(request: &Value) -> Result<Value, (i32, String)> {
    let Login { host, port, password, host_key } = Login::from(request)?;
    let mut log: Vec<String> = Vec::new();
    let outcome = Nbt::connect(&host, port, "rock", &password, &host_key).and_then(|nbt| radxa_setup::run(&nbt, &password, &host, true, &mut |l| log.push(l.to_string())));
    let log: Vec<String> = log.iter().map(|l| l.replace(&password, "(hidden)")).collect();
    match outcome {
        Ok(Started::Confirmed) => Ok(json!({"started": "confirmed", "log": log})),
        Ok(Started::Unconfirmed) => Ok(json!({"started": "unconfirmed", "log": log})),
        Err(e) => Err((5, e.replace(&password, "(hidden)"))),
    }
}
