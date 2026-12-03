#!/usr/bin/env bash
# 构建并截取 orbit GPUI 桌面窗口（M0/M1 视觉验证）。
# 用法：scripts/gpui_shot.sh <名称> [--no-build] [-- <app 参数...>]
# 依赖 scripts/grab_window.ps1（PrintWindow 才能抓到 GPUI/DirectComposition 内容；
# BitBlt 只会拍到桌面壁纸）。必须用 pwsh（powershell 5.1 受执行策略拦截）。
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
NAME="${1:-shot}"
shift || true
NOBUILD=""
[ "${1:-}" = "--no-build" ] && { NOBUILD=1; shift || true; }
[ "${1:-}" = "--" ] && shift
cd "$ROOT/apps/desktop-gpui" || exit 1

stop_app() {
  powershell -NoProfile -Command "Get-Process orbit-gpui -ErrorAction SilentlyContinue | Stop-Process -Force" >/dev/null 2>&1 || true
  sleep 1
}

stop_app
if [ -z "$NOBUILD" ]; then
  CARGO_TERM_COLOR=never cargo build 2>&1 | tail -2
fi

mkdir -p "$ROOT/target/gpui-shots"
TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
ORBIT_OPAQUE_WINDOW=1 ORBIT_SHOT_SESSION=1 "$TARGET_DIR/debug/orbit-gpui.exe" "$@" >/tmp/orbit-gpui.log 2>&1 &
sleep 5
PID=$(tasklist 2>/dev/null | grep -i "orbit-gpui" | head -1 | awk '{print $2}')
if [ -z "${PID:-}" ]; then
  echo "app did not start"
  tail -30 /tmp/orbit-gpui.log
  exit 1
fi
echo "pid=$PID"
pwsh -NoProfile -File "$ROOT/scripts/grab_window.ps1" -TargetPid "$PID" -Class "Zed::Window" \
  -Out "$ROOT/target/gpui-shots/$NAME.png" 2>&1 | grep -E "saved|no matching|error"
stop_app
echo "shot: target/gpui-shots/$NAME.png"
