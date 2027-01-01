# Run the Mac app with demo data

The Mac app is read-only and collects nothing from a head unit, so the demo data is a small synthetic Windows-style NBT log in `nbt-log/`. It contains no real vehicle data.

## Quick start

From the `macOS` directory on an Apple silicon Mac with Xcode and Rust installed:

```sh
sh Demo/run.sh
```

The script zips `nbt-log/` to `/tmp/bmw-studio-demo/demo-nbt-log.zip`, builds the app and launches it. Use `--no-launch` to build only.

## Try it

1. Diagnostics tab: **Open log…**, press Cmd-Shift-G, paste the zip path the script printed, then press Return twice.
2. Expect these findings: `QNX system information present`, `Root volume • 524288 KiB available`, `USB control transfer errors • 3` and `iDrive • Controller link reported up`.
3. **Preview imported report** shows the redacted report. **Export report…** saves `Imported Log Report.txt` (Esc cancels the save).
4. **Preview Mac report** shows this Mac's own ENET snapshot, which needs no device.
5. The Units, Packages and About tabs work without any data. Packages checks a folder of cached Windows packages.

## Automated check

`xcodebuild -scheme Studio -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- test` runs the UI tests, including `testDemoLogInDarkAppearance`, which loads this demo log in dark mode. The first run may ask macOS to allow UI automation.
