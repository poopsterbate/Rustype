#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if ! xcode-select -p >/dev/null 2>&1 || ! xcrun --find clang >/dev/null 2>&1; then
    echo "Install Apple Command Line Tools with xcode-select --install, then open this file again."
    echo "请先运行 xcode-select --install 安装 Apple 命令行工具，然后重新打开本文件。"
    echo "請先執行 xcode-select --install 安裝 Apple 命令列工具，然後重新開啟此檔案。"
    exit 1
fi
echo "Preparing Rustype · 正在准备安装包 · 正在準備安裝套件"
bash mac/build.sh --prebuilt
open "$PWD/dist/Rustype.pkg"
