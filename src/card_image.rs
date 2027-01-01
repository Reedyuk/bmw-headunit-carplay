// Writing and editing a Radxa card image through anything that reads, writes and seeks: a Windows physical drive or a Mac
// raw disk. Shared by the Windows tool and the Mac engine; the callers pick and check the disk.
use crate::R;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};

pub(crate) const CHUNK: usize = 4 << 20;
pub(crate) const FILE: &str = "radxa-zero3_bookworm_kde_b1.output_512.img.xz";
pub(crate) const IMAGE_SHA256: &str = "47b70ec81377f618505951fc9b4c40784e983c7fdff9706fdf79c13b6cd20730"; // as GitHub lists it for the release
pub(crate) const IMAGE_XZ_BYTES: u64 = 1_454_086_428;
pub(crate) const IMAGE_BYTES: u64 = 8_074_665_984; // unpacked, in whole 4096-byte blocks

/// a buffer at an address the card can take directly (whole 4096-byte blocks)
pub(crate) struct Block(Vec<u8>, usize);
impl Block {
    fn new() -> Self {
        let v = vec![0u8; CHUNK + 4096];
        let at = v.as_ptr().align_offset(4096);
        Block(v, at)
    }
    fn all(&mut self) -> &mut [u8] {
        &mut self.0[self.1..self.1 + CHUNK]
    }
}

/// fill the buffer as far as there is something; what is left of the last 4096-byte block becomes zeros
pub(crate) fn fill(from: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match from.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    let whole = n.next_multiple_of(4096).min(buf.len());
    buf[n..whole].fill(0);
    Ok(whole)
}

/// The unpacked image onto the card, then every byte read back. The first piece (the partition table) goes last: a card
/// pulled out half way is an empty card, not one that looks finished.
pub(crate) fn write_card<C: Read + Write + Seek>(image: &mut impl Read, card: &mut C, total: u64, mut say: impl FnMut(&str, u64)) -> R<()> {
    let bad = |e: std::io::Error| format!("SD card: writing stopped ({e}). Card out and in again and click again; the same again: use another card.");
    let (mut buf, mut first) = (Block::new(), Block::new());
    let n0 = fill(image, first.all()).map_err(|e| format!("Payload damaged: the Radxa system does not unpack ({e})"))?;
    let mut sum = Sha256::new();
    sum.update(&first.all()[..n0]);
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.write_all(&buf.all()[..n0]).map_err(bad)?; // zeros
    let mut done = n0 as u64;
    loop {
        let n = fill(image, buf.all()).map_err(|e| format!("Payload damaged: the Radxa system does not unpack ({e})"))?;
        if n == 0 {
            break;
        }
        if done + n as u64 > total {
            return Err("Payload damaged: the Radxa system is bigger than it should be".into());
        }
        sum.update(&buf.all()[..n]);
        card.write_all(&buf.all()[..n]).map_err(bad)?;
        done += n as u64;
        say("Writing", done);
    }
    if done != total {
        return Err("Payload damaged: the Radxa system is shorter than it should be".into());
    }
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.write_all(&first.all()[..n0]).map_err(bad)?;
    card.flush().map_err(bad)?;
    let want = sum.finalize();
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    let (mut back, mut left) = (Sha256::new(), total);
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        card.read_exact(&mut buf.all()[..n]).map_err(bad)?;
        back.update(&buf.all()[..n]);
        left -= n as u64;
        say("Checking", total - left);
    }
    if back.finalize() != want {
        return Err("SD card: it does not hold what was written to it (worn out or fake). Use another card.".into());
    }
    Ok(())
}

pub(crate) const NOT_RADXA: &str = "SD card: this is not a card with the Radxa's system. Click Make SD card first. Nothing was changed.";

/// the Radxa's settings partition ("config", FAT16, partition 1 of the image): where it starts and how long it is
pub(crate) fn config_part<C: Read + Seek>(card: &mut C) -> R<(u64, usize)> {
    let bad = |e: std::io::Error| format!("SD card: cannot read it ({e}). Take it out, put it in again, then click again.");
    let mut b = Block::new();
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.read_exact(&mut b.all()[..4096]).map_err(bad)?;
    let n = |at: usize| u64::from_le_bytes(b.0[b.1 + at..b.1 + at + 8].try_into().unwrap());
    let (gpt, first, last) = (b.0[b.1 + 512..].starts_with(b"EFI PART"), n(1024 + 32), n(1024 + 40));
    let len = last.saturating_sub(first).saturating_add(1).saturating_mul(512);
    if !gpt || first == 0 || first % 8 != 0 || first > 1 << 21 || len % 4096 != 0 || len > 64 << 20 {
        return Err(NOT_RADXA.into());
    }
    card.seek(SeekFrom::Start(first * 512)).map_err(bad)?;
    card.read_exact(&mut b.all()[..4096]).map_err(bad)?;
    let boot = &b.0[b.1..b.1 + 512];
    if &boot[43..54] != b"config     " || &boot[54..59] != b"FAT16" {
        return Err(NOT_RADXA.into());
    }
    Ok((first * 512, len as usize))
}

/// changes before.txt (the Radxa's first-boot file) in place. The file keeps its own blocks: the Wi-Fi lines fit.
pub(crate) fn edit_config<C: Read + Write + Seek>(card: &mut C, edit: impl Fn(&str) -> String) -> R<()> {
    let bad = |e: std::io::Error| format!("SD card: writing the Wi-Fi stopped ({e}). Take it out, put it in again, then click Only add the Wi-Fi.");
    let (at, len) = config_part(card)?;
    let (mut b, mut p) = (Block::new(), Vec::with_capacity(len));
    card.seek(SeekFrom::Start(at)).map_err(bad)?;
    while p.len() < len {
        let n = (len - p.len()).min(CHUNK);
        card.read_exact(&mut b.all()[..n]).map_err(bad)?;
        p.extend_from_slice(&b.all()[..n]);
    }
    let u16_at = |p: &[u8], i: usize| p.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let (sector, cluster, fat) = (u16_at(&p, 11), p[13] as usize * 512, u16_at(&p, 14) * 512);
    let root = fat + p[16] as usize * u16_at(&p, 22) * 512;
    let data = root + u16_at(&p, 17) * 32;
    if sector != 512 || cluster == 0 || data >= len {
        return Err(NOT_RADXA.into());
    }
    let entry = (root..data).step_by(32).take_while(|&e| p[e] != 0).find(|&e| &p[e..e + 11] == b"BEFORE  TXT")
        .ok_or("SD card: it has no before.txt: this card already started once. Click Make SD card.")?;
    let size = u32::from_le_bytes(p[entry + 28..entry + 32].try_into().unwrap()) as usize;
    let (mut c, mut places) = (u16_at(&p, entry + 26), Vec::new());
    while (2..0xFFF8).contains(&c) && data + (c - 1) * cluster <= len && places.len() < 64 {
        places.push(data + (c - 2) * cluster);
        c = u16_at(&p, fat + c * 2);
    }
    let old: Vec<u8> = places.iter().flat_map(|&o| p[o..o + cluster].to_vec()).take(size).collect();
    let mut new = edit(std::str::from_utf8(&old).map_err(|_| NOT_RADXA)?).into_bytes();
    if old.len() != size || new.len() > places.len() * cluster {
        return Err("SD card: its first-boot file is not the Radxa's own. Click Make SD card.".into());
    }
    p[entry + 28..entry + 32].copy_from_slice(&(new.len() as u32).to_le_bytes());
    new.resize(places.len() * cluster, 0);
    for (o, part) in places.iter().zip(new.chunks(cluster)) {
        p[*o..o + cluster].copy_from_slice(part);
    }
    for back in [false, true] {
        card.seek(SeekFrom::Start(at)).map_err(bad)?;
        for part in p.chunks(CHUNK) {
            let to = &mut b.all()[..part.len()];
            if back {
                card.read_exact(to).map_err(bad)?;
                if to != part {
                    return Err("SD card: it does not hold what was written to it (worn out or fake). Use another card.".into());
                }
            } else {
                to.copy_from_slice(part);
                card.write_all(to).map_err(bad)?;
            }
        }
        card.flush().map_err(bad)?;
    }
    Ok(())
}

/// passes bytes on and adds them up
pub(crate) struct Summed<R>(pub(crate) R, pub(crate) Sha256);
impl<R: Read> Read for Summed<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// a small card like the Radxa's: GPT, "config" at 32 KB, 4 sectors a block, before.txt in blocks 3 and 4
    fn little_card(text: &str) -> Vec<u8> {
        let (mut c, at) = (vec![0u8; 512 << 10], 32 << 10);
        c[512..520].copy_from_slice(b"EFI PART");
        c[1056..1064].copy_from_slice(&64u64.to_le_bytes());
        c[1064..1072].copy_from_slice(&(64u64 + 511).to_le_bytes());
        let p = &mut c[at..at + (256 << 10)];
        p[11..24].copy_from_slice(&[0, 2, 4, 4, 0, 2, 0, 2, 0, 2, 248, 32, 0]);
        p[43..62].copy_from_slice(b"config     FAT16   ");
        p[2048 + 6..2048 + 10].copy_from_slice(&[4, 0, 0xFF, 0xFF]);
        let root = (4 + 64) * 512;
        p[root..root + 11].copy_from_slice(b"BEFORE  TXT");
        p[root + 26] = 3;
        p[root + 28..root + 32].copy_from_slice(&(text.len() as u32).to_le_bytes());
        let data = root + 512 * 32 + 2048;
        p[data..data + text.len()].copy_from_slice(text.as_bytes());
        c
    }

    #[test]
    fn the_wifi_goes_into_the_first_boot_file_without_a_drive_letter() {
        let text = "# x\n".repeat(500) + "remove_packages rsetup-config-first-boot\n"; // near the end of its first block, like the real one
        let mut card = Cursor::new(little_card(&text));
        edit_config(&mut card, |t| { assert_eq!(t, text); crate::radxa_card::edit_before(t, "Home", "secret123") }).unwrap();
        edit_config(&mut card, |t| {
            assert_eq!(t, crate::radxa_card::edit_before(&text, "Home", "secret123"));
            crate::radxa_card::edit_before(t, "Other", "")
        }).unwrap();
        edit_config(&mut card, |t| { assert_eq!(t, crate::radxa_card::edit_before(&text, "Other", "")); t.into() }).unwrap();
        // only the file and its size changed
        let (new, old) = (card.into_inner(), little_card(&text));
        let file = (32 << 10) + (4 + 64) * 512 + 512 * 32 + 2048;
        assert!(new.iter().zip(&old).enumerate().all(|(i, (a, b))| a == b || (file..file + 4096).contains(&i) || i / 32 == (file - 512 * 32 - 2048) / 32));
        // not a Radxa card, and one that has started: nothing changes
        assert!(edit_config(&mut Cursor::new(vec![0u8; 512 << 10]), |t| t.into()).unwrap_err().contains("not a card with"));
        let mut c = little_card(&text);
        c[(32 << 10) + (4 + 64) * 512] = 0xE5;
        assert!(edit_config(&mut Cursor::new(c), |t| t.into()).unwrap_err().contains("already started once"));
        assert!(edit_config(&mut Cursor::new(little_card(&text)), |_| "x".repeat(5000)).unwrap_err().contains("not the Radxa's own"));
    }

    #[test]
    fn writes_whole_blocks_and_checks_them() {
        let data: Vec<u8> = (0..CHUNK * 2 + 4096 * 3 + 512).map(|i| (i % 251) as u8).collect();
        let total = data.len().next_multiple_of(4096) as u64;
        let mut card = Cursor::new(vec![0xAA; total as usize + 4096]);
        write_card(&mut &data[..], &mut card, total, |_, _| {}).unwrap();
        let c = card.into_inner();
        assert!(c[..data.len()] == data[..] && c[data.len()..total as usize].iter().all(|b| *b == 0) && c[total as usize..].iter().all(|b| *b == 0xAA));
        // a short image leaves no partition table: the card does not look finished
        let mut card = Cursor::new(vec![0xAA; total as usize]);
        assert!(write_card(&mut &data[..CHUNK + 4096], &mut card, total, |_, _| {}).unwrap_err().contains("shorter"));
        assert!(card.into_inner()[..CHUNK].iter().all(|b| *b == 0));
        // a card that forgets what it was given
        struct Bad(Cursor<Vec<u8>>);
        impl Read for Bad { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.0.read(b)?; if n > 0 { b[0] ^= 1 } Ok(n) } }
        impl Write for Bad { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
        impl Seek for Bad { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { self.0.seek(p) } }
        assert!(write_card(&mut &data[..], &mut Bad(Cursor::new(vec![0; total as usize])), total, |_, _| {}).unwrap_err().contains("another card"));
    }
}
