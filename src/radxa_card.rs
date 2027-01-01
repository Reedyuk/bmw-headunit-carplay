// Reading a Radxa card's first-boot file (before.txt on the card's config partition) without changing it.
// Shared by the Windows tool (which writes the block) and the Mac engine (which only checks it).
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
}
