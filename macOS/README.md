# BMW Headunit Studio

Apple silicon, macOS 15 or later. Open the Studio scheme in Xcode 26 with stable Rust and Cargo on PATH. XcodeGen regenerates the project from project.yml. The first build downloads the locked Rust dependencies.

## Device actions (unverified on hardware)

The Device tab can check, install, remove and restart CarPlay Advanced Settings on an NBT EVO over SSH, using the same unit-side code as the Windows installer. It asks for the unit's root password, the official release zip and (for install) a backup folder, and confirms before any change. These writes have not been run against a real head unit from the Mac yet.

The Radxa tab reads a Radxa bridge board's status over SSH, checks a mounted prepared card's first-boot file (it never shows the Wi-Fi password) and, after a tick, sets the board up ("started" is shown apart from "ready after restart"). The Disks tab restores a stick to FAT32 and writes the Radxa card, only to a whole external disk whose name you type to confirm. None of this has run against real hardware ([#47](https://github.com/Reedyuk/bmw-headunit-carplay/issues/47)). The app is sandboxed, so writing a raw disk is probably refused there; the same engine works from Terminal: `echo '{"disk":"disk4","confirm":"disk4","image":"/path/radxa.img.xz","ssid":"Home","password":"…"}' | sudo studio-check radxa-make`.

## Read-only diagnostics

- This Mac shows a snapshot from getifaddrs. Active IPv4 includes loopback. Use Check again after changing the cable or IP settings.
- Manual ENET shows wired interfaces and checks the ARP cache for the two documented defaults. Connect opens one TCP connection through the selected adapter. No application commands are sent. A connected socket cannot establish unit identity, software version or health.
- Open log accepts plain UTF-8 text or a Windows NBT log ZIP. Files are read locally with a 32 MiB input cap, 512 archive entries maximum and a 32 MiB cap on selected decompressed data. No files are extracted. The highest numbered capture and CarPlay logs are used. Findings describe historical evidence. The unit classifier uses Windows log phrases. A QNX overview alone cannot identify a model. Root space requires df output in 1 KiB blocks.
- The two report previews separate local connection status from imported evidence. Reports contain fixed descriptions and counts. The source file stays on the Mac.

The app can run the unit operations, set up a Radxa board and write disks, all verified only against scripted units and fixtures; real hardware is tracked in #45–#47. Branch-review.md and Windows-parity.md describe the earlier prototype.

## Units and About

The Units tab lists the Windows catalog families and tools. Each entry states that it is not available on the Mac. About shows the Mac version, the Windows release the catalog tracks, credits and licences. Run `sh Checks/catalog.sh` from macOS to compare the catalog with `src/gui.rs` and `Cargo.toml`. Pass a built app path as an argument to check the packaged version. Update status is not implemented (#17).

## Scope decisions

[Scope.md](Scope.md) records per follow-up what is implemented, what is out of scope and what evidence is missing. The Packages tab checks a folder of cached packages. Recent checks keep a private local history. Run `sh Checks/outcomes.sh` for the fixture checks.

## Demo data

[Demo/README.md](Demo/README.md) explains how to run the app with a synthetic log using `sh Demo/run.sh`. `sh Demo/run.sh` launches with `--scripted-unit`, which swaps only the network transport for a scripted unit, so the app behaves as with real hardware (connect on Diagnostics, then use the Device tab). Without the flag the Device tab lists the unit actions disabled. Run `sh Checks/demo.sh` for the state-machine check.

## Verification

Run from this directory on an unlocked Mac.

```sh
cargo test --locked --manifest-path engine/Cargo.toml
xcodebuild -scheme Studio -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- test
```

All twelve UI tests pass on the development Mac, including the real open and save panels with a cancelled save, the demo log in dark appearance and the scripted-unit walkthrough through the normal Diagnostics and Device tabs the Device tab with its actions disabled, Radxa setup and the typed disk confirmation. The dark-appearance log test is occasionally flaky in its file panel typing and passes on rerun. Command-1 to 7 switch tabs (tested); Control-Tab is wired but not verified by automation. An automated accessibility audit of every tab passes for the app's own controls, but a real VoiceOver session has not been run.

## Report verification for #22

Run `sh Checks/reports.sh` from macOS. The check compares both saved reports with exact expected text. It checks a disconnected snapshot with zero adapters, absent findings, a private marker and address submitted to the Rust importer, and a write to an invalid destination.

On the Apple silicon development Mac the report check passed, all 54 engine and 7 live Rust tests passed, and Release and build-for-testing succeeded. No live head-unit or Windows binary tests were performed.
