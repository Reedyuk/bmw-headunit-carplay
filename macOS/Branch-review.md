# BMW Headunit Studio · pushed branch review

[23 commits from 702570f through 0e4fe5b](https://github.com/Reedyuk/bmw-headunit-carplay/compare/702570f...0e4fe5b) · [Parent specification #1](https://github.com/Reedyuk/bmw-headunit-carplay/issues/1)

**Decision: keep this build at prototype status.** It demonstrates native SwiftUI workflows and limited wired connectivity. It does not establish that a Mac can identify a physical unit, inspect its installed packages, perform an installation or restore a previous configuration.

## Highest-priority findings

1. **A reachable TCP endpoint cannot establish identity.** [Suggestions](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/Suggestions.swift#L4) consults two cached addresses. [Manual ENET](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/Manual.swift#L90) opens a wired TCP connection. Stale entries and a newly attached unit with no cache entry can both mislead. Keep hardware actions disabled until an authorized read-only identity check and disconnect tests pass.
2. **Package verification is simulated.** [The change handler](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/Studio.swift#L349) writes to a local collection and reads the same collection back. [The Rust helper](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/check.rs#L5) derives generation from a fixture argument. [CIC](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/CICDemo.swift#L42) displays a selected scenario. None provides independent device evidence.
3. **Recovery and accessibility evidence is incomplete.** [Selecting another unit](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/Studio.swift#L163) clears the pending interruption even though Tools describes the next change. [Reports](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Studio/Report.swift#L29) expose the raw unverified status instead of the dashboard's recovery guidance. Preserve or explicitly scope the interruption and align the report with the screen. Capture Finder, VoiceOver and appearance checks.
4. **Release prerequisites are outstanding.** Local signature integrity, a notarized distribution and a clean downloaded installation require different evidence. No distribution or update validation was found.

## Ticket assessment at the pushed revision

All 17 original children were open with no issue comments at review time. These assessments describe evidence, not GitHub state. The [UI suite](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/UITests/Flow.swift) and [Windows matrix](https://github.com/Reedyuk/bmw-headunit-carplay/blob/0e4fe5b/macOS/Windows-parity.md) are the primary references.

| Ticket | Assessment | Evidence and remaining work |
|---|---|---|
| [#2](https://github.com/Reedyuk/bmw-headunit-carplay/issues/2) Mac shell | Partial | testNavigation covers six keyboard destinations. Verify Finder, VoiceOver and both appearances. |
| [#3](https://github.com/Reedyuk/bmw-headunit-carplay/issues/3) Demo | Partial | testRecovery covers interruption and relaunch. Instrument zero vehicle traffic independently. Verify interruption behavior when switching targets. |
| [#4](https://github.com/Reedyuk/bmw-headunit-carplay/issues/4) Rust check | Partial | testFailedCheckAllowsRetry and the packaged helper cover failure and progress. Windows regressions are outstanding. |
| [#5](https://github.com/Reedyuk/bmw-headunit-carplay/issues/5) Manual ENET | Partial | testManualConnection uses a simulated adapter. Verify real adapter binding, denial, cancellation and zero application writes. |
| [#6](https://github.com/Reedyuk/bmw-headunit-carplay/issues/6) Detection | Partial | testDetection covers cache selection and expiry. No live identity or availability proof. |
| [#7](https://github.com/Reedyuk/bmw-headunit-carplay/issues/7) Private reports | Core criteria met | testReport covers secret exclusion, cancelled save and preview equality. Link results before closure. Align recovery messaging. Raw device logs are a separate gap. |
| [#8](https://github.com/Reedyuk/bmw-headunit-carplay/issues/8) Readiness | Demo | testReadiness covers stale targets and an unsupported fixture. No live inventory. |
| [#9](https://github.com/Reedyuk/bmw-headunit-carplay/issues/9) Installation | Demo | testInstallation and testUnverifiedInstallation cover cancellation, interruption and failure. No physical installation or independent verification. |
| [#10](https://github.com/Reedyuk/bmw-headunit-carplay/issues/10) Removal | Demo | testRemoval, testRecovery and testRemovalStillInstalled cover retained state and recovery. No bench restore evidence. |
| [#11](https://github.com/Reedyuk/bmw-headunit-carplay/issues/11) Inventory | Core criteria met | 55 rows cross-reference 27 Windows GUI catalog entries and 31 CLI actions. Source coverage is separate from runtime validation. |
| [#12](https://github.com/Reedyuk/bmw-headunit-carplay/issues/12) EVO | Demo | testEvoVariants covers generation restrictions and package conflicts. No firmware or hardware validation. |
| [#13](https://github.com/Reedyuk/bmw-headunit-carplay/issues/13) EntryNav2 | Demo | testEntryNav2 and testEntryCompatibility cover five packages and blocked actions. No live restart, update or retention evidence. |
| [#14](https://github.com/Reedyuk/bmw-headunit-carplay/issues/14) CIC | Demo | testCIC exercises media choices and outcome labels. No physical USB preparation or real report parsing. |
| [#15](https://github.com/Reedyuk/bmw-headunit-carplay/issues/15) Remaining tools | Missing at review baseline | The baseline grouped remaining work under one ticket. See the follow-up reconciliation below. |
| [#16](https://github.com/Reedyuk/bmw-headunit-carplay/issues/16) Signed DMG | Outstanding | Developer ID, notarization and clean macOS 15 offline launch needed. |
| [#17](https://github.com/Reedyuk/bmw-headunit-carplay/issues/17) Sparkle | Outstanding | Manual and opt-in checks, offline behavior and signed update validation needed. |
| [#18](https://github.com/Reedyuk/bmw-headunit-carplay/issues/18) Public release | Outstanding | Require release evidence, compatibility claims backed by bench results and a fresh download check. |

## Test evidence and next steps

The saved Xcode result bundle for the 15-test run recorded 15 passes with zero failures or skips. The final CIC change then passed a focused one-test rerun. This review inspected those results and the pushed source. It did not rerun Windows, access a vehicle or validate a downloaded build. The earlier full suite and the later focused run are distinct.

First finish the read-only connection milestone and the Windows regression checks. Record a named model, software version, build and redacted results before claiming hardware support. Keep simulator and bench sign-off separate. A first-run preparation checklist and restart guidance from [#1](https://github.com/Reedyuk/bmw-headunit-carplay/issues/1) are also outstanding.

## Follow-up reconciliation after the review

Under [#15](https://github.com/Reedyuk/bmw-headunit-carplay/issues/15), 25 new milestone 5 issues ([#19](https://github.com/Reedyuk/bmw-headunit-carplay/issues/19)–[#43](https://github.com/Reedyuk/bmw-headunit-carplay/issues/43)) cover 35 inventory rows. Seven in-car catalog entries share [#36](https://github.com/Reedyuk/bmw-headunit-carplay/issues/36) and five external access or prerequisite entries share [#33](https://github.com/Reedyuk/bmw-headunit-carplay/issues/33). The other 20 rows reference existing issues. Every new issue requires linked evidence or a documented scope decision. Tracking a gap does not implement its workflow.

The [current tracking matrix](Windows-parity.md) links each row to its issue. Keep [#15](https://github.com/Reedyuk/bmw-headunit-carplay/issues/15) open until the evidence has been reviewed. No tickets were closed as part of the assessment.
