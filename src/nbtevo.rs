//! NBT EVO (iDrive 5 / 6, QNX nodes hu-omap and hu-jacinto): CarPlay Advanced Settings by st1ng
//! (https://github.com/st1ng/nbtevo-carplay-advanced, PolyForm Noncommercial 1.0.0): full-screen CarPlay, knob and touchpad,
//! CarPlay directions in the cluster and the HUD. Its official release zip is downloaded and checked against its sha256, never
//! changed. This program does the computer's part of the project's installer (the software found by hash, the files sent and
//! read back) and runs the project's own installer on the head unit, which checks, backs up and installs. A software the project
//! does not list gets only the turn-by-turn install, which changes no HMI code (the project's HMI scan for unlisted builds is
//! left to its own installer). Every command is a fixed text: nothing typed or read from the car goes into one, except the
//! software name, which comes from the release's own list and is checked to be a plain name.
pub(crate) use crate::evo_ops::*;
use crate::{ask, official_package, Nbt, Opts, Package, R};
use std::io::Write;
use std::path::PathBuf;

pub const PACKAGE: Package = Package {
    prefix: "nbtevo-carplay-advanced",
    ext: ".zip",
    file: "nbtevo-carplay-advanced.zip",
    url: "https://github.com/st1ng/nbtevo-carplay-advanced/releases/download/v1.5.3/nbtevo-carplay-advanced.zip",
    sha256: RELEASE_SHA256,
    sha_hook: "NBT_TEST_EVO_SHA256",
    url_hook: "NBT_EVO_URL",
    what: "CarPlay Advanced Settings package (NBT EVO)",
};
const MENU_LOG: &str = "/dev/shmem/carplaymenu.log";

pub(crate) use crate::unit_probe::{NOT_YET, NO_ID5, ODD};

/// Save logs on a head unit `detect` refuses: which boards, menu folders and versions it has. Reads only.
pub(crate) fn save_unknown(nbt: &Nbt, error: &str) -> R<()> {
    let seen = nbt.read("uname -a; echo; ls -l /opt/hmi /net/hu-omap/fs/sda0/opt/hmi 2>&1; echo; ls /net 2>&1; \
        for d in /opt/hmi /net/hu-omap/fs/sda0/opt/hmi; do for f in $d/data/ro/version.txt $d/*/data/ro/version.txt; do \
        test -f $f && echo && echo $f && cat $f; done; done; true")?;
    let name = format!("nbt-evo-report-{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let path = std::env::current_dir().unwrap_or_default().join(name);
    std::fs::write(&path, format!("NBT CarPlay {} head unit report\n{error}\n\n{seen}", env!("CARGO_PKG_VERSION")))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("{error}\n\nWhat the head unit says about itself:\n{seen}\nSaved: {}", path.display());
    crate::say_todo(&format!("{error} {}", crate::explain(error).1));
    Ok(())
}

/// An NBT EVO: QNX with the ID5 HMI, on node hu-omap or hu-jacinto (an NBT has no ID5). Reads only.
/// Some(prefix) runs a command on hu-omap: empty there, `on -f hu-omap ` from hu-jacinto (as the project's installer does).
pub fn detect(nbt: &Nbt) -> R<Option<String>> {
    crate::unit_probe::classify(&nbt.read(crate::unit_probe::PROBE)?)
}

/// What the unit is made of, for the support and for new features (screen, USB, sound, the Apple authentication
/// chip CarPlay needs, the CarPlay parts): only commands that read, a short limit each, no addresses or VIN asked for.
const INVENTORY: [(&str, &str); 12] = [
    ("system", "uname -a"),
    ("processes", "pidin arg | head -400"),
    ("devices", "ls -l /dev | head -300"),
    // the original NBT has its chip as /dev/i2c/i2c_0/acp, named in dev-i2c's config: a folder, so -R
    ("apple authentication chip, i2c", "ls -lR /dev/i2c* /dev/ipod* /dev/mfi* /dev/apple* /dev/acp* 2>&1 | head -80"),
    ("i2c and iap2 config", "for f in /etc/system/config/*i2c* /opt/sys/etc/*i2c* /etc/*i2c* /etc/mm/*iap* /etc/mm/*ipod* /opt/conn/etc/*iap* /opt/conn/etc/*ipod*; do [ -f $f ] && echo \"-- $f\" && head -60 $f; done 2>&1"),
    // how mm-ipod is started per iPhone (QNX passes the chip as acp=i2c:addr=..:path=..)
    ("usb launcher rules", "for d in /etc /etc/system/config /opt/sys/etc /opt/conn/etc; do grep -n -i -E \"acp|mm-ipod|iap2\" $d/*usblauncher* $d/*.lua; done 2>/dev/null | head -80"),
    ("usb", "usb -v 2>&1 | head -200"),
    ("display", "ls -l /dev/layermanager* /dev/screen* /dev/fb* 2>&1; ls /etc/system/config 2>&1 | head -100; head -120 /etc/system/config/graphics.conf 2>&1"),
    ("sound", "ls -l /dev/snd 2>&1; ls /opt/mm/bin 2>&1 | head -60"),
    ("carplay settings", "head -120 /opt/conn/data/carplay/carplay.ini 2>&1"),
    ("carplay parts", "ls -lR /opt/conn/bin/carplay /opt/conn/lib/carplay /opt/conn/data/carplay 2>&1 | head -200"),
    ("mounts", "mount 2>&1 | head -60"),
];

fn inventory(nbt: &Nbt, on: &str) -> String {
    let nodes: &[(&str, &str)] = if on.is_empty() { &[("this node", "")] } else { &[("this node", ""), ("hu-omap", on)] };
    let mut r = format!("NBT CarPlay {} by esysmax (esysmax.com): hardware report for our own CarPlay on NBT EVO (in the works, NOT TESTED in a car yet)\n\n", env!("CARGO_PKG_VERSION"));
    for (title, cmd) in INVENTORY {
        for (node, pre) in nodes {
            r.push_str(&format!("== {title} ({node}) ==\n"));
            match nbt.run_t(&format!("{pre}/bin/sh -c '{cmd}'"), b"", false, 30) {
                Ok((_, out)) => r.push_str(&String::from_utf8_lossy(&out)),
                Err(e) => r.push_str(&format!("(no answer: {e})\n")),
            }
            r.push('\n');
        }
    }
    r
}

/// Logs ZIP: the installer's status, the menu plugin's log, the software version, what the unit is made of
fn save_logs(nbt: &Nbt, on: &str, rel: &Release, target: &PathBuf) -> R<()> {
    let status = status(nbt, on, rel)?;
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&crate::privacy::scrub(data)).map_err(|e| e.to_string())
    };
    add("status.txt", status.as_bytes())?;
    add("inventory.txt", inventory(nbt, on).as_bytes())?;
    let mut count = 2;
    for (name, path) in [("carplaymenu.log", MENU_LOG), ("version.txt", HMI_VERSION)] {
        if let Some(d) = fetch(nbt, on, path, 60)? {
            add(name, &d)?;
            count += 1;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    println!("{}", crate::PRIVACY_NOTE);
    Ok(())
}


pub fn run(o: &Opts, nbt: &Nbt, on: &str) -> R<()> {
    let release = || -> R<Release> {
        let path = official_package(&o.exe_dir, &PACKAGE)?;
        read_release(&std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?)
    };
    let reboot_now = |rel: &Release| -> R<()> {
        if !o.yes && ask("Reboot the head unit now? [Y/n] ").to_lowercase() == "n" {
            return Ok(());
        }
        reboot(nbt, on, rel)
    };
    match o.action.as_str() {
        "install" => {
            // one of the two at a time: both hook the cluster and the HUD and were never tested together
            if aa_installed(nbt, on)? {
                return Err("Android Auto (NBT-AAD) is installed on this head unit. It and CarPlay Advanced Settings both use the cluster and the HUD \
                    and were never tested together, so only one of them at a time. To change: click Remove on Android Auto, then come back. Nothing was installed.".into());
            }
            let rel = release()?;
            println!("Package CarPlay Advanced Settings {VERSION}, {} plugin files", rel.plugin.len());
            let r = install(nbt, on, &rel, &std::env::current_dir().unwrap_or_default());
            // a link lost while its installer runs: the upload stays, the installer may still be using it
            if r.as_ref().is_err_and(|e| !e.starts_with(RUNNING)) {
                unstage(nbt, on);
            }
            r?;
            if let Err(e) = reboot_now(&rel) {
                println!("\nCarPlay Advanced Settings is installed. Only the automatic restart did not work ({e}).");
                println!("Restart it yourself: turn the ignition off, wait until the screen is dark, then on again.");
            }
            Ok(())
        }
        "uninstall" if !cpa_installed(nbt, on)? => {
            Ok(println!("CarPlay Advanced Settings: Not installed: nothing to remove.{}", if aa_installed(nbt, on)? {
                " Android Auto (NBT-AAD) is installed: to remove it, click Remove on Android Auto." } else { "" }))
        }
        "uninstall" => {
            let rel = release()?;
            if uninstall(nbt, on, &rel)? {
                reboot_now(&rel)?;
            }
            Ok(())
        }
        // Android Auto on and CarPlay Advanced not: said without the package
        "check" if aa_installed(nbt, on)? && !cpa_installed(nbt, on)? => {
            Ok(println!("NBT EVO head unit: what is installed (reads only)\n\nTo do:\n  - CarPlay Advanced Settings is not installed. Android Auto (NBT-AAD) is: only one of them at a time (pick Android Auto to see it)."))
        }
        "check" => check(nbt, on, &release()?),
        "logs" => save_logs(nbt, on, &release()?, &std::env::current_dir().unwrap_or_default().join(format!("nbtevo-logs-{}.zip", now()))),
        // the restart: the project's own when it is installed, else iDrive's appreset (nothing uploaded)
        _ if cpa_installed(nbt, on)? => reboot_now(&release()?),
        _ => crate::evoaa::appreset(o, nbt, on),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "x\nsupported_table() {\n    cat <<'EOF'\n# software file sha256\nA_1  HmiMain3D  aa\nA_1  libconn_carplay.so  cc\nA_1  scan  none\n\
        B_2  HmiMain3D  bb\nB_2  fullscreen  pbw1607\nC_3  HmiMain3D  dd\nC_3  other  x\nEOF\n}\n";

    #[test]
    fn software_by_hash() {
        let t = supported_table(TABLE);
        assert_eq!(t.len(), 7);
        assert_eq!(supported_as(&t, "aa", "cc").as_deref(), Some("A_1"));
        assert_eq!(supported_as(&t, "aa", "zz"), None); // the CarPlay library must match too
        assert_eq!(supported_as(&t, "bb", "missing").as_deref(), Some("B_2")); // no library row: any
        assert_eq!(supported_as(&t, "dd", "cc"), None); // a row kind it does not know: no
        assert_eq!(supported_as(&t, "ee", "cc"), None);
        assert!(supported_table("no table").is_empty());
        let odd = TABLE.replace("A_1  libconn_carplay.so  cc", "A_1  libconn_carplay.so  cc  extra");
        assert_eq!(supported_as(&supported_table(&odd), "aa", "cc"), None); // a row it cannot read: no match
    }

    #[test]
    fn idrive6_signature() {
        let mut hmi = vec![0u8; 1000];
        assert!(!is_id6(&hmi));
        let sig = unhex("711c09e308009015003090e50c3093e533ff2fe1000050e301e0a013");
        hmi[500..500 + sig.len()].copy_from_slice(&sig);
        assert!(is_id6(&hmi));
        hmi[500 + sig.len() - 1] = 0x14;
        assert!(!is_id6(&hmi));
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, d) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn release_checks() {
        let base = [(format!("{DIR}/{SCRIPT}"), "s"), (format!("{DIR}/plugin/CarPlayMenu.manifest"), "m"),
                    (format!("{DIR}/plugin/libcpreboot.so"), "r"), (format!("{DIR}/plugin/boot.sh"), "b"), (format!("{DIR}/src/x.cpp"), "c")];
        let mk = |extra: &[(String, &str)]| zip_of(&base.iter().chain(extra).map(|(n, d)| (n.as_str(), d.as_bytes())).collect::<Vec<_>>());
        let r = read_release(&mk(&[])).unwrap();
        assert_eq!((r.script, r.plugin.len()), (b"s".to_vec(), 3)); // sources are not sent
        assert!(read_release(&mk(&[("other/x".into(), "x")])).err().unwrap().contains("outside"));
        assert!(read_release(&mk(&[(format!("{DIR}/plugin/a b"), "x")])).err().unwrap().contains("odd"));
        assert!(read_release(&zip_of(&[(&format!("{DIR}/plugin/boot.sh"), b"b")])).err().unwrap().contains("no carplay-advanced.sh"));
        assert!(read_release(b"not a zip").is_err());
    }

    /// the real release, when it is on this PC (research copy): its sha256, files and list of known software
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/nbtevo/rel").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(crate::sha256_hex(&data), PACKAGE.sha256);
        let r = read_release(&data).unwrap();
        assert_eq!(r.plugin.len(), 16);
        let t = supported_table(&String::from_utf8_lossy(&r.script));
        assert_eq!(t.iter().filter(|(_, f, _)| f == "HmiMain3D").count(), 7);
        assert_eq!(supported_as(&t, "81343a9349384b790f40510bc6ca6b89aa5efb6d3253fad0e590f296b5e348fb",
                                "062a20f49fc4f4bab1a7e3b9a5910d12ba8e6b70895a434291c20d83ee0a5f85").as_deref(), Some("ID5_1703-490-1650ZD_Build_139"));
        let script = String::from_utf8_lossy(&r.script);
        for need in [STAGE, HMI_VERSION, HMI_BIN, CONN_LIB, "711c09e308009015003090e50c3093e533ff2fe1000050e3", "SUCCESS: $ACTION completed"] {
            assert!(script.contains(need), "{need}");
        }
    }
}
