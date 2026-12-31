// Windows writes ERROR, WHAT TO DO and ERROR CODE in order. Only trust a
// known code from the last error, never the accompanying free-form advice.
pub fn windows_error(log: &str) -> Option<&'static str> {
    let marker = log
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("ERROR:") || line.starts_with("ERROR CODE:"))?;
    let code = marker.strip_prefix("ERROR CODE:").unwrap_or("").trim();
    Some(match code {
        "E10" => "E10 • No management connection. Verify the selected unit and its documented access requirements.",
        "E11" => "E11 • No ENET link. Reconnect the wired adapter and check its IPv4 status.",
        "E12" => "E12 • No reply over ENET. Check the cable and wait for iDrive to finish starting.",
        "E13" => "E13 • Routed connection. Check that the selected adapter uses a direct ENET cable.",
        "E14" => "E14 • Unit address unavailable. Confirm the intended address before connecting.",
        "E15" => "E15 • Management service unavailable. Check the unit’s supported connection methods.",
        "E16" => "E16 • Login rejected. Verify the intended unit with its administrator.",
        "E17" => "E17 • Identity mismatch. Stop and verify the unit identity with its administrator.",
        "E18" => "E18 • Connection changed. Check the cable and current connection status before proceeding.",
        "E19" => "E19 • Gateway or restart failure. Check the ENET cable and verify iDrive status before retrying.",
        "E28" => "E28 • Work may still be running. Do not restart, disconnect power or repeat the operation. Verify completion in the original tool.",
        "E33" => "E33 • Package missing or invalid. Verify its source and integrity before use.",
        "E99" => "E99 • Unclassified error. Preview the redacted report and share it with support.",
        _ => "Unrecognized error. Check the original tool for details and share only the redacted report with support.",
    })
}

pub fn phone_advice(hint: &'static str) -> &'static str {
    // The Windows certificate remedy asks the user to run an installer.
    use crate::diagnostics::{ANDROID_USB, CERTIFICATE_READ, IPHONE_USB};
    match hint {
        CERTIFICATE_READ => "Certificate read failed. Verify the CarPlay build with support.",
        IPHONE_USB | ANDROID_USB => {
            "USB transfer errors. Try a short data cable directly in the armrest USB port."
        }
        _ => hint,
    }
}
