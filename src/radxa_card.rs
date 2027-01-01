// A Radxa card's first-boot file (before.txt on the card's config partition): the block the Windows tool and the Mac engine
// write, and a read-only check of it. Shared by both.
use crate::R;
pub const BEGIN: &str = "# nbt-aa begin";
pub const END: &str = "# nbt-aa end";

#[derive(Debug, PartialEq)]
pub enum State {
    /// our block is complete and sits before the package removal
    Ready,
    /// the Radxa's own first-boot file without our block: Configure card still has to run
    Blank,
    /// our block is there but cannot work
    Partial,
    /// a file that is not the Radxa's first-boot file
    Incompatible,
}

pub struct Report {
    pub state: State,
    pub ssid: Option<String>,
    pub password_set: bool,
    pub problems: Vec<String>,
}

/// What the file says about the card. The Wi-Fi password is never returned: only whether one is set.
pub fn inspect(text: &str) -> Report {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let own = |l: &&str| l.starts_with("remove_packages") || l.starts_with("update_hostname") || l.starts_with("add_user") || l.starts_with("enable_service");
    let begin = lines.iter().position(|l| *l == BEGIN);
    let mut report = Report { state: State::Blank, ssid: None, password_set: false, problems: Vec::new() };
    let Some(begin) = begin else {
        if !lines.iter().any(own) {
            report.state = State::Incompatible;
            report.problems.push("This is not the Radxa's first-boot file.".into());
        }
        return report;
    };
    let Some(end) = lines.iter().skip(begin).position(|l| *l == END).map(|e| e + begin) else {
        report.state = State::Partial;
        report.problems.push("The block is not closed: Configure card again.".into());
        return report;
    };
    let block = &lines[begin + 1..end];
    let wifi: Vec<Vec<&str>> = block.iter().filter_map(|l| l.strip_prefix("connect_wi-fi ")).map(|r| r.split(' ').collect()).collect();
    if let Some(first) = wifi.first() {
        report.ssid = first.first().map(|s| s.to_string());
        report.password_set = first.len() > 1;
    }
    if wifi.is_empty() {
        report.problems.push("No Wi-Fi is set for the first start.".into());
    }
    if !block.contains(&"enable_service ssh") {
        report.problems.push("SSH is not turned on for the first start.".into());
    }
    if !block.iter().any(|l| l.starts_with("update_hostname ")) {
        report.problems.push("The board's name is not set.".into());
    }
    if let Some(remove) = lines.iter().position(|l| l.starts_with("remove_packages")) {
        if remove < begin {
            report.problems.push("The block comes after the first-boot package removal, so it never runs.".into());
        }
    }
    if wifi.iter().any(|w| w != &wifi[0]) {
        report.problems.push("The Wi-Fi lines disagree with each other.".into());
    }
    report.state = if report.problems.is_empty() { State::Ready } else { State::Partial };
    report
}

/// rsetup splits first-boot lines on spaces and has no quoting: refuse what it would cut
pub fn wifi_ok(ssid: &str, pass: &str) -> R<()> {
    let plain = |s: &str| s.chars().all(|c| c.is_ascii_graphic());
    if ssid.is_empty() || !plain(ssid) {
        return Err("Home Wi-Fi name: needed, and without spaces or special letters (the Radxa's first-boot file cannot take them). Use the phone hotspot with a simple name if needed.".into());
    }
    if !pass.is_empty() && (!plain(pass) || pass.len() < 8 || pass.len() > 63) {
        return Err("Home Wi-Fi password: 8-63 characters without spaces.".into());
    }
    Ok(())
}

/// our block in before.txt: replaced on every run, put before the line that removes the first-boot package
pub fn edit_before(text: &str, ssid: &str, pass: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut skip = false;
    for l in text.lines() {
        let t = l.trim_end_matches('\r');
        if t == BEGIN {
            skip = true;
        } else if t == END {
            skip = false;
        } else if !skip {
            lines.push(t);
        }
    }
    let wifi = if pass.is_empty() { format!("connect_wi-fi {ssid}") } else { format!("connect_wi-fi {ssid} {pass}") };
    // rsetup may run before NetworkManager has scanned: each line retries ~10 s, three lines give it ~30-45 s
    let block = [BEGIN, "no_fail", "update_hostname BMW-CarPlay", "enable_service ssh", wifi.as_str(), wifi.as_str(), wifi.as_str(), END];
    let at = lines.iter().position(|l| l.starts_with("remove_packages")).unwrap_or(lines.len());
    let mut out: Vec<&str> = lines[..at].to_vec();
    out.extend(block);
    out.extend(&lines[at..]);
    out.join("\n") + "\n" // LF only: a CR would end up inside the Wi-Fi password
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = "no_fail\nadd_user rock rock\nremove_packages rsetup-config-first-boot\n";

    #[test]
    fn untouched_card_is_blank() {
        let r = inspect(ORIGINAL);
        assert_eq!(r.state, State::Blank);
        assert!(r.ssid.is_none() && !r.password_set);
    }

    #[test]
    fn complete_block_is_ready_and_reports_only_that_a_password_is_set() {
        let t = "no_fail\nadd_user rock rock\n# nbt-aa begin\nno_fail\nupdate_hostname BMW-CarPlay\nenable_service ssh\nconnect_wi-fi Home secret123\nconnect_wi-fi Home secret123\n# nbt-aa end\nremove_packages x\n";
        let r = inspect(t);
        assert_eq!((r.state, r.ssid.as_deref(), r.password_set), (State::Ready, Some("Home"), true));
    }

    #[test]
    fn broken_blocks_are_partial() {
        let late = "remove_packages x\n# nbt-aa begin\nupdate_hostname A\nenable_service ssh\nconnect_wi-fi H\n# nbt-aa end\n";
        assert!(inspect(late).problems.iter().any(|p| p.contains("never runs")));
        let open = "# nbt-aa begin\nconnect_wi-fi H\n";
        assert_eq!(inspect(open).state, State::Partial);
        let nossh = "# nbt-aa begin\nupdate_hostname A\nconnect_wi-fi H\n# nbt-aa end\n";
        assert_eq!(inspect(nossh).state, State::Partial);
    }

    #[test]
    fn foreign_files_are_incompatible() {
        assert_eq!(inspect("").state, State::Incompatible);
        assert_eq!(inspect("hello\nworld\n").state, State::Incompatible);
    }

    #[test]
    fn first_boot_block_goes_before_package_removal_and_replaces_itself() {
        let orig = "no_fail\nadd_user rock rock\nif headless enable_service ssh\nremove_packages rsetup-config-first-boot\n";
        let a = edit_before(orig, "Home", "secret123");
        let i_block = a.find(BEGIN).unwrap();
        assert!(i_block < a.find("remove_packages").unwrap());
        assert!(a.contains("enable_service ssh\nconnect_wi-fi Home secret123\n") && a.matches("connect_wi-fi Home secret123\n").count() == 3);
        let b = edit_before(&a, "Other", "");
        assert_eq!(b.matches(BEGIN).count(), 1);
        assert!(b.contains("connect_wi-fi Other\n") && !b.contains("Home"));
        assert!(!edit_before(&orig.replace('\n', "\r\n"), "H", "").contains('\r'));
    }

    #[test]
    fn wifi_values_rsetup_would_cut_are_refused() {
        assert!(wifi_ok("Home", "secret123").is_ok());
        assert!(wifi_ok("Home", "").is_ok());
        assert!(wifi_ok("My Home", "secret123").is_err());
        assert!(wifi_ok("Home", "with space1").is_err());
        assert!(wifi_ok("Home", "short").is_err());
        assert!(wifi_ok("", "secret123").is_err());
    }
}
