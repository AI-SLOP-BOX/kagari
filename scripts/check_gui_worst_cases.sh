#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

python3 scripts/check_gui_worst_cases.py

if [[ "${1:-}" == "--with-harness" ]]; then
  ssh aislopbox@orenopc 'cd ~/kagari-linux-check && CARGO_INCREMENTAL=0 cargo test --bin kagari-studio --features ame harness_interactions'
fi
