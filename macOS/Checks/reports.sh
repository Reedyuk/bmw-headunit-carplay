#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
build=$(mktemp -d)
trap 'rm -f "$build/check"; rmdir "$build"' EXIT
swiftc Studio/Report.swift Checks/ReportCheck.swift -o "$build/check"
printf 'Error on Control Transfer\npassword=private-marker 192.168.1.123\n' |
    cargo run --quiet --locked --manifest-path engine/Cargo.toml -- inspect | "$build/check"
