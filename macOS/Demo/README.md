# Run the Mac app with demo data

The Mac app collects nothing from a head unit, so the demo data is a small synthetic Windows-style NBT log in `nbt-log/`. It contains no real vehicle data.

## Quick start

From the `macOS` directory on an Apple silicon Mac with Xcode and Rust installed:

```sh
sh Demo/run.sh
```

The script zips `nbt-log/` to `/tmp/bmw-studio-demo/demo-nbt-log.zip`, builds the app and launches it. Use `--no-launch` to build only.

## Scripted unit walkthrough

`run.sh` launches the app with `--scripted-unit`. The app itself does not change: there is no Demo tab and no banner. Only the network layer is swapped at start-up (`Studio/Transport.swift`), so the Diagnostics and Device tabs run their normal code.

1. Diagnostics tab: the adapter list shows `en-sim`. Choose it, pick the suggested `169.254.199.99` (or type it), press **Connect**.
2. Device tab: the unit reads "Simulated NBT EVO ID5 · Connected". Press **Check readiness**, then **Install or update apps** (five timed steps).
3. To interrupt an install, press **Disconnect** on Diagnostics mid-install. The Device tab shows "Interrupted" and Remove stays disabled. Connect again and the unit returns to "Ready"; an interrupted install is never treated as success.
4. After a full install, **Remove apps** returns the unit to "Removed".

Any other address fails to connect, as with no unit attached. Nothing touches the network or files. `Studio/Demo.swift` holds the in-memory state.

## With a real unit

Without the flag the app uses the real network (`NWPathMonitor`, ARP suggestions, a TCP connection). The Device tab lists the actions and enables them only for a connected unit with a root password entered; the scripted demo unit answers them itself.

## Try it with a log

1. Diagnostics tab: **Open log…**, press Cmd-Shift-G, paste the zip path the script printed, then press Return twice.
2. Expect these findings: `QNX system information present`, `Root volume • 524288 KiB available`, `USB control transfer errors • 3` and `iDrive • Controller link reported up`.
3. **Preview imported report** shows the redacted report. **Export report…** saves `Imported Log Report.txt` (Esc cancels the save).
4. **Preview Mac report** shows this Mac's own ENET snapshot, which needs no device.
5. The Units, Packages and About tabs work without any data. Packages checks a folder of cached Windows packages.

## Automated check

`xcodebuild -scheme Studio -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- test` runs the UI tests, including `testDemoLogInDarkAppearance`, which loads this demo log in dark mode. The first run may ask macOS to allow UI automation.
