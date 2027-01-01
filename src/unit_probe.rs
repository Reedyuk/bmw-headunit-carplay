//! Which head unit answered: the read-only probe and how its output is read. Shared by the Windows installer and the Mac
//! app's engine, so both classify the same output the same way (fixtures: docs/fixtures/nbt-evo-detect.json).

/// a plain file or folder name: nothing in a command can reach outside the folders we name
pub(crate) fn safe_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// the start of the error when the head unit could not be told apart yet
pub(crate) const NOT_YET: &str = "Could not tell yet whether this is an NBT or an NBT EVO";
/// the start of the error on an NBT EVO without the iDrive 5 / 6 menu (owners' cars, 12-20: software 001.xxx, iDrive 4)
pub(crate) const NO_ID5: &str = "This is an NBT EVO without iDrive 5 or 6 software";
/// the start of the error on an EVO board this app does not know
pub(crate) const ODD: &str = "This looks like an NBT EVO, but not one this app knows";

/// the Android Auto plugin folder on an NBT EVO (NBT-AAD)
pub(crate) const AA_PLUGIN: &str = "/opt/hmi/ID5/data/ro/Plugins/NbtAad";

/// one marker per line, each test on its own (no -o): a banner line or a picky test never shifts or hides an answer
pub(crate) const PROBE: &str = "echo S=$(uname -s); echo N=$(uname -n); test -d /opt/hmi/ID5 && echo EVO_ID5; \
    test -d /net/hu-omap/fs/sda0/opt/hmi/ID5 && echo EVO_ID5; test -d /net/hu-omap && echo EVO_OMAP; \
    ls -d /net/hu-intel* >/dev/null 2>&1 && echo NBT_INTEL";

/// An NBT EVO: QNX with the ID5 HMI, on node hu-omap or hu-jacinto (an NBT has no ID5). Reads only.
/// Some(prefix) runs a command on hu-omap: empty there, `on -f hu-omap ` from hu-jacinto (as the project's installer does).
pub(crate) fn classify(out: &str) -> Result<Option<String>, String> {
    let val = |k: &str| out.lines().find_map(|l| l.trim().strip_prefix(k)).unwrap_or("").trim().to_string();
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    let (sys, full_node) = (val("S="), val("N="));
    let node = full_node.split('.').next().unwrap_or("");
    let (id5, omap, intel) = (has("EVO_ID5"), has("EVO_OMAP"), has("NBT_INTEL"));
    if sys != "QNX" {
        return Ok(None);
    }
    let odd = |seen: &str| format!("{ODD} (node {full_node}, {seen}). Nothing was written.");
    match (node, id5) {
        ("hu-omap", true) => Ok(Some(String::new())),
        ("hu-jacinto", true) => Ok(Some("on -f hu-omap ".into())),
        (_, true) => Err(odd("HMI folder found")),
        // an NBT EVO's hu-jacinto whose hu-omap is not answering yet looks like an NBT's Jacinto board: an NBT shows its
        // Intel board (hu-intel.nbt); with neither one it waits, it never guesses
        ("hu-jacinto", false) if omap => Err(format!("{NO_ID5} (its iDrive 5 / 6 menu folder is not there; most likely iDrive 4, software 001.xxx). \
            This app needs iDrive 5 or 6; for iDrive 4 there is NBT Evo ID4 in the same list. Nothing was written.")),
        ("hu-jacinto", false) if !intel => Err(format!("{NOT_YET} (node {full_node}: no hu-intel and no hu-omap board seen). Nothing was written. \
            Wait until iDrive has fully started (about 2 minutes after the ignition), then try again. Still this? Click Reboot head unit, wait 2 minutes, then click Check.")),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: &str = include_str!("../docs/fixtures/nbt-evo-detect.json");

    #[test]
    fn probe_matches_the_fixture_file() {
        let v: serde_json::Value = serde_json::from_str(FIXTURES).unwrap();
        assert_eq!(v["probe"].as_str().unwrap(), PROBE);
    }

    #[test]
    fn recorded_outputs_classify_as_expected() {
        let v: serde_json::Value = serde_json::from_str(FIXTURES).unwrap();
        for case in v["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let got = classify(case["output"].as_str().unwrap());
            let expect = &case["expect"];
            match expect["kind"].as_str().unwrap() {
                "omap" => assert_eq!(got, Ok(Some(String::new())), "{name}"),
                "jacinto" => assert_eq!(got, Ok(Some("on -f hu-omap ".into())), "{name}"),
                "none" => assert_eq!(got, Ok(None), "{name}"),
                "error" => {
                    let prefix = match expect["prefix"].as_str().unwrap() {
                        "NOT_YET" => NOT_YET,
                        "NO_ID5" => NO_ID5,
                        "ODD" => ODD,
                        other => panic!("{name}: unknown prefix {other}"),
                    };
                    assert!(got.clone().unwrap_err().starts_with(prefix), "{name}: {got:?}");
                }
                other => panic!("{name}: unknown kind {other}"),
            }
        }
    }
}
