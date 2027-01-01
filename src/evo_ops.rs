//! What runs on an NBT EVO head unit: the computer's part of the project's installer (identify the software by hash, stage the
//! files and read them back, run the project's installer on the unit, restart). Shared by the Windows installer and the Mac
//! app's engine; both give it a `Nbt` that runs a command on the unit over SSH. Every command is a fixed text.
use crate::{safe_name, sha256_hex, Nbt, LINK, R};
use std::io::{Read, Write};
use std::path::Path;

/// the sha256 of the one release zip this program puts on a head unit
pub(crate) const RELEASE_SHA256: &str = "3089b0a1e01ea14cfd2c3a678832042264180eac784efb360662fa062adcfd6c";
pub const VERSION: &str = "1.5.3";
/// the folder the release zip unpacks to
pub(crate) const DIR: &str = "nbtevo-carplay-advanced";
pub(crate) const SCRIPT: &str = "carplay-advanced.sh";
/// where the project's installer uploads to on hu-omap (and removes again)
pub(crate) const STAGE: &str = "/fs/sda1/opt/carplay-advanced-upload";
pub(crate) const HMI_VERSION: &str = "/opt/hmi/ID5/data/ro/version.txt";
pub(crate) const HMI_BIN: &str = "/opt/hmi/bin/zipped/HmiMain3D";
pub(crate) const HMI_BIN_PLAIN: &str = "/opt/hmi/bin/HmiMain3D";
pub(crate) const CONN_LIB: &str = "/opt/conn/lib/carplay/devctrl/libconn_carplay.so";
/// the one system file an install changes (one boot-hook line)
pub(crate) const START_SCREEN: &str = "/bin/start_screen.sh";
/// CarPlay Advanced Settings' iDrive plugin: there when it is installed
pub(crate) const CPA_PLUGIN: &str = "/var/opt/hmi/data/rw/Plugins/CarPlayMenu";
/// the start of the error when the link drops while the project's installer runs on the head unit
pub(crate) const RUNNING: &str = "The link dropped while the installer ran on the head unit. It finishes, or puts everything back, by itself: \
    wait 2 minutes, then click Check (nothing is half-done)";
/// what an install may replace or shadow (the installer's pre_backup): files, then folders
pub(crate) const BACKUP_FILES: [&str; 8] = [
    START_SCREEN, "/opt/conn/bin/carplay/mm-ipod", "/opt/conn/bin/Connectivity", "/opt/conn/data/carplay/carplay.ini",
    "/opt/hmi/data/ro/mini/id5/widget/generated/Spec_State_Merged.pbw", "/opt/hmi/ID5/data/ro/mini/id5/widget/generated/Spec_State_Merged.pbw",
    "/opt/hmi/data/ro/common/widget/generated/Spec_State_Merged.pbw", "/opt/hmi/ID5/data/ro/common/widget/generated/Spec_State_Merged.pbw",
];
pub(crate) const BACKUP_DIRS: [&str; 3] = ["/var/opt/hmi/data/rw/Plugins/CarPlayMenu", "/var/opt/hmi/data/rw/carplaymenu", "/var/opt/carplay-advanced-backups/originals"];

pub(crate) struct Release {
    pub(crate) script: Vec<u8>,
    pub(crate) plugin: Vec<(String, Vec<u8>)>,
}

/// The release zip: the installer and plugin/, every name under its folder and plain.
pub(crate) fn read_release(data: &[u8]) -> R<Release> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("Payload damaged: {} is not a zip ({e})", "the package"))?;
    let (mut script, mut plugin) = (None, Vec::new());
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("Payload damaged: {e}"))?;
        let name = f.name().map_err(|e| format!("Payload damaged: {e}"))?.replace('\\', "/");
        let rel = name.strip_prefix(&format!("{DIR}/")).ok_or_else(|| format!("Refused, nothing sent: {name} is outside {DIR}"))?.to_string();
        if f.is_dir() {
            continue;
        }
        let keep = rel == SCRIPT || rel.strip_prefix("plugin/").is_some_and(|n| !n.contains('/'));
        if !keep {
            continue; // sources, docs, tests: not sent
        }
        if !rel.split('/').all(safe_name) {
            return Err(format!("Refused, nothing sent: odd file name in the package: {name}"));
        }
        let mut d = Vec::new();
        f.read_to_end(&mut d).map_err(|e| format!("Payload damaged: {name} ({e})"))?;
        match rel.strip_prefix("plugin/") {
            Some(n) => plugin.push((n.to_string(), d)),
            None => script = Some(d),
        }
    }
    let script = script.ok_or("Payload damaged: no carplay-advanced.sh")?;
    for need in ["CarPlayMenu.manifest", "libcpreboot.so", "boot.sh"] {
        if !plugin.iter().any(|(n, _)| n == need) {
            return Err(format!("Payload damaged: plugin/{need} missing"));
        }
    }
    Ok(Release { script, plugin })
}

/// supported_table of the release's installer: (software, file, sha256) rows
pub(crate) fn supported_table(script: &str) -> Vec<(String, String, String)> {
    let body = script.split_once("supported_table() {").and_then(|(_, r)| r.split_once("<<'EOF'")).and_then(|(_, r)| r.split_once("\nEOF")).map_or("", |(t, _)| t);
    body.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
            [] => None,
            [n, f, s] => Some((n.to_string(), f.to_string(), s.to_string())),
            [n, ..] => Some((n.to_string(), "malformed".into(), String::new())), // that software then never matches
        })
        .collect()
}

/// the software whose every HmiMain3D / libconn_carplay.so row matches (the installer's supported_as)
pub(crate) fn supported_as(table: &[(String, String, String)], hmi: &str, conn: &str) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    for (n, _, _) in table {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    names.into_iter().find(|name| {
        table.iter().filter(|(n, _, _)| n == name).all(|(_, f, s)| match f.as_str() {
            "HmiMain3D" => s == hmi,
            "libconn_carplay.so" => s == conn,
            "scan" | "fullscreen" => true,
            _ => false,
        })
    }).filter(|n| safe_name(n)).map(String::from)
}

pub(crate) fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// iDrive 6: HmiMain3D sends the four knob tilts to CarPlay itself (the installer's ID6_SIG); no iDrive 5 build has it
pub(crate) fn is_id6(hmi: &[u8]) -> bool {
    let head = unhex("711c09e308009015003090e50c3093e533ff2fe1000050e3");
    let tails: Vec<Vec<u8>> = ["0150a013", "0160a013", "01e0a013", "01c0a013"].iter().map(|t| unhex(t)).collect();
    hmi.windows(head.len() + 4).any(|w| w[0] == head[0] && w[..head.len()] == head[..] && tails.iter().any(|t| w[head.len()..] == t[..]))
}

/// a file of hu-omap, whole (code 0 and not empty), else None
pub(crate) fn fetch(nbt: &Nbt, on: &str, path: &str, secs: u64) -> R<Option<Vec<u8>>> {
    let (code, data) = nbt.run_t(&format!("{on}/bin/cat {path}"), b"", false, secs)?;
    Ok((code == 0 && !data.is_empty()).then_some(data))
}

/// the files into the upload folder, each read back and compared (the installer's send)
pub(crate) fn stage(nbt: &Nbt, on: &str, files: &[(String, &[u8])]) -> R<()> {
    let (code, _) = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {STAGE}; mkdir -p {STAGE}/CarPlayMenu'"), b"", false)?;
    if code != 0 {
        return Err("Could not make the upload folder on the head unit (storage full or read-only?). Nothing was installed.".into());
    }
    for (rel, data) in files {
        let path = format!("{STAGE}/{rel}");
        nbt.run(&format!("{on}/bin/ksh -c 'cat > {path}'"), data, true)?;
        if fetch(nbt, on, &path, 180)?.as_deref() != Some(data) {
            return Err(format!("{LINK} (the upload of {rel} arrived different)"));
        }
    }
    Ok(())
}

pub(crate) fn unstage(nbt: &Nbt, on: &str) {
    let _ = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {STAGE}'"), b"", false);
}

/// the release's installer on the head unit, its lines shown indented; (exit code, output)
pub(crate) fn on_unit(nbt: &Nbt, on: &str, args: &str, secs: u64) -> R<(i32, String)> {
    // its output goes to a file on the unit, read after: a dropped link never cuts the installer off half way
    // (writing to the closed link would stop it)
    let (code, out) = nbt.run_t(&on_unit_cmd(on, args), b"", false, secs)?;
    let out = String::from_utf8_lossy(&out).into_owned();
    out.lines().filter(|l| !l.trim().is_empty()).for_each(|l| println!("    {l}"));
    Ok((code, out))
}

/// The whole line runs on hu-omap, the log's redirect and read-back too: from hu-jacinto (where a real EVO's SSH answers,
/// 12-18 customer) `on -f hu-omap` took only the first command, the redirect into hu-omap's /fs/sda1 failed on
/// hu-jacinto, and the installer stopped (1) with no output and never ran.
pub(crate) fn on_unit_cmd(on: &str, args: &str) -> String {
    format!("{on}/bin/ksh -c '/bin/sh {STAGE}/{SCRIPT} {args} > {STAGE}/run.log 2>&1 < /dev/null; R=$?; cat {STAGE}/run.log; exit $R'")
}

#[test]
pub(crate) fn on_unit_runs_wholly_on_omap() {
    let c = on_unit_cmd("on -f hu-omap ", "install --yes");
    let inside = c.strip_prefix("on -f hu-omap /bin/ksh -c '").and_then(|r| r.strip_suffix("'")).expect("one quoted line on hu-omap");
    assert!(inside.contains("> /fs/sda1/opt/carplay-advanced-upload/run.log") && inside.ends_with("exit $R") && !inside.contains('\''));
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A zip here of every regular file the install may replace or shadow (links are the plugin's own: their originals are in
/// the folders); the start script must be among them. Returns how many files.
pub(crate) fn backup_here(nbt: &Nbt, on: &str, target: &Path) -> R<usize> {
    let list = nbt.read(&format!(
        "{on}/bin/ksh -c 'walk() {{ for f in \"$1\"/*; do if [ -d \"$f\" ] && [ ! -L \"$f\" ]; then walk \"$f\"; \
         elif [ -f \"$f\" ] && [ ! -L \"$f\" ]; then echo \"$f\"; fi; done; }}; for p in {}; do [ -f $p ] && [ ! -L $p ] && echo $p; done; \
         for d in {}; do [ -d $d ] && [ ! -L $d ] && walk $d; done; true'",
        BACKUP_FILES.join(" "), BACKUP_DIRS.join(" ")
    ))?;
    let paths: Vec<&str> = list.lines().map(str::trim).filter(|p| p.starts_with('/') && p[1..].split('/').all(safe_name)).collect();
    if !paths.contains(&START_SCREEN) {
        return Err("Could not read the head unit's start script (/bin/start_screen.sh). Nothing was written.".into());
    }
    let file = std::fs::File::create(target).map_err(|e| format!("cannot save {}: {e}. Nothing was written.", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for p in &paths {
        let data = fetch(nbt, on, p, 300)?.ok_or_else(|| format!("Could not copy {p} from the head unit. Nothing was written."))?;
        zip.start_file(&p[1..], opt).map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| format!("cannot save {}: {e}. Nothing was written.", target.display()))?;
    Ok(paths.len())
}

pub(crate) fn aa_installed(nbt: &Nbt, on: &str) -> R<bool> {
    Ok(nbt.read(&format!("{on}/bin/ksh -c '[ -d {} ] || [ -f /opt/aa/nbt-aad ] && echo AA_ON; true'", crate::unit_probe::AA_PLUGIN))?.contains("AA_ON"))
}

pub(crate) fn install(nbt: &Nbt, on: &str, rel: &Release, backup_dir: &Path) -> R<()> {
    println!("NBT EVO head unit: CarPlay Advanced Settings {VERSION} (nbtevo-carplay-advanced by st1ng)");
    println!("  note    This does NOT activate CarPlay: CarPlay must already work in this car. It adds full screen, knob and HUD directions to it.");
    let version = nbt.read(&format!("{on}/bin/cat {HMI_VERSION} 2>/dev/null"))?;
    let version: String = version.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    println!("  software {}", if version.is_empty() { "unknown" } else { &version });
    if !nbt.read(&format!("{on}/bin/ksh -c '[ -f {CONN_LIB} ] && echo CARPLAY_SW; true'"))?.contains("CARPLAY_SW") {
        return Err("This head unit's software has no CarPlay part, and CarPlay Advanced Settings improves CarPlay that already works: \
            it cannot work here. Nothing was installed.".into());
    }
    // 1. which software, by hash: read here, the head unit has no hash tool
    println!("  reading the HMI program to identify the software (about 60 MB, up to a few minutes) ...");
    let zipped = nbt.read(&format!("{on}/bin/ksh -c '[ -f {HMI_BIN} ] && echo EVO_ZIPPED'"))?.contains("EVO_ZIPPED");
    let hmi = fetch(nbt, on, if zipped { HMI_BIN } else { HMI_BIN_PLAIN }, 900)?
        .ok_or("Could not read the head unit's HMI program. Nothing was written. Restart the head unit and try again.")?;
    let (id6, hmi_sum) = (is_id6(&hmi), sha256_hex(&hmi));
    drop(hmi);
    let conn_sum = fetch(nbt, on, CONN_LIB, 180)?.map_or_else(|| "missing".into(), |d| sha256_hex(&d));
    let software = if id6 { None } else { supported_as(&supported_table(&String::from_utf8_lossy(&rel.script)), &hmi_sum, &conn_sum) };
    let (kind, mode) = match (id6, &software) {
        (true, _) => ("id6", "hud"),
        (false, Some(_)) => ("id5", "full"),
        (false, None) => ("id5", "hud"),
    };
    match (id6, &software) {
        (true, _) => println!("  ok      iDrive 6: CarPlay directions in the cluster and HUD (full screen, knob tilts and touchpad come from iDrive 6 itself, by coding)"),
        (false, Some(s)) => println!("  ok      iDrive 5, software {s}, known to the project (checked by hash): full install"),
        (false, None) => {
            println!("  note    iDrive 5 software the project does not list yet (HmiMain3D sha256 {hmi_sum}):");
            println!("          CarPlay directions in the cluster and HUD only, no change to the HMI program. Nothing for you to do: when the");
            println!("          project lists this software, a newer version of this app does the full install.");
        }
    }
    // 2. a copy here of every file the run may replace or shadow, before anything is sent (the installer's pre_backup)
    let copy = backup_dir.join(format!("nbtevo-backup-{}.zip", now()));
    let n = backup_here(nbt, on, &copy)?;
    println!("  saved   {n} head unit files as they are now: {}", copy.display());
    // 3. the installer and the plugin files into the upload folder, each compared
    let mut files: Vec<(String, &[u8])> = vec![(SCRIPT.into(), &rel.script)];
    files.extend(rel.plugin.iter().map(|(n, d)| (format!("CarPlayMenu/{n}"), &d[..])));
    println!("  send    the installer and {} plugin files", rel.plugin.len());
    stage(nbt, on, &files)?;
    // 4. the project's installer: it checks everything again, backs up, installs, and puts all back if a step fails
    println!("  the project's installer on the head unit:");
    let hmi_arg = software.map(|s| format!(" --hmi {s}")).unwrap_or_default();
    let (code, out) = on_unit(nbt, on, &format!("install --payload {STAGE}/CarPlayMenu --kind {kind} --mode {mode}{hmi_arg} --yes"), 1800)
        .map_err(|e| if e.starts_with(LINK) { format!("{RUNNING}: {e}") } else { e })?;
    unstage(nbt, on);
    if code != 0 || !out.contains("SUCCESS: install completed") {
        let last = out.lines().rev().find(|l| l.contains("ERROR")).or_else(|| out.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("").trim();
        return Err(format!("The installer stopped ({code}): {last}\nNothing is half-done: what it changed it put back; its backups stay on the head unit (/var/opt/carplay-advanced-backups)."));
    }
    if mode == "full" {
        println!("\nDone. After the restart: Media/Radio > CarPlay Advanced Settings (new options start off; earlier settings are kept).");
    } else {
        println!("\nDone. CarPlay directions start with the next CarPlay connection; the menu (Media/Radio > CarPlay Advanced Settings) shows after the restart on cars coded for apps.");
    }
    Ok(())
}

/// true when something was removed (then the head unit needs a restart)
pub(crate) fn uninstall(nbt: &Nbt, on: &str, rel: &Release) -> R<bool> {
    stage(nbt, on, &[(SCRIPT.into(), &rel.script)])?;
    let r = on_unit(nbt, on, "uninstall --yes", 600);
    unstage(nbt, on);
    let (code, out) = r?;
    if code == 0 && out.contains("Already uninstalled") {
        println!("Not installed: nothing to remove.");
        return Ok(false);
    }
    if code != 0 || !out.contains("SUCCESS: uninstall completed") {
        return Err(format!("Could not remove it ({code}). Turn the ignition off and on, then try again; the backups stay on the head unit."));
    }
    println!("Uninstalled: the head unit is as before. Restart it now.");
    Ok(true)
}

pub(crate) fn status(nbt: &Nbt, on: &str, rel: &Release) -> R<String> {
    stage(nbt, on, &[(SCRIPT.into(), &rel.script)])?;
    let r = on_unit(nbt, on, "status", 120);
    unstage(nbt, on);
    Ok(r?.1)
}

pub(crate) fn check(nbt: &Nbt, on: &str, rel: &Release) -> R<()> {
    println!("NBT EVO head unit: what is installed (the project's installer, status; reads only)");
    let out = status(nbt, on, rel)?;
    if out.contains("Plugin: installed") {
        println!("\nAll good. CarPlay Advanced Settings is installed: Media/Radio > CarPlay Advanced Settings (if it does not show, click Reboot head unit once).");
    } else if out.contains("Plugin: not installed") && aa_installed(nbt, on)? {
        println!("\nTo do:\n  - CarPlay Advanced Settings is not installed. Android Auto (NBT-AAD) is: only one of them at a time (pick Android Auto to see it).");
    } else if out.contains("Plugin: not installed") {
        println!("\nTo do:\n  - CarPlay Advanced Settings is not installed: click Install. It adds to CarPlay that already works in this car (it does not activate CarPlay).");
    } else {
        return Err("The head unit gave no status. Click Reboot head unit, wait until iDrive has started, then try again.".into());
    }
    Ok(())
}

/// the installer's restart (the head unit's own appreset, else the plugin's libcpreboot.so); a lost link is the restart
pub(crate) fn reboot(nbt: &Nbt, on: &str, rel: &Release) -> R<()> {
    let reboot_lib = rel.plugin.iter().find(|(n, _)| n == "libcpreboot.so").map(|(_, d)| &d[..]).unwrap_or_default();
    stage(nbt, on, &[(SCRIPT.into(), &rel.script), ("libcpreboot.so".into(), reboot_lib)])?;
    match on_unit(nbt, on, "restart", 90) {
        Ok((0, _)) => Ok(println!("The head unit is restarting; it is back in about a minute.")),
        // the unit went down under the command: the channel closed, or no answer any more
        Err(e) if e.starts_with(LINK) && (e.contains("no exit status") || e.contains("(timeout")) => {
            Ok(println!("The head unit is restarting (if the screen did not restart within 2 minutes: turn the ignition off and on)."))
        }
        // the installer's own "did not restart" is 3; any other code from hu-jacinto is `on -f hu-omap` losing the
        // board that is going down: it is restarting (the upload folder is cleared by the next run)
        Ok((3, _)) => {
            unstage(nbt, on);
            Err("restart failed (3)".into())
        }
        Ok((_, _)) if !on.is_empty() => Ok(println!("The head unit is restarting (if the screen did not restart within 2 minutes: turn the ignition off and on).")),
        Ok((c, _)) => Err(format!("restart failed ({c})")), // already on hu-omap: no board was lost, the script itself failed
        Err(e) => Err(e),
    }
}

pub(crate) fn cpa_installed(nbt: &Nbt, on: &str) -> R<bool> {
    Ok(nbt.read(&format!("{on}/bin/ksh -c '[ -d {CPA_PLUGIN} ] && echo CPA_ON; true'"))?.contains("CPA_ON"))
}

/// One action on a detected unit, for a caller that has already asked the user (the Mac app). Install and remove end with the
/// project's own restart when `restart` is set, as the Windows installer's "reboot now" does.
pub(crate) fn apply(nbt: &Nbt, on: &str, action: &str, rel: &Release, backup_dir: &Path, restart: bool) -> R<()> {
    match action {
        "install" => {
            if aa_installed(nbt, on)? {
                return Err("Android Auto (NBT-AAD) is installed on this head unit. It and CarPlay Advanced Settings both use the cluster and the HUD \
                    and were never tested together, so only one of them at a time. Nothing was installed.".into());
            }
            println!("Package CarPlay Advanced Settings {VERSION}, {} plugin files", rel.plugin.len());
            let r = install(nbt, on, rel, backup_dir);
            // a link lost while its installer runs: the upload stays, the installer may still be using it
            if r.as_ref().is_err_and(|e| !e.starts_with(RUNNING)) {
                unstage(nbt, on);
            }
            r?;
            if restart {
                if let Err(e) = reboot(nbt, on, rel) {
                    println!("\nCarPlay Advanced Settings is installed. Only the automatic restart did not work ({e}).");
                }
            }
            Ok(())
        }
        "uninstall" if !cpa_installed(nbt, on)? => Ok(println!("CarPlay Advanced Settings: Not installed: nothing to remove.")),
        "uninstall" => {
            if uninstall(nbt, on, rel)? && restart {
                reboot(nbt, on, rel)?;
            }
            Ok(())
        }
        "check" => check(nbt, on, rel),
        "restart" => reboot(nbt, on, rel),
        other => Err(format!("unknown action {other}")),
    }
}
