//! Make SD card: the Radxa's system onto the SD card in this laptop, without another program.
//!   radxa-make  (the window, no special rights): finds the one card, gets and checks the image, starts sd-write as
//!               administrator (Windows asks)
//!   sd-write    (as administrator): looks at the card again, writes the image, reads every byte back, then puts the
//!               home Wi-Fi into its first-boot file. Straight into its FAT16 partition: the image marks that one as a
//!               Linux partition, so Windows gives it no drive letter (owner's stick, 12-23)
//!   sd-wifi     (as administrator): only that last step, on a card made before
//!   sd-clear    (as administrator): such a card back to a normal, empty FAT32 stick for the CIC and Open SSH pages
//!   stick-normal Make it normal: any stick or card back to a normal one, whatever is on it (sd-empty as administrator)
//! It erases a whole disk, so only a removable USB / SD disk counts as a card, never one Windows or this app runs from,
//! and only when there is exactly one.
use crate::card_image::{config_part, edit_config, write_card, Summed, FILE, IMAGE_BYTES as BYTES, IMAGE_SHA256 as SHA256, IMAGE_XZ_BYTES as XZ_BYTES};
use crate::{system_cmd, test_hook, Opts, R};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LARGEST: u64 = 600_000_000_000; // a "card" bigger than this is more likely somebody's backup disk

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    disk: u32,
    name: String,
    bytes: u64,
}

impl Card {
    fn text(&self) -> String {
        format!("{} ({:.0} GB)", self.name, self.bytes as f64 / 1e9)
    }
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn sizes() -> (String, u64, u64) {
    let n = |k: &str, d: u64| test_hook(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    (test_hook("NBT_TEST_SD_SHA256").unwrap_or_else(|| SHA256.into()), n("NBT_TEST_SD_XZ", XZ_BYTES), n("NBT_TEST_SD_BYTES", BYTES))
}

/// may this disk be erased as a card? Everything must fit; anything unknown is a no.
fn is_card(removable: bool, bus: u32, bytes: u64, runs_from_it: bool, need: u64) -> bool {
    const USB: u32 = 7;
    const SD: u32 = 12;
    const MMC: u32 = 13;
    removable && matches!(bus, USB | SD | MMC) && !runs_from_it && bytes >= need && bytes <= LARGEST
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    #[link(name = "kernel32")]
    extern "system" {
        fn DeviceIoControl(h: *mut core::ffi::c_void, code: u32, i: *const u8, il: u32, o: *mut u8, ol: u32, got: *mut u32, ov: *mut core::ffi::c_void) -> i32;
        fn FindFirstVolumeW(name: *mut u16, len: u32) -> *mut core::ffi::c_void;
        fn FindNextVolumeW(h: *mut core::ffi::c_void, name: *mut u16, len: u32) -> i32;
        fn FindVolumeClose(h: *mut core::ffi::c_void) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn WaitForSingleObject(h: *mut core::ffi::c_void, ms: u32) -> u32;
    }
    /// says when that program has ended. Not allowed to look: taken as still there.
    pub fn ended(pid: u32) -> impl Fn() -> bool {
        let h = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE; kept until this program ends
        let none = h.is_null() && std::io::Error::last_os_error().raw_os_error() == Some(87); // no such program
        move || none || (!h.is_null() && unsafe { WaitForSingleObject(h, 0) } == 0)
    }
    fn ioctl(f: &File, code: u32, input: &[u8], out: &mut [u8]) -> Option<usize> {
        let mut got = 0u32;
        let ok = unsafe { DeviceIoControl(f.as_raw_handle() as _, code, input.as_ptr(), input.len() as u32, out.as_mut_ptr(), out.len() as u32, &mut got, std::ptr::null_mut()) };
        (ok != 0).then_some(got as usize)
    }
    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }
    /// only looks: no right to read or write
    fn look(path: &str) -> Option<File> {
        std::fs::OpenOptions::new().access_mode(0).share_mode(3).open(path).ok()
    }
    /// the disk a drive letter is on
    fn disk_of(letter: char) -> Option<u32> {
        disk_at(&format!(r"\\.\{letter}:"))
    }
    fn disk_at(volume: &str) -> Option<u32> {
        let mut b = [0u8; 12];
        ioctl(&look(volume)?, 0x2D1080, &[], &mut b)?; // IOCTL_STORAGE_GET_DEVICE_NUMBER
        (u32_at(&b, 0) == 7).then(|| u32_at(&b, 4)) // FILE_DEVICE_DISK: CD drives are numbered on their own, from 0 too
    }
    /// every volume Windows knows, with a drive letter or without: \\?\Volume{...}
    fn volumes() -> Vec<String> {
        let (mut b, mut v) = ([0u16; 64], Vec::new());
        unsafe {
            let h = FindFirstVolumeW(b.as_mut_ptr(), b.len() as u32);
            if h as isize == -1 {
                return v;
            }
            loop {
                let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
                v.push(String::from_utf16_lossy(&b[..end]).trim_end_matches('\\').to_string());
                if FindNextVolumeW(h, b.as_mut_ptr(), b.len() as u32) == 0 {
                    break;
                }
            }
            FindVolumeClose(h);
        }
        v
    }
    pub fn has_letter(card: &Card) -> bool {
        ('A'..='Z').any(|l| disk_of(l) == Some(card.disk))
    }

    pub fn cards(need: u64) -> Vec<Card> {
        let letter = |p: Option<String>| p.and_then(|p| p.chars().next()).filter(char::is_ascii_alphabetic);
        let windows = letter(std::env::var("SystemRoot").ok());
        let app = letter(std::env::current_exe().ok().map(|p| p.display().to_string()));
        // which disk Windows runs from must be known, else nothing here is safe to erase
        let Some(system) = windows.and_then(disk_of) else { return vec![] };
        let mine = app.and_then(disk_of);
        (0..64).filter_map(|disk| {
            let f = look(&format!(r"\\.\PhysicalDrive{disk}"))?;
            let mut d = [0u8; 1024];
            let got = ioctl(&f, 0x2D1400, &[0; 12], &mut d)?; // IOCTL_STORAGE_QUERY_PROPERTY: STORAGE_DEVICE_DESCRIPTOR
            let mut g = [0u8; 256];
            ioctl(&f, 0x700A0, &[], &mut g)?; // IOCTL_DISK_GET_DRIVE_GEOMETRY_EX; an empty reader fails here
            let bytes = u64::from_le_bytes(g[24..32].try_into().unwrap());
            if got < 32 || !is_card(d[10] != 0, u32_at(&d, 28), bytes, disk == system || Some(disk) == mine, need) {
                return None;
            }
            let part = |at: usize| {
                let o = u32_at(&d, at) as usize;
                if o == 0 || o >= got { return String::new() }
                String::from_utf8_lossy(d[o..got].split(|&b| b == 0).next().unwrap_or(&[])).trim().to_string()
            };
            let name = format!("{} {}", part(12), part(16)).trim().to_string();
            Some(Card { disk, name: if name.is_empty() { "SD card".into() } else { name }, bytes })
        }).collect()
    }

    /// the card, open to write: its volumes closed for everyone else first (kept so while the second value lives)
    pub fn open(card: &Card, erase: bool) -> R<(File, Vec<File>)> {
        let mut held = Vec::new();
        for v in volumes().into_iter().filter(|v| disk_at(v) == Some(card.disk)) {
            let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).open(&v).map_err(|e| format!("SD card: Windows did not open it ({e}). Take it out, put it in again, then click again. Nothing was erased."))?;
            let locked = (0..20).any(|i| {
                if i > 0 { std::thread::sleep(Duration::from_millis(500)) }
                ioctl(&f, 0x90018, &[], &mut []).is_some() // FSCTL_LOCK_VOLUME
            });
            if !locked {
                return Err("SD card: another program uses it. Close its Explorer window, then click again. Nothing was erased.".into());
            }
            let _ = ioctl(&f, 0x90020, &[], &mut []); // FSCTL_DISMOUNT_VOLUME
            held.push(f);
        }
        // straight to the card, nothing kept back in memory: FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH
        let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).custom_flags(0xA000_0000)
            .open(format!(r"\\.\PhysicalDrive{}", card.disk)).map_err(|e| format!("SD card: Windows did not open it for writing ({e}). Is its little lock switch on? Nothing was erased."))?;
        if erase {
            let _ = ioctl(&f, 0x7C100, &[], &mut []); // IOCTL_DISK_DELETE_DRIVE_LAYOUT: its old partitions no longer guard their places
        }
        Ok((f, held))
    }

    /// Windows looks at the new partitions, so the card's Wi-Fi drive comes up
    pub fn seen_again(f: &File) {
        let _ = ioctl(f, 0x70140, &[], &mut []); // IOCTL_DISK_UPDATE_PROPERTIES
    }
}

fn cards(need: u64) -> Vec<Card> {
    if let Some(p) = test_hook("NBT_TEST_SD_FILE") {
        return p.split(';').enumerate().map(|(i, p)| Card { disk: i as u32, name: p.into(), bytes: need }).collect(); // tests: a file is the card
    }
    #[cfg(windows)]
    return win::cards(need);
    #[cfg(not(windows))]
    vec![]
}

/// the one card in this laptop; the window shows its name before the erasing click
pub(crate) fn the_card() -> R<Card> {
    one(cards(sizes().2))
}
/// the one stick or card to make normal: a small one too
fn the_stick() -> R<Card> {
    one(cards(1)).map_err(|e| e.replace("SD card: none found. Put the card (16 GB or more) into this laptop with a card reader",
        "USB stick: none found. Put it into this laptop").replace("SD card: ", "USB stick: ").replace("the Radxa's card", "the one to make normal"))
}
fn one(all: Vec<Card>) -> R<Card> {
    match all.as_slice() {
        [c] => Ok(c.clone()),
        [] => Err("SD card: none found. Put the card (16 GB or more) into this laptop with a card reader, then click again. Nothing was erased.".into()),
        _ => Err(format!("SD card: more than one card or USB stick is in ({}). Leave only the Radxa's card in, then click again. Nothing was erased.",
            all.iter().map(Card::text).collect::<Vec<_>>().join(", "))),
    }
}

pub(crate) fn card_name() -> R<String> {
    the_card().map(|c| c.text())
}
pub(crate) fn stick_name() -> R<String> {
    the_stick().map(|c| c.text())
}

fn file_sum(p: &Path) -> Option<String> {
    let mut s = Summed(File::open(p).ok()?, Sha256::new());
    std::io::copy(&mut s, &mut std::io::sink()).ok()?;
    Some(hex(&s.1.finalize()))
}

/// sd-write | sd-wifi | sd-clear <disk> <bytes> <notes file> [image]: the part Windows asks for. The notes file brings the
/// Wi-Fi (never in a command line) and takes its words back.
pub(crate) fn elevated(args: &[String]) -> i32 {
    let (Some([job, disk, bytes, notes]), image) = (args.first_chunk::<4>(), args.get(4)) else { return 2 };
    let wifi = std::fs::read_to_string(notes).unwrap_or_default();
    let Ok(mut out) = std::fs::OpenOptions::new().write(true).truncate(true).open(notes) else { return 2 };
    let r = (|| {
        let (sha, _, total) = sizes();
        // the notes file is named after the job that asked. Stopped, or the app closed by force: nobody waits for this
        // card any more, so writing stops too (owner, 12-23: it went on unseen for minutes)
        #[cfg(windows)]
        let gone = win::ended(Path::new(notes).file_stem().and_then(|n| n.to_str()?.rsplit('-').next()?.parse().ok()).unwrap_or(std::process::id()));
        #[cfg(not(windows))]
        let gone = || false;
        let stop_if_gone = || if gone() {
            let _ = std::fs::remove_file(notes);
            std::process::exit(3);
        };
        stop_if_gone();
        // looked at again here: the card may have been changed while Windows asked
        let card = if job == "sd-empty" { the_stick()? } else { the_card()? };
        if card.disk.to_string() != *disk || card.bytes.to_string() != *bytes {
            return Err("SD card: another card is in than before. Click again. Nothing was erased.".to_string());
        }
        let test = test_hook("NBT_TEST_SD_FILE").is_some();
        if job == "sd-write" {
            let _ = writeln!(out, "  card Writing 0%"); // from here on the card is no longer what it was (the Stop button's words)
        }
        #[cfg(windows)]
        let (mut f, held) = if test { (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]) } else { win::open(&card, job == "sd-write")? };
        #[cfg(not(windows))]
        let (mut f, held): (File, Vec<File>) = (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]);
        if job == "sd-empty" {
            drop((f, held));
            return if test { Ok(()) } else { clear(&card) };
        }
        if job == "sd-clear" {
            config_part(&mut f).map_err(|_| "USB stick: Windows shows no drive on it, and this app does not know what is on it. Nothing was erased. Use another stick.")?;
            drop((f, held));
            return if test { Ok(()) } else { clear(&card) };
        }
        let (name, pass) = wifi.trim_end_matches('\n').split_once('\n').unwrap_or((wifi.trim_end(), ""));
        crate::radxa_card::wifi_ok(name, pass)?;
        if job == "sd-write" {
            let image = image.ok_or("cannot read the Radxa system")?;
            let xz = File::open(image).map_err(|e| format!("cannot read {image}: {e}"))?;
            let mut packed = Summed(std::io::BufReader::with_capacity(1 << 20, xz), Sha256::new());
            let mut last = String::new();
            let say = |what: &str, done: u64| {
                stop_if_gone();
                let l = format!("  card {what} {}%", done * 100 / total);
                if l != last {
                    let _ = writeln!(out, "{l}");
                    last = l;
                }
            };
            write_card(&mut lzma_rust2::XzReader::new(&mut packed, false), &mut f, total, say)?;
            std::io::copy(&mut packed, &mut std::io::sink()).map_err(|e| format!("cannot read {image}: {e}"))?;
            if hex(&packed.1.finalize()) != sha {
                return Err("Payload damaged: the Radxa system changed while it was written".into());
            }
        }
        edit_config(&mut f, |t| crate::radxa_card::edit_before(t, name, pass))?;
        drop(held);
        #[cfg(windows)]
        if !test {
            win::seen_again(&f);
        }
        Ok(())
    })();
    match r {
        Ok(()) => 0,
        Err(e) => {
            let _ = std::fs::OpenOptions::new().append(true).open(notes).and_then(|mut f| writeln!(f, "FAILED {e}"));
            1
        }
    }
}

/// one empty FAT32 partition with a drive letter: Windows' own diskpart (FAT32 there ends at 32 GB)
fn clear(card: &Card) -> R<()> {
    let size = if card.bytes > 32_000_000_000 { " size=30000" } else { "" };
    let script = format!("select disk {}\nclean\nconvert mbr\ncreate partition primary{size}\nformat fs=fat32 quick label=USB\nassign\nexit\n", card.disk);
    let failed = |e: String| format!("USB stick: Windows could not make it empty ({e}). Take it out, put it in again, then click again.");
    let mut c = system_cmd(r"System32\diskpart.exe").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().map_err(|e| failed(e.to_string()))?;
    c.stdin.take().unwrap().write_all(script.as_bytes()).map_err(|e| failed(e.to_string()))?;
    let end = c.wait().map_err(|e| failed(e.to_string()))?;
    if end.success() { Ok(()) } else { Err(failed(end.to_string())) }
}

/// how a job and its administrator part talk: named after the job, so that part sees when the job is gone
pub(crate) fn notes_file(job: u32) -> PathBuf {
    std::env::temp_dir().join(format!("nbt-sd-{job}.txt"))
}

/// starts this app's own card part as administrator (Windows asks) and shows its words here
fn as_admin(job: &str, card: &Card, wifi: &str, image: Option<&Path>) -> R<()> {
    let notes = notes_file(std::process::id());
    std::fs::write(&notes, wifi).map_err(|e| format!("cannot write {}: {e}", notes.display()))?;
    let r = as_admin_with(job, card, &notes, image);
    let _ = std::fs::remove_file(&notes); // it held the Wi-Fi
    r
}

fn as_admin_with(job: &str, card: &Card, notes: &Path, image: Option<&Path>) -> R<()> {
    println!("Windows asks to let this app make changes: Yes.");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (disk, bytes) = (card.disk.to_string(), card.bytes.to_string());
    let mut c = if test_hook("NBT_TEST_SD_FILE").is_some() {
        let mut c = std::process::Command::new(&exe);
        c.args([job, &disk, &bytes]).arg(notes).args(image);
        c
    } else {
        // PowerShell takes the curly ones as quotes too; a Windows path has no double quote in it
        let q = |p: &Path| p.display().to_string().chars().flat_map(|c| std::iter::repeat_n(c, if "'\u{2018}\u{2019}\u{201a}\u{201b}".contains(c) { 2 } else { 1 })).collect::<String>();
        let image = image.map(|i| format!(" \"{}\"", q(i))).unwrap_or_default();
        let ps = format!("$p = Start-Process -FilePath '{}' -ArgumentList '{job} {disk} {bytes} \"{}\"{image}' -Verb RunAs -WindowStyle Hidden -PassThru -Wait -ErrorAction Stop; exit $p.ExitCode",
            q(&exe), q(notes));
        let mut c = system_cmd(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        c.args(["-NoProfile", "-Command", &ps]).stderr(std::process::Stdio::null());
        c
    };
    let mut child = c.stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("could not open the card writer: {e}"))?;
    let (mut shown, mut failed, mut started) = (0, None, false);
    let code = loop {
        let end = child.try_wait().ok().flatten();
        let text = std::fs::read_to_string(notes).unwrap_or_default();
        let whole = text.rfind('\n').map_or(0, |i| i + 1);
        // before the other side has emptied it, the file still holds the Wi-Fi: only its own lines are shown
        for l in text.get(shown..whole).unwrap_or("").lines() {
            match l.strip_prefix("FAILED ") {
                Some(e) => failed = Some(e.to_string()),
                None if l.starts_with("  card ") => println!("{l}"),
                None => continue,
            }
            started = true;
        }
        if started {
            shown = whole;
        }
        if let Some(s) = end {
            break s.code().unwrap_or(1);
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    if let Some(e) = failed {
        return Err(e);
    }
    if code != 0 {
        return Err(if started { "SD card: writing stopped before the end. Click again.".into() } else {
            "SD card: Windows asked to let the app make changes and got No. Click again and answer Yes. Nothing was erased.".to_string() });
    }
    Ok(())
}

/// Make it normal: any one stick or card becomes a normal, empty one, also when Windows cannot read or show it
pub(crate) fn normal(o: &Opts) -> R<()> {
    let card = the_stick()?;
    if !o.format {
        return Err(format!("USB stick: {} would be erased. Add --format to do it. Nothing was erased.", card.text()));
    }
    println!("USB stick: {}", card.text());
    as_admin("sd-empty", &card, "", None)?;
    for _ in 0..30 {
        // empty too: diskpart goes on after an error, and a stick that takes no writes still shows its old files
        if let Some((root, _)) = crate::sshopen::removable_drives().into_iter().find(|(root, fs)| fs == "FAT32" && crate::sshopen::stick_files(root).is_ok_and(|f| f.is_empty())) {
            println!("USB stick ready: {root} is a normal empty stick again (FAT32{}).", if card.bytes > 32_000_000_000 { ", 30 GB of it: Windows makes no bigger FAT32" } else { "" });
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("USB stick: it is not a normal empty stick yet. Take it out, look for a little lock switch on it (off), put it in again, then click again. The same again: it is worn out.".into())
}

/// Only add the Wi-Fi, on a card Windows shows no drive for
pub(crate) fn wifi(name: &str, pass: &str) -> R<()> {
    let card = the_card()?;
    println!("SD card: {}", card.text());
    as_admin("sd-wifi", &card, &format!("{name}\n{pass}\n"), None)
}

/// a stick Make SD card has written has no drive letter: made a normal empty stick again (the user clicked "erases").
/// false: no such stick is in.
pub(crate) fn free_stick() -> R<bool> {
    let all = cards(sizes().2);
    let [card] = all.as_slice() else { return Ok(false) };
    #[cfg(windows)]
    if test_hook("NBT_TEST_SD_FILE").is_none() && win::has_letter(card) {
        return Ok(false);
    }
    println!("{}: Windows shows no drive on it (the Radxa's system?). Making it a normal empty stick again.", card.text());
    as_admin("sd-clear", card, "", None).map(|_| true)
}

/// the image: one on this PC that is the release's, else downloaded (goes on where it stopped)
fn image(exe_dir: &Path) -> R<PathBuf> {
    let (sha, size, _) = sizes();
    let downloads = test_hook("NBT_DOWNLOADS").map(PathBuf::from).or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Downloads")));
    for d in [exe_dir.to_path_buf(), exe_dir.join("packages")].into_iter().chain(downloads) {
        let p = d.join(FILE);
        if p.metadata().is_ok_and(|m| m.len() == size) && file_sum(&p).as_deref() == Some(&sha) {
            println!("Radxa system: on this laptop already, checked.");
            return Ok(p);
        }
    }
    let (dest, part) = (exe_dir.join(FILE), exe_dir.join(format!("{FILE}.part")));
    println!("Downloading the Radxa system (1.4 GB) from Radxa's GitHub release. This is needed once.");
    let from = test_hook("NBT_SD_URL").unwrap_or_else(|| crate::radxa::IMAGE.into());
    let mut curl = system_cmd(r"System32\curl.exe").args(["-fsSL", "--retry", "5", "--connect-timeout", "20", "-C", "-", "-o"]).arg(&part).arg(&from)
        .stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("Payload missing: the Radxa system could not be downloaded ({e})"))?;
    let mut last = 101;
    let ok = loop {
        if let Ok(Some(s)) = curl.try_wait() {
            break s.success();
        }
        let now = part.metadata().map(|m| m.len()).unwrap_or(0) * 100 / size;
        if now != last {
            println!("  card Downloading {}%", now.min(100));
            last = now;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    // a whole file from an earlier try makes curl fail ("nothing left to get"): the sum decides
    if file_sum(&part).as_deref() != Some(&sha) {
        if ok || part.metadata().is_ok_and(|m| m.len() >= size) {
            let _ = std::fs::remove_file(&part);
            return Err("Payload damaged: the downloaded Radxa system is not the official release (sha256 differs). Nothing was erased.".into());
        }
        return Err("Payload missing: the Radxa system could not be downloaded (internet on? 1.4 GB free?). Click again: it goes on where it stopped. Nothing was erased.".into());
    }
    std::fs::rename(&part, &dest).map_err(|e| format!("cannot save {}: {e}", dest.display()))?;
    println!("Downloaded and checked: sha256 {sha}");
    Ok(dest)
}

/// the whole card, with the Wi-Fi on it
pub(crate) fn make(o: &Opts, name: &str, pass: &str) -> R<()> {
    let card = the_card()?;
    if !o.format {
        return Err(format!("SD card: {} would be erased. Add --format to do it. Nothing was erased.", card.text()));
    }
    println!("SD card: {}", card.text());
    let image = image(&o.exe_dir)?;
    if the_card()? != card {
        return Err("SD card: another card is in than before. Click again. Nothing was erased.".into());
    }
    println!("Writing it to the card.");
    as_admin("sd-write", &card, &format!("{name}\n{pass}\n"), Some(&image))?;
    println!("Written, and every byte read back: the same.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn only_a_removable_usb_or_sd_disk_is_a_card() {
        let gb = 1_000_000_000;
        assert!(is_card(true, 7, 32 * gb, false, BYTES) && is_card(true, 12, 16 * gb, false, BYTES) && is_card(true, 13, 16 * gb, false, BYTES));
        assert!(!is_card(false, 7, 32 * gb, false, BYTES)); // a USB hard disk
        assert!(!is_card(true, 11, 32 * gb, false, BYTES) && !is_card(true, 17, 32 * gb, false, BYTES)); // SATA, NVMe
        assert!(!is_card(true, 7, 32 * gb, true, BYTES)); // Windows or this app runs from it
        assert!(!is_card(true, 7, 4 * gb, false, BYTES) && !is_card(true, 7, 2000 * gb, false, BYTES)); // too small, a backup disk
    }
}
