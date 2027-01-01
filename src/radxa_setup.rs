// Setting up a Radxa bridge board over SSH: the steps of radxa-setup, shared by the Windows tool and the Mac engine.
// The last step starts the board's own finish job; the board then drops this connection and restarts as the car Wi-Fi,
// so "setup started" is all this can report. Whether it completed is read afterwards (radxa_diag::setup_state).
use crate::radxa_diag::{shq, sudo, NAME};
use crate::{Nbt, R};

pub const DIR: &str = "/home/rock/nbt";
/// the one image the bridge was tried with; Radxa's older ones (kernel 5.10) cannot be a USB network card for the NBT
pub const IMAGE: &str = "https://github.com/radxa-build/radxa-zero3/releases/download/rsdk-b1/radxa-zero3_bookworm_kde_b1.output_512.img.xz";
const FILES: [(&str, &[u8]); 8] = [
    ("nbt-setup.sh", include_bytes!("../radxa/nbt-setup.sh")),
    ("nbt-net.sh", include_bytes!("../radxa/nbt-net.sh")),
    ("nbt-gadget.sh", include_bytes!("../radxa/nbt-gadget.sh")),
    ("nbt-bt-up.sh", include_bytes!("../radxa/nbt-bt-up.sh")),
    ("nbt-bridge.py", include_bytes!("../radxa/nbt-bridge.py")),
    ("nbt-gadget.service", include_bytes!("../radxa/nbt-gadget.service")),
    ("nbt-bridge.service", include_bytes!("../radxa/nbt-bridge.service")),
    ("nbt-light.sh", include_bytes!("../radxa/nbt-light.sh")),
];

/// Whether the board said it began finishing. Either way that is not finished: read that with `radxa_diag::setup_state`.
#[derive(Debug, PartialEq)]
pub enum Started {
    Confirmed,
    Unconfirmed,
}

/// `host_given`: the user named this board; otherwise it came from a network search and anything but a ZERO 3W is refused
pub fn run(r: &Nbt, pw: &str, host: &str, host_given: bool, say: &mut dyn FnMut(&str)) -> R<Started> {
    let info = r.read("uname -sm; tr -d '\\000' < /proc/device-tree/model 2>/dev/null; echo; . /etc/os-release 2>/dev/null; echo \"$PRETTY_NAME\"; zcat /proc/config.gz 2>/dev/null | grep -q '^# CONFIG_USB_CONFIGFS_NCM is not set' && echo NO-NCM; true")?;
    say(&format!("Board: {}", info.replace("NO-NCM", "").split_whitespace().collect::<Vec<_>>().join(" ")));
    if !info.starts_with("Linux aarch64") {
        return Err("This is not a Radxa (64-bit ARM Linux): nothing changed.".into());
    }
    if !info.contains("ZERO 3") {
        // found by the network search: could be another board at home with the same default login - never touch it
        if !host_given {
            return Err(format!("{host} is not a Radxa ZERO 3W: nothing changed. (Sure it is the right board? Give its address with --host.)"));
        }
        say("  note: not a ZERO 3W - tested setup is the Radxa ZERO 3W with Radxa OS bookworm");
    }
    if info.contains("NO-NCM") {
        return Err(format!("Wrong Radxa OS image on the SD card: this older one cannot work as the bridge. Flash this one: {IMAGE} Nothing changed."));
    }
    r.run(&sudo(pw, "true"), b"", true).map_err(|_| "rock cannot use sudo with this password: nothing changed.".to_string())?;

    if !r.read("command -v avahi-browse >/dev/null && echo HAVE")?.contains("HAVE") {
        say("Installing avahi-utils (needs the board's internet, 1-3 min) ...");
        r.run_t(&sudo(pw, "apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq avahi-utils"), b"", true, 900)
            .map_err(|e| format!("Could not install avahi-utils: the Radxa needs internet for this one step (home Wi-Fi). {}", e.lines().last().unwrap_or("")))?;
    }

    r.run(&format!("mkdir -p {DIR}"), b"", true)?;
    for (name, data) in FILES {
        let text = String::from_utf8_lossy(data).replace("\r\n", "\n"); // Windows checkouts add CR; sh would choke
        say(&format!("  copy {name}"));
        r.run(&format!("cat > {DIR}/{name} && chmod 755 {DIR}/{name}"), text.as_bytes(), true)?;
    }
    let missing = r.read(
        "for t in python3 bluetoothctl sdptool avahi-publish avahi-browse avahi-daemon nmcli dnsmasq systemd-run; do \
         command -v $t >/dev/null 2>&1 || echo \"MISSING $t\"; done; \
         python3 -c 'import socket; socket.AF_BLUETOOTH' 2>/dev/null || echo 'MISSING python3 Bluetooth sockets'",
    )?;
    let missing: Vec<&str> = missing.lines().filter_map(|l| l.strip_prefix("MISSING ")).collect();
    if !missing.is_empty() {
        return Err(format!("The board's system lacks: {} (flash the Radxa OS image linked in step 1). Nothing set up yet.", missing.join(", ")));
    }

    say("Making it light (no desktop, logs in RAM, fast boot) ...");
    let (_, out) = r.run_t(&sudo(pw, &format!("sh {DIR}/nbt-light.sh")), b"", true, 300)?;
    say(&String::from_utf8_lossy(&out));

    // the access point takes the Wi-Fi away from this SSH session: the board finishes on its own, then restarts
    let finish = format!("sh {DIR}/nbt-setup.sh > {DIR}/setup.log 2>&1; echo \"EXIT $?\" >> {DIR}/setup.log; sync; sleep 3; reboot");
    let start = r.run(&sudo(pw, &format!("systemctl reset-failed nbt-finish >/dev/null 2>&1; systemd-run --unit=nbt-finish --collect sh -c {}", shq(&finish))), b"", true);
    let started = match start {
        Ok(_) => Started::Confirmed,
        // the board cut the link as it took over the Wi-Fi: the job may well be running; the board's setup log says
        Err(e) if !e.starts_with("Command failed") => {
            say("The connection ended while the board was finishing. Check the Radxa again in a minute to see whether it did.");
            Started::Unconfirmed
        }
        Err(e) => return Err(e),
    };
    say(&format!("\nThe Radxa ({host}) is finishing by itself and restarts in about 1 minute as the car Wi-Fi \"NBT-CarPlay\"."));
    say("Then: unplug it, plug it into the NBT USB port (cable into the Radxa's OTG port), ignition on. Tick it once on the car's screen: hold BACK, press OPTION, Settings > Connections > Wired.");
    say(&format!("iPhone: Settings > Bluetooth > {NAME} (or \"BMW NBT\"; Check Radxa shows its exact name) > Pair (once). After that CarPlay starts by itself."));
    Ok(started)
}
