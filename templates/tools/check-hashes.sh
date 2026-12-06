#!/usr/bin/env bash
# Recompute every template and source declaration hash and compare with
# templates/hashes.json (task 1.3.6). Exit 1 on any mismatch.
# Usage: templates/tools/check-hashes.sh [templates_dir]   (default: templates)
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo run -q -p trayse-templates --bin trayse-template-hashes -- check "${1:-templates}"
