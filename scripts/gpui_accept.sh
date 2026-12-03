#!/usr/bin/env bash
# GPUI 截图验收脚本：构建（可跳过）→ 启动 → PrintWindow 抓图 → 关进程。
#
# 用法：
#   scripts/gpui_accept.sh <截图名> [obsidian|deep-sea|twilight|emerald-night|daylight] [--no-build]
# 产物：target/gpui-shots/<截图名>.png（1296×840，含标题栏与 8px 客户区偏移）
# 说明：
#   - 本机前台被 DSH 浏览器占用，普通截屏只能抓到 DSH；必须对目标 hwnd 走
#     PrintWindow（grab_window.ps1）。
#   - 运行中的 exe 会锁文件，构建前先停进程；GUI 必须用子 shell 脱离 ops job。
#   - MainWindowHandle 才是真正的 1296×840 窗口；按 pid+class 枚举会误抓
#     Zed::PlatformWindow（16×16 隐藏窗）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GPUI_DIR="$ROOT/apps/desktop-gpui"
NAME="${1:?用法: gpui_accept.sh <截图名> [palette] [--no-build]}"
PALETTE="${2:-obsidian}"
BUILD="1"
for arg in "$@"; do
  [[ "$arg" == "--no-build" ]] && BUILD="0"
done

TARGET_DIR="${CARGO_TARGET_DIR:-$GPUI_DIR/target}"
EXE="$TARGET_DIR/debug/orbit-gpui.exe"
OUT="$ROOT/target/gpui-shots/$NAME.png"
mkdir -p "$ROOT/target/gpui-shots"

stop_app() {
  powershell -NoProfile -Command \
    "Get-Process orbit-gpui -ErrorAction SilentlyContinue | Stop-Process -Force" \
    >/dev/null 2>&1 || true
}

stop_app
if [[ "$BUILD" == "1" ]]; then
  ( cd "$GPUI_DIR" && cargo build --quiet )
fi
if [[ ! -f "$EXE" ]]; then
  echo "缺少二进制：$EXE（先 cargo build）" >&2
  exit 2
fi

( ORBIT_OPAQUE_WINDOW=1 ORBIT_PALETTE="$PALETTE" "$EXE" >/tmp/orbit-gpui.log 2>&1 & )
sleep 3

PID="$(powershell -NoProfile -Command \
  "(Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1).Id" | tr -d '\r')"
HWND="$(powershell -NoProfile -Command \
  "(Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1).MainWindowHandle" | tr -d '\r')"
if [[ -z "$PID" || "$PID" == "0" || -z "$HWND" || "$HWND" == "0" ]]; then
  echo "启动失败，日志：" >&2
  tail -20 /tmp/orbit-gpui.log >&2
  exit 3
fi

timeout 40 pwsh -NoProfile -File "$ROOT/scripts/grab_window.ps1" \
  -TargetPid "$PID" -Hwnd "$HWND" -Out "$OUT" | tail -2
stop_app
echo "OK $OUT"
