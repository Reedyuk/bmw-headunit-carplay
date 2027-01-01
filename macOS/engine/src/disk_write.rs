//! `media-restore` and `radxa-make`: the only engine actions that write to a disk. Both refuse anything but one whole,
//! external, removable disk that the user named and then typed again to confirm; an empty confirmation is a cancellation
//! and changes nothing. Disk commands go through `Disks`, so the tests run against a scripted Mac with other disks on it.
use crate::card_image::{edit_config, write_card, CHUNK, IMAGE_BYTES, IMAGE_SHA256, IMAGE_XZ_BYTES};
use crate::media::{list, parse};
use crate::radxa_card::{edit_before, wifi_ok};
use crate::R;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::process::Command;

/// a "card" bigger than this is more likely somebody's backup disk
const LARGEST: u64 = 600_000_000_000;

pub(crate) trait Device: Read + Write + Seek {}
impl<T: Read + Write + Seek> Device for T {}

pub(crate) trait Disks {
    /// `diskutil <args>`: its standard output, or its error text
    fn diskutil(&self, args: &[&str]) -> R<String>;
    fn open(&self, disk: &str) -> R<Box<dyn Device>>;
}

pub(crate) struct System;

impl Disks for System {
    fn diskutil(&self, args: &[&str]) -> R<String> {
        let out = Command::new("/usr/sbin/diskutil").args(args).output().map_err(|e| format!("diskutil did not start: {e}"))?;
        if !out.status.success() {
            return Err(format!("diskutil {} failed: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn open(&self, disk: &str) -> R<Box<dyn Device>> {
        let path = format!("/dev/r{disk}");
        let file = std::fs::OpenOptions::new().read(true).write(true).open(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                format!("{path}: writing to a disk needs administrator rights. Nothing was written.")
            } else {
                format!("{path}: {e}. Nothing was written.")
            }
        })?;
        Ok(Box::new(file))
    }
}

/// A verified target. Only `target` builds one.
pub(crate) struct Target {
    pub disk: String,
    pub bytes: u64,
}

fn whole_disk_name(disk: &str) -> bool {
    disk.strip_prefix("disk").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The one gate before any write: the user named a whole disk, typed it again, and diskutil agrees it is an external,
/// removable USB or SD disk that is not the one macOS runs from and is a plausible size.
pub(crate) fn target(d: &dyn Disks, disk: &str, confirm: &str, smallest: u64) -> R<Target> {
    if confirm.is_empty() {
        return Err("Cancelled. Nothing was changed.".into());
    }
    if !whole_disk_name(disk) {
        return Err(format!("\"{disk}\" is not a whole disk (like disk4). Nothing was changed."));
    }
    if confirm != disk {
        return Err(format!("The confirmation \"{confirm}\" does not match {disk}. Nothing was changed."));
    }
    let external = parse(&d.diskutil(&["list", "-plist", "external", "physical"])?).ok_or("diskutil's disk list could not be read. Nothing was changed.")?;
    let listed = external["WholeDisks"].as_array().is_some_and(|w| w.iter().any(|x| x.as_str() == Some(disk)));
    if !listed {
        return Err(format!("{disk} is not an external physical disk. Nothing was changed."));
    }
    let info = parse(&d.diskutil(&["info", "-plist", disk])?).ok_or("diskutil's disk information could not be read. Nothing was changed.")?;
    let flag = |k: &str| info[k].as_bool();
    let bus = info["BusProtocol"].as_str().unwrap_or("");
    let bytes = info["TotalSize"].as_u64().or(info["Size"].as_u64()).unwrap_or(0);
    let refuse = |why: &str| Err(format!("{disk} {why}. Nothing was changed."));
    if flag("WholeDisk") != Some(true) {
        return refuse("is not a whole disk");
    }
    if flag("Internal") != Some(false) || !matches!(bus, "USB" | "Secure Digital") {
        return refuse("is not a removable USB or SD disk");
    }
    if flag("RemovableMedia") != Some(true) && flag("Removable") != Some(true) {
        return refuse("is a fixed external drive, not a stick or card");
    }
    if flag("SystemImage") == Some(true) {
        return refuse("is a disk image");
    }
    let running = parse(&d.diskutil(&["info", "-plist", "/"])?).and_then(|r| r["ParentWholeDisk"].as_str().map(String::from));
    let Some(running) = running else { return refuse("cannot be checked against the disk macOS runs from") };
    if running == disk {
        return refuse("holds macOS itself");
    }
    if bytes < smallest {
        return refuse("is too small for this");
    }
    if bytes > LARGEST {
        return refuse("is too big to be a stick or card (a backup disk?)");
    }
    Ok(Target { disk: disk.to_string(), bytes })
}

/// A normal, empty FAT32 stick again. Only the named disk is touched.
pub(crate) fn restore(d: &dyn Disks, request: &Value) -> R<Value> {
    let text = |k: &str| request[k].as_str().unwrap_or("");
    let t = target(d, text("disk"), text("confirm"), 1)?;
    d.diskutil(&["unmountDisk", &t.disk])?;
    d.diskutil(&["eraseDisk", "FAT32", "BMWSTICK", "MBRFormat", &t.disk])?;
    let after = list(&d.diskutil(&["list", "-plist", &t.disk])?)?;
    let volumes = after["disks"][0]["volumes"].as_array().cloned().unwrap_or_default();
    let normal = volumes.iter().filter(|v| v["filesystem"].as_str().is_some_and(|f| f.starts_with("DOS_FAT"))).count() == 1;
    if !normal {
        return Err(format!("{} is not a normal stick yet. Take it out, look for a little lock switch (off), put it in again, then try again. The same again: it is worn out.", t.disk));
    }
    Ok(json!({"restored": t.disk, "bytes": t.bytes}))
}

/// The official image's numbers: its packed sha256 and size, and its unpacked size
pub(crate) struct Image {
    pub sha256: String,
    pub packed: u64,
    pub unpacked: u64,
}

impl Image {
    pub(crate) fn official() -> Image {
        Image { sha256: IMAGE_SHA256.into(), packed: IMAGE_XZ_BYTES, unpacked: IMAGE_BYTES }
    }
}

fn packed_sum(file: &mut std::fs::File) -> R<(u64, String)> {
    let (mut sum, mut buf, mut len) = (Sha256::new(), vec![0u8; CHUNK], 0u64);
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("cannot read the Radxa image: {e}"))?;
        if n == 0 {
            break;
        }
        sum.update(&buf[..n]);
        len += n as u64;
    }
    Ok((len, sum.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// Stops the image stream as soon as the app drops the cancel file, so a write can be abandoned at the next block.
struct Cancellable<'a, T> {
    inner: T,
    file: Option<&'a str>,
    hit: &'a std::cell::Cell<bool>,
}

impl<T: Read> Read for Cancellable<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.file.is_some_and(|f| std::path::Path::new(f).exists()) {
            self.hit.set(true);
            return Err(std::io::Error::new(std::io::ErrorKind::Other, "cancelled"));
        }
        self.inner.read(buf)
    }
}

/// Radxa OS onto the named card with the home Wi-Fi in its first-boot file; every byte is read back.
pub(crate) fn make(d: &dyn Disks, request: &Value, image: &Image, say: &mut dyn FnMut(&str)) -> R<Value> {
    let text = |k: &str| request[k].as_str().unwrap_or("");
    let (ssid, pass) = (text("ssid"), text("password"));
    // everything that can be refused is refused before the disk is touched
    wifi_ok(ssid, pass)?;
    let t = target(d, text("disk"), text("confirm"), image.unpacked)?;
    let path = text("image");
    // one open handle for both the check and the write, so the file cannot change in between
    let mut file = std::fs::File::open(path).map_err(|e| format!("cannot read the Radxa image {path}: {e}"))?;
    let (len, sum) = packed_sum(&mut file)?;
    if len != image.packed || sum != image.sha256 {
        return Err("The Radxa image is not the official release (its size or sha256 differs). Nothing was erased.".into());
    }
    d.diskutil(&["unmountDisk", &t.disk])?;
    let mut card = d.open(&t.disk)?;
    std::io::Seek::rewind(&mut file).map_err(|e| e.to_string())?;
    let hit = std::cell::Cell::new(false);
    let mut xz = lzma_rust2::XzReader::new(Cancellable { inner: std::io::BufReader::with_capacity(1 << 20, file), file: request["cancel"].as_str(), hit: &hit }, false);
    if let Err(e) = write_card(&mut xz, &mut card, image.unpacked, |phase, done| say(&format!("card {phase} {}%", done * 100 / image.unpacked))) {
        return Err(if hit.get() {
            format!("Cancelled part-way. {} holds an unfinished card and will not start. Write it again, or restore it as a stick.", t.disk)
        } else {
            e
        });
    }
    edit_config(&mut card, |t| edit_before(t, ssid, pass))?;
    drop(card);
    Ok(json!({"written": t.disk, "bytes": image.unpacked}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn plist(body: &str) -> String {
        format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>{body}</dict></plist>")
    }

    /// a Mac with its own disk0 (holding /), an external stick disk4, a big external backup disk5 and an SD card disk6
    struct Mac {
        log: RefCell<Vec<String>>,
        opened: RefCell<Vec<String>>,
        erased_into_fat32: bool,
    }

    fn mac() -> Mac {
        Mac { log: RefCell::new(vec![]), opened: RefCell::new(vec![]), erased_into_fat32: true }
    }

    fn info(whole: bool, internal: bool, bus: &str, bytes: u64, parent: &str) -> String {
        let b = |v: bool| if v { "<true/>" } else { "<false/>" };
        plist(&format!("<key>WholeDisk</key>{}<key>Internal</key>{}<key>RemovableMedia</key>{}<key>BusProtocol</key><string>{bus}</string><key>TotalSize</key><integer>{bytes}</integer><key>ParentWholeDisk</key><string>{parent}</string>", b(whole), b(internal), b(parent != "disk7")))
    }

    impl Disks for Mac {
        fn diskutil(&self, args: &[&str]) -> R<String> {
            self.log.borrow_mut().push(args.join(" "));
            Ok(match args {
                ["list", "-plist", "external", "physical"] => plist("<key>WholeDisks</key><array><string>disk4</string><string>disk5</string><string>disk6</string><string>disk7</string></array>"),
                ["info", "-plist", "/"] => info(false, true, "Apple Fabric", 500_000_000_000, "disk0"),
                ["info", "-plist", "disk0"] => info(true, true, "Apple Fabric", 500_000_000_000, "disk0"),
                ["info", "-plist", "disk4"] => info(true, false, "USB", 32_000_000_000, "disk4"),
                ["info", "-plist", "disk7"] => info(true, false, "USB", 64_000_000_000, "disk7"),
                ["info", "-plist", "disk5"] => info(true, false, "USB", 2_000_000_000_000, "disk5"),
                ["info", "-plist", "disk6"] => info(true, false, "Secure Digital", 4_000_000_000, "disk6"),
                ["info", "-plist", "disk4s1"] => info(false, false, "USB", 1, "disk4"),
                ["unmountDisk", _] | ["eraseDisk", ..] => String::new(),
                ["list", "-plist", "disk4"] => plist(&format!(
                    "<key>AllDisksAndPartitions</key><array><dict><key>DeviceIdentifier</key><string>disk4</string><key>Size</key><integer>32000000000</integer><key>Partitions</key><array><dict><key>DeviceIdentifier</key><string>disk4s1</string><key>Content</key><string>{}</string><key>VolumeName</key><string>BMWSTICK</string><key>Size</key><integer>31999000000</integer></dict></array></dict></array>",
                    if self.erased_into_fat32 { "DOS_FAT_32" } else { "Apple_HFS" }
                )),
                other => return Err(format!("unscripted diskutil {other:?}")),
            })
        }
        fn open(&self, disk: &str) -> R<Box<dyn Device>> {
            self.opened.borrow_mut().push(disk.into());
            Ok(Box::new(std::io::Cursor::new(vec![0u8; 16])))
        }
    }

    fn ask(disk: &str, confirm: &str) -> Value {
        json!({"disk": disk, "confirm": confirm})
    }

    #[test]
    fn a_fixed_external_drive_is_refused() {
        let m = mac();
        let err = restore(&m, &ask("disk7", "disk7")).unwrap_err();
        assert!(err.contains("fixed external drive"), "{err}");
        assert!(!changed(&m));
    }

    fn changed(m: &Mac) -> bool {
        m.log.borrow().iter().any(|c| c.starts_with("unmountDisk") || c.starts_with("eraseDisk")) || !m.opened.borrow().is_empty()
    }

    #[test]
    fn restore_erases_only_the_confirmed_disk_and_checks_the_result() {
        let m = mac();
        let r = restore(&m, &ask("disk4", "disk4")).unwrap();
        assert_eq!(r["restored"], "disk4");
        let log = m.log.borrow();
        let writes: Vec<&String> = log.iter().filter(|c| c.starts_with("unmountDisk") || c.starts_with("eraseDisk")).collect();
        assert_eq!(writes, ["unmountDisk disk4", "eraseDisk FAT32 BMWSTICK MBRFormat disk4"]);
        // nothing else on the Mac was named by any command except to look at it
        assert!(log.iter().filter(|c| c.contains("disk0") || c.contains("disk5") || c.contains("disk6")).all(|c| c.starts_with("info") || c.starts_with("list")));
    }

    #[test]
    fn cancelling_or_a_mistyped_confirmation_changes_nothing() {
        for (disk, confirm) in [("disk4", ""), ("disk4", "disk5"), ("disk4", "disk")] {
            let m = mac();
            assert!(restore(&m, &ask(disk, confirm)).is_err(), "{confirm}");
            assert!(!changed(&m));
        }
        let m = mac();
        assert!(restore(&m, &ask("disk4", "")).unwrap_err().starts_with("Cancelled"));
        assert!(m.log.borrow().is_empty(), "cancelling does not even look at the disks");
    }

    #[test]
    fn the_wrong_targets_are_refused_before_any_change() {
        for (disk, why) in [
            ("disk0", "not an external physical disk"), // the Mac's own
            ("disk4s1", "not a whole disk"),
            ("/dev/disk4", "not a whole disk"),
            ("disk4; rm -rf /", "not a whole disk"),
            ("", "not a whole disk"),
            ("disk5", "too big"),
            ("disk9", "not an external physical disk"),
        ] {
            let m = mac();
            let err = restore(&m, &ask(disk, if disk.is_empty() { "x" } else { disk })).unwrap_err();
            assert!(err.contains(why), "{disk}: {err}");
            assert!(err.ends_with("Nothing was changed."), "{err}");
            assert!(!changed(&m), "{disk}");
        }
    }

    #[test]
    fn a_stick_that_does_not_come_back_as_fat32_is_reported() {
        let m = Mac { erased_into_fat32: false, ..mac() };
        assert!(restore(&m, &ask("disk4", "disk4")).unwrap_err().contains("not a normal stick"));
    }

    #[test]
    fn making_a_card_refuses_everything_wrong_before_erasing() {
        let good = |over: Value| {
            let mut r = json!({"disk": "disk6", "confirm": "disk6", "image": "/nonexistent.img.xz", "ssid": "Home", "password": "pass1234"});
            for (k, v) in over.as_object().unwrap() {
                r[k] = v.clone();
            }
            r
        };
        let img = Image::official();
        let mut say = |_: &str| {};
        for (req, why) in [
            (good(json!({"ssid": ""})), "Wi-Fi"),
            (good(json!({"confirm": ""})), "Cancelled"),
            (good(json!({"confirm": "disk4"})), "does not match"),
            (good(json!({"disk": "disk4", "confirm": "disk4"})), "cannot read the Radxa image"),
            (good(json!({})), "is too small"), // the 4 GB card cannot hold the 8 GB image
        ] {
            let m = mac();
            let err = make(&m, &req, &img, &mut say).unwrap_err();
            assert!(err.contains(why), "{err}");
            assert!(!changed(&m), "{err}");
        }
    }

    #[test]
    fn an_image_that_is_not_the_official_release_is_refused_before_erasing() {
        let dir = std::env::temp_dir().join(format!("radxa-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fake.img.xz");
        std::fs::write(&path, b"not the image").unwrap();
        let m = mac();
        let req = json!({"disk": "disk4", "confirm": "disk4", "image": path.to_str().unwrap(), "ssid": "Home", "password": "pass1234"});
        let err = make(&m, &req, &Image { unpacked: 1, ..Image::official() }, &mut |_| {}).unwrap_err();
        assert!(err.contains("not the official release") && err.ends_with("Nothing was erased."), "{err}");
        assert!(!changed(&m));
        let missing = json!({"disk": "disk4", "confirm": "disk4", "image": "/nonexistent.img.xz", "ssid": "Home", "password": "pass1234"});
        assert!(make(&m, &missing, &Image { unpacked: 1, ..Image::official() }, &mut |_| {}).unwrap_err().contains("cannot read the Radxa image"));
        assert!(!changed(&m));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_cancelled_write_stops_and_says_the_card_is_unfinished() {
        let dir = std::env::temp_dir().join(format!("radxa-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("card.img");
        std::fs::write(&raw, vec![7u8; 4 << 20]).unwrap();
        if !Command::new("xz").arg("-kf").arg(&raw).status().is_ok_and(|s| s.success()) {
            return; // no xz on this machine
        }
        let packed = dir.join("card.img.xz");
        let (len, sha256) = packed_sum(&mut std::fs::File::open(&packed).unwrap()).unwrap();
        let image = Image { sha256, packed: len, unpacked: 4 << 20 };
        let cancel = dir.join("cancel");
        std::fs::write(&cancel, b"").unwrap();
        let m = mac();
        let req = json!({"disk": "disk4", "confirm": "disk4", "image": packed.to_str().unwrap(), "ssid": "Home", "password": "pass1234", "cancel": cancel.to_str().unwrap()});
        let err = make(&m, &req, &image, &mut |_| {}).unwrap_err();
        assert!(err.starts_with("Cancelled part-way") && err.contains("disk4"), "{err}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_real_mac_refuses_when_not_root_or_not_there() {
        // no such disk: diskutil's own answer is an error and nothing is changed
        assert!(target(&System, "disk999", "disk999", 1).is_err());
        assert!(System.open("disk999").is_err());
    }
}
