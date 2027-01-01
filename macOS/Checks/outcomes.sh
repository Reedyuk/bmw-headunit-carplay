#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
swiftc Studio/Offline.swift Studio/History.swift Studio/Outcomes.swift Studio/Catalog.swift Checks/OutcomesCheck.swift -o "$build/check"
"$build/check" ..
