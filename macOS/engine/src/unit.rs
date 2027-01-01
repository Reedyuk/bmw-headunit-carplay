//! `unit`: one operation on an NBT EVO head unit over SSH. The request is JSON on stdin (the password never travels in an
//! argument). Progress lines go to stdout as the shared installer code prints them; the last line is `RESULT {json}`.
use crate::evo_ops::{apply, read_release, RELEASE_SHA256};
use crate::nbt::Nbt;
use crate::unit_probe::{classify, sha256_hex, PROBE};
use crate::R;
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn run(request: &Value) -> Result<Value, (i32, String)> {
    let text = |k: &str| request[k].as_str().unwrap_or("").to_string();
    let (host, action) = (text("host"), text("operation"));
    let port = request["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(22);
    if host.is_empty() || !matches!(action.as_str(), "identify" | "check" | "install" | "uninstall" | "restart") {
        return Err((3, "bad request".into()));
    }
    let done = || -> R<Value> {
        let nbt = Nbt::connect(&host, port, &text("user"), &text("password"), &text("hostKey"))?;
        let on = classify(&nbt.read(PROBE)?)?.ok_or("This is not an NBT EVO with iDrive 5 or 6. Nothing was written.")?;
        if action == "identify" {
            return Ok(json!({"unit": "NBT EVO", "node": if on.is_empty() { "hu-omap" } else { "hu-jacinto" }}));
        }
        let package = text("package");
        let data = std::fs::read(&package).map_err(|e| format!("cannot read the package {package}: {e}"))?;
        if sha256_hex(&data) != RELEASE_SHA256 {
            return Err("The package is not the official release this app installs (its sha256 differs). Nothing was sent.".into());
        }
        let backup = text("backupDir");
        if action == "install" && !Path::new(&backup).is_dir() {
            return Err("Choose a folder for the backup of the unit's files first. Nothing was written.".into());
        }
        apply(&nbt, &on, &action, &read_release(&data)?, Path::new(&backup), request["restart"].as_bool().unwrap_or(false))?;
        Ok(json!({"done": action}))
    };
    done().map_err(|e| (5, e))
}
