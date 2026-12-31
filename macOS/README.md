# BMW Headunit Studio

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

Run check launches the bundled studio-check helper with a fixed simulation fixture. It identifies the unit using the same log classifier as the Windows GUI. The helper sends progress:identify followed by result:nbt on separate lines. Only a successful exit with both events in order unlocks the simulated actions. Installed state lives in the current demo window. No vehicle connection is attempted.

Use the launch argument --fail-first-check to simulate an unknown unit. Verify that the first check fails and a retry restores access to Applications.
