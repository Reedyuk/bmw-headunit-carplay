# BMW Headunit Studio

See the [Windows workflow inventory](Windows-parity.md) for supported Mac behaviors, demo coverage and remaining hardware validation.

The offline demo requires an Apple silicon Mac running macOS 15 or later. To build it, install Xcode 26 and Rust stable. Open the checked-in Xcode project and select the Studio scheme. The build uses rustc from Homebrew, rustup or PATH. XcodeGen is only needed to regenerate the project after changing project.yml.

Run the UI tests from this directory on an unlocked Mac.

```sh
xcodebuild -scheme Studio -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- test
```

Run the shared Windows and macOS identification regression cases independently.

```sh
rustc --edition=2021 --test ../src/unit_kind.rs -o /tmp/studio-unit-tests
/tmp/studio-unit-tests
```

Run check launches the bundled studio-check helper with a fixed simulation fixture. It identifies the unit using the same log classifier as the Windows GUI. The helper sends progress:identify followed by a typed result for the selected fixture on separate lines. Only a successful exit with both events in order unlocks the simulated actions. Installed state lives in the current demo window. Demo mode never attempts a vehicle connection.

Use the launch argument --fail-first-check to simulate an unknown unit. Verify that the first check fails and a retry restores access to Applications.

## Manual ENET

From Overview, choose Manual ENET to leave the simulated session. Select a wired interface and enter the private or link-local IPv4 address and TCP port for your equipment. The editable port starts at 6801. Only Connect attempts a connection. The check uses the selected interface and sends no application payload. TCP reachability does not establish head-unit identity or authorize changes.

The probe ends on disconnect, peer closure or network failure. Incoming bytes are discarded. Return to demo starts a new session. The debug-only --simulate-enet fixture exercises missing adapter, denial, retry and disconnect without using hardware.

### Automatic suggestions

Opening Manual ENET checks the Mac's existing Ethernet address cache for the fork's two default addresses (169.254.199.99 and 169.254.1.0). The app checks the selected wired interface every 15 seconds while idle and when you click Refresh. No network requests are sent by this lookup. Select an address or type one manually, then click Connect.

A cached address can be stale or belong to a different device. The app cannot identify a model from the cache. New units with no cache entry and units at other addresses require manual entry. Changing interfaces clears the target. Refresh removes a vanished suggestion but keeps manual input.

### Private diagnostic reports

Choose Preview report in Demo mode under Diagnostics or in Manual ENET. Review the snapshot, then choose Export report… to save a UTF-8 text file. Cancel returns to the same preview. Close and reopen it to capture a newer state.

Reports contain fixed connection and check states, the mode, and either the wired adapter count or simulated application status. They exclude addresses, adapter names, credentials, identifiers, raw logs and typed input. No upload or internet access is required. Choose a local folder for an offline copy.

The Studio UI test testReport enters a fake secret, checks the preview, cancels a save in an empty temporary folder, then compares the exported file with the preview.

### NBT readiness

In Overview, run a check on NBT A to see CarPlay + Android Auto available, or NBT B to see the bundle installed. Simulated changes stay with the selected unit until the demo resets. Wireless support is bundled. The NBT EVO fixture without an iDrive version demonstrates an unsupported result.

Each switch, disconnect or return from Manual ENET requires a fresh check. A TCP connection alone never enables application changes. The Studio UI test testReadiness covers both package states, switching back to a previously checked unit, and unsupported-unit gating. No physical vehicle compatibility is implied.

### Simulated installation

On NBT A, choose Install… and review the package and target. Cancel leaves the demo unchanged. Confirm starts a simulated change followed by verification. While either phase runs, switching units, resetting, disconnecting and starting another change are disabled.

The demo rechecks the simulated unit type through Rust and compares its in-memory package inventory with the expected state. No vehicle is queried or modified. The progress indicator represents phases rather than measured transfer progress.

- In Tools, enable interruption before confirming to test losing the connection before the package changes. Reconnect and check again.
- Launch a Debug build with --fail-verification to simulate a failed identification after the package changes. Run a fresh check to recover the installed state.

Studio UI tests testInstallation and testUnverifiedInstallation cover these paths. Physical installation and bench validation remain outstanding.

### Simulated removal

Select NBT B in Overview, run a check and open Applications. Choose Remove… to review the target and package. Cancel preserves the installed bundle. Remove package affects the selected demo unit only. After verification the package becomes available again. A new check reads the current session inventory.

- Enable interruption in Tools before confirming to simulate losing the connection. Reconnect and check before trying another change.
- In a Debug build, --simulate-retained-package leaves the bundle installed. The app reports a failed removal and requires a new check. An identification failure instead leaves the outcome unknown.

The Studio UI tests testRemoval, testRecovery and testRemovalStillInstalled exercise these cases. They use in-memory fixtures. Physical removal and bench validation remain outstanding.

### NBT EVO demo

Choose the generation in Overview, run a check, then open Applications. The fixture supplies the generation. Rust checks the EVO family and returns the simulated version. No physical software version is read.

| Target | Initial setup | Expected behavior |
|---|---|---|
| EVO ID4 | Empty | Only the ID4 CarPlay and Android Auto bundle is available. |
| EVO ID5 | No working CarPlay or factory HUD | Advanced Settings and Android Auto require the CarPlay toggle and a new check. HUD Plus remains blocked. |
| EVO ID6 | Working CarPlay, factory HUD, Advanced Settings installed | Remove Advanced Settings before selecting Android Auto, or vice versa. HUD Plus has a separate inventory entry. ID6 Apps is an external Windows handoff. |
| NBT EVO | Unknown generation | No application actions. |

These are example equipment configurations. The presence of a factory HUD is not implied by an iDrive version. The local inventory tracks package presence only. HUD preferences, external installers and physical installation are outside this demo. The UI tests testEvoVariants and testReadiness cover generation checks, incompatible packages, unknown versions and target changes.

### EntryNav2 demo

In Overview, select EntryNav2, run a check and open Applications. The simulated unit starts empty. Apple CarPlay and Android Auto are independent packages and can coexist. The other rows are BoostDeck, ShiftDeck and Engine Fault Codes. The demo manages package presence only. It does not read engine data, clear codes or change a vehicle.

Choose an app under Simulate failed check in Overview and run the check again. That app cannot be installed while the other packages remain available. Existing installations can still be removed. Choose None and recheck to clear the simulated restriction.

- testEntryNav2 installs all five packages, verifies their simultaneous presence in the private report and removes each separately.
- testEntryCompatibility checks a failed BoostDeck prerequisite, stale readiness, unaffected packages and generation filtering.

Physical compatibility, updates, settings retention and operation after a restart require separate bench evidence.

### CIC media demo

Open Tools → CIC media demo. Select a CarPlay operation or Android Auto release, prepare simulated media, then select a report scenario and read its outcome. Switching workflows clears the previous preparation and result. Changing the report clears only the displayed outcome.

Each example starts independently. Preparation alone never establishes success. Missing and incomplete reports leave the outcome unknown. Android Auto rollback remains external. No USB devices, vehicle files or credentials are used.

The Studio UI test testCIC covers CarPlay first install, update and removal, Android Auto 1.1.2 and 1.1.3, and result handling. The choices follow the Windows CIC page and the examples in the Windows verdict tests. This simulation does not parse physical reports or validate media on hardware.
