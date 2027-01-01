#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo run --locked -p rustype-tools --bin unix-package -- linux
