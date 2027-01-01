# Windows workflow inventory and macOS parity

[Specification #1](https://github.com/Reedyuk/bmw-headunit-carplay/issues/1) · [Inventory #11](https://github.com/Reedyuk/bmw-headunit-carplay/issues/11) · Reviewed at `d7820f3` on `feature/macos`

**The Mac client can check a wired TCP connection and export a local status report. Installation and removal are simulated.** No row establishes compatibility with a physical BMW. A cached address, a successful connection and a verified package inventory are three different results.

Each row links to its tracking issue. See the [pushed branch review](Branch-review.md) for the assessment at `0e4fe5b` and the follow-ups under #15.

## How to read the evidence

- **Partial** means the Mac implements only the behavior stated. **Demo** uses in-memory state and fixed inputs. **Gap** means no equivalent Mac workflow was found. **External** describes a Windows handoff or a feature managed on the car. It does not imply Mac availability.
- **G**, **C** and **R** point to line numbers at the reviewed revision in [Windows GUI](../src/gui.rs), [CLI](../src/main.rs) and the [project README](../README.md). Each catalog entry also carries its stable GUI ID. The Windows outcome column describes source behavior, not a test result.
- Mac evidence comes from [UI tests](UITests/Flow.swift), [demo state](Studio/Studio.swift), [wired connection](Studio/Manual.swift), [address suggestions](Studio/Suggestions.swift), [report fields](Studio/Report.swift) and the [Rust helper](check.rs). See [test commands](README.md). A dash in the CLI column means no distinct public verb was found.
- For hardware sign-off, record the unit family, software version, adapter, expected and observed result, build revision and a redacted evidence link. Track install, update and removal separately. Leave unsupported or untested combinations open.

## Connection, diagnostics and desktop behavior

| Hardware or scope | Windows workflow | CLI | Expected Windows result | Mac status and evidence | Source |
|---|---|---|---|---|---|
| Desktop | Open client and browse by unit | — | Unit pages, tools, About and update status are visible | Partial · [Units and About tabs](Studio/CatalogView.swift) list all 27 Windows catalog entries plus two CIC plugins with credits, licences and version. Every action is marked unavailable on Mac. Run [sh Checks/catalog.sh](Checks/catalog.sh) to compare ids, families, names, credits, notices and version with the Windows source. Windows-only pages (Radxa wireless, Open SSH, Install for someone) and per-package licence text are summarized, not reproduced. testUnitsAndAbout passes. No update status | G1061, R304 · [#19](https://github.com/Reedyuk/bmw-headunit-carplay/issues/19) |
| Desktop | Check for a newer release | — | Report current, newer or unavailable release | Gap · Settings shows updates unavailable | G111, G2260 · [#17](https://github.com/Reedyuk/bmw-headunit-carplay/issues/17) |
| Desktop | Prepare offline packages | `prefetch` | Check cached packages and report missing downloads | Gap · offline demo contains no production packages · [Scope and checks](Scope.md) | G358, C1985, R274 · [#20](https://github.com/Reedyuk/bmw-headunit-carplay/issues/20) |
| ENET | Find car and choose family | — | Distinguish adapter, gateway and supported unit | Partial · [Suggestions.swift](Studio/Suggestions.swift) keeps cached suggestions and ambiguity handling. Not exercised by a UI test | C1606, C1843, G1111, R314 · [#6](https://github.com/Reedyuk/bmw-headunit-carplay/issues/6) |
| ENET | Choose explicit endpoint | — | Connect to the intended unit or report failure | Partial · Manual ENET lists adapters and opens one TCP connection with no commands. Not exercised by a UI test. TCP only | C1444, C1843, R304 · [#5](https://github.com/Reedyuk/bmw-headunit-carplay/issues/5) |
| Supported units | Session credentials and identity | — | Handle user input, optional remembering and unit identity checks | Gap · no authenticated Mac session · [Scope and checks](Scope.md) | G1538, C2611, R727 · [#21](https://github.com/Reedyuk/bmw-headunit-carplay/issues/21) |
| NBT, EVO, EntryNav2 | Readiness and compatibility | `check` | Show unit-specific status, blockers and next action | Not available on Mac · the simulated readiness demo was removed in f095718 | G1572, C2205, R274 · [#8](https://github.com/Reedyuk/bmw-headunit-carplay/issues/8) |
| Supported units | Save diagnostic data | `logs` | Collect unit logs or a connection report if the unit is absent | Partial · [Mac snapshot and imported log export](Studio/Report.swift). Run [sh Checks/reports.sh](Checks/reports.sh) in macOS for disconnected, empty, redaction and write failure checks. [Save cancellation UI test](UITests/Flow.swift) requires an unlocked Mac. No live device log retrieval. [Verification results](README.md#report-verification-for-22) | G1574, C2087, R677 · [#22](https://github.com/Reedyuk/bmw-headunit-carplay/issues/22) |
| Supported units | Explain failures and phone symptoms | — | Show error codes and targeted troubleshooting | Partial · [Windows E10–E19, E28, E33, E99 and fallback](engine/src/recovery.rs) for imported text and shared phone guidance for logs. [Regression tests](engine/tests/live.rs) via cargo test --locked --manifest-path engine/Cargo.toml. No live collection or Windows binary validation | C2388, C2654, R179, R677 · [#23](https://github.com/Reedyuk/bmw-headunit-carplay/issues/23) |
| Supported units | Restart | `reboot` | Report restart request or failure | Gap · reconnecting a fixture does not reboot hardware · [Scope and checks](Scope.md) | G1573, R304 · [#24](https://github.com/Reedyuk/bmw-headunit-carplay/issues/24) |
| Desktop | Monitor work and reopen history | — | Display progress, protect active jobs and retain history | Partial · private local history of Mac checks is capped, persists and can be cleared; a sleep assertion is held only while a check runs. Real sleep and wake are unverified · [Scope and checks](Scope.md) | G1564, G1599, R746 · [#25](https://github.com/Reedyuk/bmw-headunit-carplay/issues/25) |
| Remote customer and operator | Install for someone | — | Separate car-link companion and operator session support remote work | Gap · no companion integration. Remote desktop is a separate documented alternative · [Scope and checks](Scope.md) | G1123, C2524, R727 · [#26](https://github.com/Reedyuk/bmw-headunit-carplay/issues/26) |
| Desktop | Command-line automation | — | Dispatch named jobs with arguments and return results | Gap · the bundled helper is private to the demo · [Scope and checks](Scope.md) | C1428, C2550, R304 · [#27](https://github.com/Reedyuk/bmw-headunit-carplay/issues/27) |

## Application catalog

| Hardware or scope | Windows workflow | CLI | Expected Windows result | Mac status and evidence | Source |
|---|---|---|---|---|---|
| Original NBT | CarPlay + Android Auto (`app-nbt`) | `install`, `uninstall` | Install, update or remove the combined package and report restart separately | Not available on Mac · the simulated install and removal demo was removed in f095718 | G1952, R274 · [#9](https://github.com/Reedyuk/bmw-headunit-carplay/issues/9) · [#10](https://github.com/Reedyuk/bmw-headunit-carplay/issues/10) |
| Original NBT | Wireless, no phone cable (`app-nbt-wireless`) | — | Bundled wireless option requires compatible USB hardware | Demo · explanatory text only, no wireless validation · [Scope and checks](Scope.md) | G1958, R323 · [#28](https://github.com/Reedyuk/bmw-headunit-carplay/issues/28) |
| Original NBT | myNBT Apps (pick yours) (`app-nbt-mynbt`) | `mynbt-apps` | Open the third-party application manager | External · [Scope and checks](Scope.md) | G1966, R529 · [#29](https://github.com/Reedyuk/bmw-headunit-carplay/issues/29) |
| Original NBT | NBT restarts again and again (`app-nbt-off`) | `off-stick` | Prepare emergency media for a restart loop | Gap · USB media · [Scope and checks](Scope.md) | G1973, R218 · [#30](https://github.com/Reedyuk/bmw-headunit-carplay/issues/30) |
| Original NBT | iDrive controller fix (`app-nbt-knob`) | `knob-fix`, `knob-unfix` | Apply or undo controller compatibility fix | Gap · [Scope and checks](Scope.md) | G1980, R179 · [#31](https://github.com/Reedyuk/bmw-headunit-carplay/issues/31) |
| Original NBT | BMW online services (`app-nbt-online`) | `online-fix`, `online-undo` | Apply or undo online services repair | Gap · [Scope and checks](Scope.md) | G1985, R768 · [#32](https://github.com/Reedyuk/bmw-headunit-carplay/issues/32) |
| NBT EVO | Turn SSH on (once per car) (`app-evo-ssh`) | `evo-ssh` | Hand off to an external access utility | External · [Scope and checks](Scope.md) | G1991, R456 · [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33) |
| NBT EVO | Turn SSH on (until restart) (`app-evo-bavssh`) | `bav-ssh` | Open the temporary-session client | External · [Scope and checks](Scope.md) | G1999, R456 · [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33) |
| NBT EVO | CarPlay Advanced Settings (`app-evo-cpa`) | `install`, `uninstall` | Manage advanced CarPlay settings on ID5/6 | Not available on Mac · the simulated EVO demo was removed in f095718 | G2006, R456 · [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) |
| NBT EVO | Android Auto (`app-evo-aa`) | `install`, `uninstall` with `--android-auto` | Manage Android Auto on ID5/6 | Not available on Mac · the simulated EVO demo was removed in f095718 | G2010, R506 · [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) |
| NBT EVO | NBT Evo ID4 (iDrive 4 only) (`app-evo-id4`) | `install`, `uninstall` with `--app id4` | Manage the ID4-specific bundle independently of ID5/6 | Not available on Mac · the simulated EVO demo was removed in f095718 | G2016, R482 · [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) |
| NBT EVO | HUD Plus (`app-evo-hud`) | `install`, `uninstall` with `--app hudplus` | Add or remove HUD Plus while preserving settings | Not available on Mac · the simulated EVO demo was removed in f095718 | G2024, R529 · [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) |
| NBT EVO | ID6 Apps (pick yours) (`app-evo-id6`) | `id6-installer` | Open the external ID6 app selector | External · [Scope and checks](Scope.md) | G2030, R529 · [#34](https://github.com/Reedyuk/bmw-headunit-carplay/issues/34) |
| EntryNav2 | Android Auto (`app-en-aa`) | `install`, `uninstall` | Manage Android Auto on EntryNav2 | Not available on Mac · the simulated EntryNav2 demo was removed in f095718 | G2036, R412 · [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) |
| EntryNav2 | Apple CarPlay (`app-en-cp`) | `install`, `uninstall` with `--carplay` | Manage CarPlay on EntryNav2 | Not available on Mac · the simulated EntryNav2 demo was removed in f095718 | G2040, R433 · [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) |
| EntryNav2 | BoostDeck (`app-en-boost`) | `install`, `uninstall` with `--app boostdeck` | Manage the boost display | Not available on Mac · the simulated EntryNav2 demo was removed in f095718 | G2045, R529 · [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) |
| EntryNav2 | ShiftDeck (`app-en-shift`) | `install`, `uninstall` with `--app shiftdeck` | Manage the shift display | Not available on Mac · the simulated EntryNav2 demo was removed in f095718 | G2050, R529 · [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) |
| EntryNav2 | Engine Fault Codes (`app-en-codes`) | `install`, `uninstall` with `--app engine-codes` | Manage the fault-code viewer | Not available on Mac · the simulated EntryNav2 demo was removed in f095718 | G2054, R529 · [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) |
| MGU ID7/8 | 1. Turn SSH on (once per car) (`app-mgu-ssh`) | `mgu-ssh` | Hand off to an external access utility | External · [Scope and checks](Scope.md) | G2059, R558 · [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33) |
| MGU ID7/8 | 2. mgu Store (every app below) (`app-mgu-store`) | `mgu-first-install`, `mgu-uninstall` | Launch the store installer or removal flow | External · [Scope and checks](Scope.md) | G2069, R558 · [#35](https://github.com/Reedyuk/bmw-headunit-carplay/issues/35) |
| MGU ID7/8 | Redline, G-Force, timers, dyno (`app-mgu-redline`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2078, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | M Vitals, Live Data, Service (`app-mgu-vitals`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2083, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | eDrive (`app-mgu-edrive`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2087, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | Fault Scanner, Engine Config, Ambient (`app-mgu-scan`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2091, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | Doom (`app-mgu-doom`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2097, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | Maps on cluster (`app-mgu-maps`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2102, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |
| MGU ID7/8 | car-apps, System Monitor (`app-mgu-more`) | — | Listed for selection in the in-car store | External · no Mac store catalog · [Scope and checks](Scope.md) | G2108, R558 · [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) |

## Tools, removable media and companion workflows

| Hardware or scope | Windows workflow | CLI | Expected Windows result | Mac status and evidence | Source |
|---|---|---|---|---|---|
| NBT and USB | Access media | `ssh-stick` | Prepare the corresponding USB media | Gap · [Scope and checks](Scope.md) | G835, C2057, R127 · [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33) |
| Original NBT | Access configuration | `ssh-open` | Report configuration outcome | Gap · [Scope and checks](Scope.md) | G878, R127 · [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33) |
| Original NBT | Legacy wireless cleanup | `wireless-remove` | Remove the older wireless add-on separately from the current bundle | Gap · CLI · [Scope and checks](Scope.md) | C2341, R323 · [#37](https://github.com/Reedyuk/bmw-headunit-carplay/issues/37) |
| MGU ID7/8 | Store status | `mgu-status` | Request status from the store tool | External · CLI · [Scope and checks](Scope.md) | C2079, R558 · [#38](https://github.com/Reedyuk/bmw-headunit-carplay/issues/38) |
| Radxa ZERO 3W and microSD | Create card | `radxa-make` | Select media, verify image and write result, report incomplete cancellation | Gap · [Scope and checks](Scope.md) | G773, G1599, R375 · [#39](https://github.com/Reedyuk/bmw-headunit-carplay/issues/39) |
| Radxa and prepared microSD | Configure card | `radxa-sd` | Apply first-boot settings to an existing image | Gap · [Scope and checks](Scope.md) | G792, R375 · [#40](https://github.com/Reedyuk/bmw-headunit-carplay/issues/40) |
| Radxa and network | Set up board | `radxa-setup` | Configure the bridge and report restart | Gap · [Scope and checks](Scope.md) | G824, R375 · [#41](https://github.com/Reedyuk/bmw-headunit-carplay/issues/41) |
| Radxa and network | Board diagnostics | `radxa-check` | Read board and bridge status | Gap · [Scope and checks](Scope.md) | G828, R375 · [#42](https://github.com/Reedyuk/bmw-headunit-carplay/issues/42) |
| USB or microSD | Restore media | `stick-normal` | Return selected media to an empty standard volume | Gap · [Scope and checks](Scope.md) | G807, R768 · [#43](https://github.com/Reedyuk/bmw-headunit-carplay/issues/43) |
| CIC ID3 and USB | First CarPlay installation | `cic-stick` with `--carplay` | Prepare first-install media for the selected CIC variant | Not available on Mac · the simulated CIC demo was removed in f095718 | G906, R596 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |
| CIC ID3 and USB | CarPlay update | `cic-update` | Prepare update media for an existing installation | Not available on Mac · the simulated CIC demo was removed in f095718 | G978, R596 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |
| CIC ID3 and USB | CarPlay removal | `cic-remove` | Prepare removal media and distinguish it from update media | Not available on Mac · the simulated CIC demo was removed in f095718 | G1042, R596 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |
| CIC ID3 and USB | Android Auto | `cic-stick` (optional `--newest`) | Prepare selected Android Auto release and report unsupported versions | Not available on Mac · the simulated CIC demo was removed in f095718 | G912, R650 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |
| CIC ID3 and USB | Android Auto rollback | — | Refer to the external uninstaller | External · separate from CarPlay removal | G1035, R650 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |
| CIC ID3 and USB | Read result | `cic-result` (CarPlay uses `--carplay`) | Display the unit-generated installation report or explain missing results | Not available on Mac · the simulated CIC demo was removed in f095718 | G995, R650 · [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) |

## EVO follow-up to the baseline

[Mac #12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) had simulated EVO package flows, which f095718 replaced with read-only interface checks. The Mac Device tab now runs check, install, remove and restart on an NBT EVO over SSH through the Windows installer's shared unit-side code (`src/evo_ops.rs`). Unverified on hardware. ID4 uses a separate bundle on Windows, and ID5 and ID6 share prerequisite and mutual exclusion rules. External utilities remain unavailable. No physical EVO hardware was tested.

## EntryNav2 follow-up to the baseline

[Mac #13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) had simulated EntryNav2 package management, which f095718 removed. The Mac app now offers no EntryNav2 package action, and physical device behavior and settings retention remain unverified.

## CIC follow-up to the baseline

[Mac #14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) had a simulated CIC media demo, which f095718 removed. The Mac app prepares no CIC media. The Units tab lists the two CIC plugins with credits and marks their actions unavailable. USB preparation, physical report interpretation and bench evidence remain open.

## Cross-check and remaining work

The tables cover 27 catalog IDs and 31 distinct public action names. Shared verbs are counted once. The four internal Windows media helpers (`sd-write`, `sd-wifi`, `sd-clear`, `sd-empty`) belong to card preparation and restoration, not four additional user workflows. See [media dispatch](../src/sdcard.rs) and C2537.

- The README usage block at R304 is illustrative. The parser at C1428 accepts more actions than the help at C2550, including `radxa-make`. G773 exposes that workflow. The CLI also routes package variants through a shared pair of actions. G543–577 and C1435–1462 distinguish selectors from verbs. The GUI also supplies the family guard `--for` where applicable. For package changes the default on EVO ID5/6 is CarPlay Advanced Settings and on EntryNav2 it is Android Auto. Read-only checks can infer the installed variant (C2232, C2250).
- The EVO ID5/6 CarPlay settings and Android Auto options require existing CarPlay and are mutually exclusive. ID4 has a distinct implementation. Track them separately in [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12). EntryNav2 has its own two package variants and three extra apps in [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13).
- [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) covers CIC media. A prepared stick is not evidence of a successful vehicle installation. Record the result from the unit independently.
- [#15](https://github.com/Reedyuk/bmw-headunit-carplay/issues/15) should account for remaining tools, the [remote companion](../car-link/src/main.rs), external installer availability and in-car handoffs. [#17](https://github.com/Reedyuk/bmw-headunit-carplay/issues/17) covers Mac updates. Keep [#6](https://github.com/Reedyuk/bmw-headunit-carplay/issues/6) open for live detection and [#8](https://github.com/Reedyuk/bmw-headunit-carplay/issues/8), [#9](https://github.com/Reedyuk/bmw-headunit-carplay/issues/9), [#10](https://github.com/Reedyuk/bmw-headunit-carplay/issues/10) open for physical NBT validation.
- Mac-only conveniences such as demo reset, appearance selection and previewing a report do not replace Windows device workflows. No public Mac CLI or Windows executable compatibility is assumed.

## Verification record

The inventory was checked statically against the catalog, argument parser, dispatch and README headings at the revision above. All 11 named Mac UI tests passed in the preceding run at this baseline. They exercise simulated inputs and local files. No Windows executable or vehicle was run for this documentation change.

Windows regression references include [CLI options, cable parsing and error mapping](../src/main.rs) (C2740–2822), [GUI progress, remote fields and updates](../src/gui.rs) (G2239–2294), [privacy tests](../src/privacy.rs), [CIC verdict tests](../src/cic.rs) and the [shared detector](../src/unit_kind.rs). Recheck these when a port changes shared behavior.
