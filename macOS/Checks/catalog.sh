#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
build=$(mktemp -d)
trap 'rm -f "$build/check"; rmdir "$build"' EXIT
swiftc Studio/Catalog.swift Checks/CatalogCheck.swift -o "$build/check"
"$build/check" ../src/gui.rs ../Cargo.toml "${1:-}"
