#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
exec cargo run --locked -p rustype-tools --bin unix-package -- mac
