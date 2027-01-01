#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
swiftc Studio/Demo.swift Checks/DemoCheck.swift -o "$build/check"
"$build/check"
