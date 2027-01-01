# Mac scope decisions for the #15 follow-ups

The Mac app is read-only except for the Device tab, which can run the Windows installer's unit-side operations (check, install, remove, restart) on an NBT EVO over SSH. Those writes are **not yet verified on hardware**. Nothing else sends an application command, writes media or launches an external tool. Each entry below records what is implemented as a checked model, what is a scope decision, and what evidence is still missing. Nothing here is hardware evidence. Run `sh Checks/outcomes.sh`, `sh Checks/catalog.sh` and `cargo test --locked --manifest-path engine/Cargo.toml` from this directory.

## #20 Offline package availability
The Packages tab hashes a chosen folder against the eight packages Windows `prefetch` caches ([Offline.swift](Studio/Offline.swift)). Empty, verified, invalid and incomplete sets are separate results. Only a fully verified set reads as complete, and even then no head unit is checked. The check confirms each hash appears in the Windows source. An unreadable folder is an error, not an empty cache. Offline retry is not tested. Downloading is out of scope.

## #21 Session identity and credentials
The Mac accepts no credentials. Unsupported: password entry, remembered credentials, key-based sessions and unit identity verification. `Authentication.compare` returns match, mismatch or unverified. The engine receives input on stdin only and its arguments are fixed, so no secret can appear in a process argument. The check asserts the argument line by source match, not by behaviour. Cancellation and log exclusion are not tested because no session exists.

## #24 Restart versus recovery
`RestartSession` reports pending, disconnected and recovered. A closed connection never counts as a restart or as recovery, and a reconnect only counts after a close that followed a request. The Mac sends no restart command. Recovery still reads as identity unverified.

## #25 Job history and sleep
Connection checks are recorded in a private file under Application Support. Entries hold a fixed kind, a fixed outcome and a date: no address, adapter or name. The history survives restart, keeps 50 entries and can be cleared. A sleep assertion is held only while a connection attempt is in progress and is released once connected and on every stop. Not verified: behaviour across a real sleep and wake.

## #26 Remote assistance and companion
Unsupported. The Windows car-link companion has no Mac counterpart and no live remote support is claimed. `RemoteHandoff` models offer, consent, revocation and disconnection, and its report contains fixed words only.

## #27 Automation surface
The Radxa tab reads a Radxa bridge board over SSH (`radxa`, one fixed read-only script, shared with Windows `radxa-check`) and checks a mounted prepared card's first-boot file (`radxa-card`); it changes neither and never shows a Wi-Fi password. The Device tab also lists attached removable disks (engine action `media`, which only parses `diskutil list -plist external physical` from stdin). The Device tab never writes. Only the Disks tab's engine actions `media-restore` and `radxa-make` erase or write, and only one whole external USB or SD disk that the user picked and typed again; the engine refuses internal disks, fixed (non-removable) external drives, partitions and disks over 600 GB and changes nothing on cancellation. `radxa-setup` installs the bridge on a board over SSH. The private engine actions are `inspect` and `link` (read-only) and `unit` (SSH to the head unit, request as JSON on stdin so the password never reaches argv; progress lines then a final `RESULT {json}` line; the package must match the official release sha256; install needs a backup folder). The `unit` code is the Windows installer's own (`src/evo_ops.rs`, `src/ssh_profiles.rs`, `src/unit_probe.rs`), shared by path. Exit codes: 0 result printed, 2 unknown or missing action, 3 input rejected or unreadable, 4 local interface read failed. Results are JSON objects; there is no structured error payload. Windows verbs such as `install`, `reboot` and `prefetch` are unsupported and exit 2. There is no public command line yet. Covered by the engine test `automation_exit_codes_are_stable_and_arguments_stay_private`.

## #28 Original NBT wireless
`WirelessAdapter.classify` returns supported, absent or unknown. Only the four USB IDs the Windows app lists as working count as supported. Every other adapter is unknown, because the Windows list names non-working models without IDs. Prerequisites and the wired fallback appear on the Units entry. No adapter is read from hardware yet.

## #29, #33, #34, #35, #36 External tools, access and the in-car catalog
The Units tab marks every external tool unavailable and launches nothing, so there is no handoff to cancel. An incompatible or missing external tool is therefore not reachable. ID6 Apps is marked ID6 only in text. It is not gated by detected unit generation. mgu Store setup and removal are separated from in-car app management. The seven MGU store groups are labelled in-car offerings and never Mac installs. The five access entries have a per-family prerequisite table. New access methods stay out of scope per #1.

## #30 Emergency media
Emergency media guidance itself creates nothing. The Disks tab can write media: an empty typed confirmation changes nothing, and "Cancel writing" stops a Radxa card write at the next block through a cancel file the engine polls, leaving an unfinished card that is reported as such. Restoring a stick cannot be cancelled once started.

## #31, #32, #37, #38 Repair outcomes and store status
`Outcomes` models controller fixtures (affected, unaffected, inconclusive), online services (unsupported, pending repair, verified restore, uncertain), legacy wireless cleanup (legacy only, current only, mixed, ambiguous, never removing the current bundle) and mgu Store status (an unavailable check is not shown as missing). Separate bench evidence is required before any repair or undo is claimed.

## #39, #41, #43 Radxa setup, card writing and media restore
Implemented against scripted SSH and `diskutil` (engine tests in `disk_write.rs` and `unit_tests.rs`); shared Windows code is `src/card_image.rs`, `src/radxa_setup.rs`, `src/radxa_card.rs` and `src/radxa_diag.rs`. Setup reports *started* separately from *ready*, which only a later board reading (its own setup log) can say. Not verified: the real write, the administrator prompt (the app is sandboxed, which likely blocks it), a real board restart, and that unrelated volumes survive on real disks. Those are the checklist in [#47](https://github.com/Reedyuk/bmw-headunit-carplay/issues/47).
