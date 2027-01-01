// Radxa board diagnostics: the one read-only script and what its output means.
// Shared by the Windows tool (radxa-check) and the Mac engine.
pub const NAME: &str = "BMW-CarPlay";

/// single-quote for sh
pub fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn sudo(pw: &str, cmd: &str) -> String {
    format!("printf '%s\\n' {} | sudo -S -p '' sh -c {}", shq(pw), shq(cmd))
}

/// Reads only. The car Wi-Fi password is cut out on the board before anything is sent back.
pub const SCRIPT: &str = "echo '== board'; tr -d '\\000' < /proc/device-tree/model 2>/dev/null; echo; uptime -p 2>/dev/null; \
    echo '== services'; for s in nbt-gadget nbt-bridge bluetooth avahi-daemon NetworkManager; do printf '%-14s %s\\n' $s $(systemctl is-active $s 2>/dev/null); done; \
    echo '== car Wi-Fi'; (grep -E '^(SSID|PSK|CHANNEL)=' /etc/nbt-bridge.conf 2>/dev/null || echo 'not set up') | sed 's/^PSK=.*/PSK=(set, not shown)/'; nmcli -t -f DEVICE,STATE,CONNECTION device 2>/dev/null; \
    echo '== USB to the NBT'; cat /sys/class/udc/*/state 2>/dev/null || echo none; \
    echo '== Bluetooth'; timeout 5 bluetoothctl show 2>/dev/null | grep -E 'Name|Powered|Discoverable|Pairable'; timeout 5 bluetoothctl devices Paired 2>/dev/null; \
    echo '== temperature'; awk '{printf \"%.0f C\\n\", $1/1000}' /sys/class/thermal/thermal_zone0/temp 2>/dev/null; \
    echo '== boot'; systemd-analyze 2>/dev/null | head -n 1; systemctl get-default 2>/dev/null; \
    echo '== setup log'; tail -n 4 /home/rock/nbt/setup.log 2>/dev/null; \
    echo '== bridge log'; journalctl -b -u nbt-bridge -n 10 --no-pager 2>/dev/null";

pub const SERVICES: [&str; 5] = ["nbt-gadget", "nbt-bridge", "bluetooth", "avahi-daemon", "NetworkManager"];

pub fn service_active(out: &str, name: &str) -> bool {
    out.lines().any(|l| l.starts_with(name) && l.trim_end().ends_with(" active"))
}

pub fn set_up(out: &str) -> bool {
    out.contains("SSID=")
}

/// the name the iPhone lists: what Bluetooth itself says (the host name or main.conf's), not a guess
pub fn bluetooth_name(out: &str) -> &str {
    out.lines().find_map(|l| l.trim().strip_prefix("Name: ")).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(NAME)
}

/// what the output shows still to do; empty means all good
pub fn todo(out: &str) -> Vec<String> {
    let mut todo = Vec::new();
    if !set_up(out) {
        todo.push("not set up yet: click Set up Radxa".to_string());
    }
    for s in SERVICES {
        if set_up(out) && !service_active(out, s) {
            todo.push(format!("{s} is not running: take the Radxa's power off, on again, wait 1 minute, click Check Radxa; still the same: click Set up Radxa again"));
        }
    }
    if set_up(out) && out.contains("== USB to the NBT\nnot attached") {
        todo.push("not plugged into the NBT (or the NBT is off): use the Radxa's OTG port".into());
    }
    todo.extend(check_todo(out));
    todo
}

/// what else a check shows to do: a setup that ended with an error, a board running hot
pub fn check_todo(out: &str) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(code) = out.lines().filter_map(|l| l.trim().strip_prefix("EXIT ")).last().filter(|c| c.trim() != "0") {
        v.push(format!("the last Set up Radxa ended with error {code} (setup log above): put the Radxa on the home Wi-Fi and click Set up Radxa again"));
    }
    let temp = out.lines().skip_while(|l| *l != "== temperature").nth(1).and_then(|l| l.strip_suffix(" C")?.trim().parse::<i32>().ok());
    if let Some(t) = temp.filter(|t| *t >= 80) {
        v.push(format!("it runs hot ({t} C): give it air (not in a closed pocket or in the sun); it slows down or stops when too hot"));
    }
    v
}

#[derive(Debug, PartialEq)]
pub enum SetupState {
    /// no setup log: setup never ran (or its log is gone)
    NotStarted,
    /// a log without a result: the board is still finishing, or lost power before it ended
    Unfinished,
    Completed,
    Failed(String),
}

/// What the board's own setup log says, apart from whether the bridge is up now: setup ending well is not the same as
/// the restarted board being ready (see `todo` for that).
pub fn setup_state(out: &str) -> SetupState {
    let log = out.lines().skip_while(|l| *l != "== setup log").skip(1).take_while(|l| !l.starts_with("== ")).filter(|l| !l.trim().is_empty());
    let log: Vec<&str> = log.collect();
    match log.iter().rev().find_map(|l| l.trim().strip_prefix("EXIT ")) {
        Some("0") => SetupState::Completed,
        Some(code) => SetupState::Failed(code.trim().into()),
        None if log.is_empty() => SetupState::NotStarted,
        None => SetupState::Unfinished,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_finds_failed_setup_and_heat() {
        let ok = "== temperature\n47 C\n== setup log\nnbt-setup: done.\nEXIT 0\n";
        assert!(check_todo(ok).is_empty());
        let bad = "== temperature\n85 C\n== setup log\nnbt-setup: missing: dnsmasq\nEXIT 1\n";
        let t = check_todo(bad);
        assert!(t.len() == 2 && t[0].contains("error 1") && t[1].contains("85 C"));
        assert!(check_todo("== temperature\n\n").is_empty()); // no sensor: nothing said
    }

    #[test]
    fn setup_log_tells_finished_from_failed_from_unfinished() {
        let with = |log: &str| format!("== temperature\n40 C\n== setup log\n{log}== bridge log\nx\n");
        assert_eq!(setup_state(&with("nbt-setup: done.\nEXIT 0\n")), SetupState::Completed);
        assert_eq!(setup_state(&with("nbt-setup: missing: dnsmasq\nEXIT 1\n")), SetupState::Failed("1".into()));
        assert_eq!(setup_state(&with("nbt-setup: step 2\n")), SetupState::Unfinished);
        assert_eq!(setup_state(&with("")), SetupState::NotStarted);
    }

    #[test]
    fn shell_quote() {
        assert_eq!(shq("a'b"), "'a'\\''b'");
    }
}
