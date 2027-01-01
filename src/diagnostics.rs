//! Shared, read-only interpretation of diagnostic output. No device or filesystem access.
pub(crate) fn parse_df_avail(out: &str) -> Option<u64> {
    let f: Vec<&str> = out.lines().rev().find(|l| !l.trim().is_empty())?.split_whitespace().collect();
    if f.len() < 4 || !f[f.len() - 2].ends_with('%') {
        return None;
    }
    f[f.len() - 3].parse().ok()
}

/// Free KB for root on an EntryNav2's flash: ext4 keeps blocks for root that df's "available" leaves out, so a unit with
/// 60 MB free says 0 (issues 35, 72, 80). We write as root: size minus used counts, as the package's own install.sh does.
pub(crate) fn parse_df_free(out: &str) -> Option<u64> {
    let avail = parse_df_avail(out)?;
    let f: Vec<&str> = out.lines().rev().find(|l| !l.trim().is_empty())?.split_whitespace().collect();
    let kb = |back: usize| f.len().checked_sub(back).and_then(|i| f[i].parse::<u64>().ok());
    let root = kb(5).zip(kb(4)).map_or(0, |(size, used)| size.saturating_sub(used));
    Some(avail.max(root))
}

pub(crate) const CERTIFICATE_READ: &str = "the car's Apple chip read went wrong (known bug, fixed in a newer CarPlay build): click Install again with the newest version of this app, then Reboot head unit";
pub(crate) const IPHONE_USB: &str = "USB errors on the cable: use a short, good data cable straight into the armrest USB port (no hub, no extension). Owners' 1 m cables kept dropping where a 20 cm one did not";
pub(crate) const ANDROID_USB: &str = "USB errors on the cable: use a short, good data cable straight into the armrest USB port (no hub, no extension)";

/// What is on the unit and what to do next. Reads only.
/// What other owners' logs taught (public issue reports, 2026-12): the log pattern -> the fix to try
pub(crate) fn iphone_hint(log: &str, ehci_errors: usize) -> Option<&'static str> {
    let last = |s: &str| log.rfind(s);
    if log.contains("does not start like a certificate") || log.contains("acp: certificate 0 bytes") {
        return Some(CERTIFICATE_READ);
    }
    if ehci_errors >= 3 || log.contains("lockdown: no answer") {
        return Some(IPHONE_USB);
    }
    if let (Some(p), Some(u)) = (last("may draw 1000 mA"), last("the iPhone was unplugged")) {
        if u > p && !log[p..u].contains("airplay") {
            return Some("the iPhone drops right after the car offers 1 A: hold BACK, press OPTION, Settings > Connections > Wired > tick 'Limit supplied power for connected device', plug in again");
        }
    }
    if log.contains("no CarPlay configuration") {
        return Some("the iPhone did not offer CarPlay: iPhone unlocked, Screen Time allows CarPlay, restart the iPhone once");
    }
    if log.contains("Tap Trust on the iPhone") && !log.contains("authentication succeeded") {
        return Some("tap Trust on the iPhone and enter its code (keep it unlocked while connecting)");
    }
    None
}

/// Android Auto's steps (capture-N.log `AA_STEP` lines), the service state (status.txt) and the USB errors -> the fix to try.
/// YouTube comments 2026-12-19: a phone stuck at "version exchange" and a loop back to "phone connected".
pub(crate) fn android_hint(steps: &str, state: &str, ehci_errors: usize) -> Option<&'static str> {
    if state.contains("unsupported_device") {
        return Some("the device on the NBT's USB port did not offer Android Auto: take out USB sticks; the phone must be unlocked when you plug it in and have Android Auto (built in, or from the Play Store)");
    }
    if steps.contains("Protocol refused") {
        return Some("the phone's Android Auto refused the car: update Android Auto and Google Play services on the phone (Play Store), restart the phone, plug in again");
    }
    let last = steps.lines().rev().find_map(|l| l.split_once("AA_STEP ").map(|(_, s)| s.trim())).unwrap_or("");
    if last == "ready" {
        return None;
    }
    if ehci_errors >= 3 {
        return Some(ANDROID_USB);
    }
    if last.ends_with("version exchange") {
        return Some("the phone never answered Android Auto (stuck at 'version exchange'): unlock the phone and answer every Android Auto question on its screen; in the phone's Android Auto settings turn on 'Add new cars to Android Auto' and remove this car under 'Previously connected cars'; force-stop Android Auto (Settings > Apps > Android Auto) or restart the phone, plug in again; still stuck: another short data cable");
    }
    if last.ends_with("TLS handshake") {
        return Some("the phone stopped at Android Auto's secure handshake: check the date and time in iDrive, update Android Auto and Google Play services on the phone, plug in again");
    }
    if state.contains("replug_required") {
        return Some("the phone stopped answering three times in a row: unplug it, force-stop Android Auto on the phone or restart the phone, plug in again; still the same: another short data cable");
    }
    None
}

/// knob.log of this boot: what the controller part opened and whether its link is up (`None`: no log yet)
pub(crate) fn knob_state(log: &str) -> Option<(String, String)> {
    let opened = log.lines().filter(|l| l.contains("[MOST] opening")).last()?.trim().to_string();
    let link = log.lines().filter_map(|l| l.split_once("link=").map(|(_, r)| r.split_whitespace().next().unwrap_or("").to_string())).last()
        .unwrap_or_else(|| if log.contains("link not up") { "detached".into() } else { String::new() });
    Some((opened, link))
}

/// Check's one fix line for a controller that does not reach CarPlay (None: works, or no log yet). A dead controller link
/// also leaves the phone's sound without its source in MEDIA, so the line says that too.
pub(crate) fn knob_hint(log: &str) -> Option<&'static str> {
    if log.contains("DSI open FAILED") {
        return Some("the iDrive controller part could not open the head unit's controller link (so no controller and no sound source in MEDIA): reboot the head unit once; still the same: click Remove, reboot, then Install again");
    }
    if log.contains("REGISTRATION REFUSED") {
        return Some("another add-on already holds the iDrive controller (an older Android Auto / NbtAad install): uninstall it, then reboot the head unit");
    }
    let (opened, link) = knob_state(log)?;
    if link == "up" || link.is_empty() {
        return None;
    }
    Some(if opened.ends_with(" 4.4") {
        "the iDrive controller does not reach CarPlay (older NBT software; this also hides CarPlay's sound in MEDIA): click Fix iDrive controller"
    } else {
        "the iDrive controller still does not reach CarPlay with the older-software setting: reboot the head unit once; still the same: click Remove, reboot, then Install again"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn df_parse() {
        assert_eq!(parse_df_avail("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/hd0t178 2048000 900000 1148000 44% /var\n"), Some(1148000));
        assert_eq!(parse_df_avail("Filesystem 1k-blocks Used Available Capacity Mounted on\n/dev/a-very-long-name\n  2048000 900000 1148000 44% /var\n"), Some(1148000));
        // two real EntryNav2 units that said 0 MB (issue 72 and the CarPlay project's issue 90), and one that is really full
        let en = "Filesystem           1K-blocks      Used Available Use% Mounted on\n/dev/root              4932636   4871600         0 100% /\n";
        assert_eq!(parse_df_free(en), Some(61036));
        assert_eq!(parse_df_free(&en.replace("4871600", "4664236")), Some(268400));
        assert_eq!(parse_df_free(&en.replace("4871600", "4932636")), Some(0));
        assert_eq!(parse_df_free("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/a-very-long-name\n  4932636 4871600 0 100% /\n"), Some(61036));
        assert_eq!(parse_df_free("df: not found"), None);
        assert_eq!(parse_df_avail("df: not found"), None);
        assert_eq!(parse_df_avail(""), None);
    }

    #[test]
    fn android_hints() {
        let ve = "AA_STEP Android Auto: version exchange";
        assert!(android_hint(ve, "state=connecting", 0).unwrap().contains("Add new cars"));
        assert!(android_hint(&format!("{ve}\nAA_STEP Android Auto: TLS handshake"), "", 0).unwrap().contains("date and time"));
        assert!(android_hint(&format!("{ve}\nAA_STEP ready"), "state=replug_required", 9).is_none());
        assert!(android_hint(ve, "", 5).unwrap().contains("USB errors"));
        assert!(android_hint("", "state=unsupported_device", 0).unwrap().contains("USB sticks"));
        assert!(android_hint("[AASession] Protocol refused: 1.6 status=1", "", 0).unwrap().contains("update Android Auto"));
        assert!(android_hint("", "state=replug_required", 0).unwrap().contains("three times"));
        assert!(android_hint("", "state=connecting", 0).is_none());
    }

    #[test]
    fn iphone_hints() {
        assert!(iphone_hint("usb: x\niap2: power: the iPhone may draw 1000 mA\nusb: the iPhone was unplugged", 0).unwrap().contains("Limit supplied power"));
        assert!(iphone_hint("power: the iPhone may draw 1000 mA\nairplay: auth-setup\nusb: the iPhone was unplugged", 0).is_none());
        assert!(iphone_hint("lockdown: no answer", 0).unwrap().contains("cable"));
        assert!(iphone_hint("", 5).unwrap().contains("cable"));
        assert!(iphone_hint("usb: no CarPlay configuration (multiplexor + NCM) after the request", 0).unwrap().contains("Screen Time"));
        assert!(iphone_hint("Tap Trust on the iPhone", 0).unwrap().contains("Trust"));
        assert!(iphone_hint("Tap Trust on the iPhone\niap2: authentication succeeded", 0).is_none());
    }

    #[test]
    fn knob_hint_one_fix_line_per_controller_problem() {
        let k = |l: &str| knob_hint(l).unwrap_or("");
        assert!(knob_hint("[MOST] opening X.DSYSMOSTServer 4.3\n[Knob] t=30s link=up forwarded=1").is_none());
        assert!(knob_hint("").is_none());
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[Knob] t=30s link=detached").contains("click Fix iDrive controller"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[Knob] t=30s link=detached").contains("MEDIA"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.3\n[Knob] t=30s link=detached").contains("reboot the head unit once"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[MOST] DSI open FAILED: no MOST messages").contains("could not open"));
        assert!(k("[MOST] registered: clientId=0 deviceId=0x0000  (REGISTRATION REFUSED)\n[Knob] t=30s link=detached").contains("another add-on"));
    }
}
