#!/usr/bin/env python3
"""Rune 壳性能探针（Windows 本机；release exe）。

口径与 GPUI `scripts/ab-probe.ps1` 对齐：
- 启动 → 主窗可见：外部 perf_counter + EnumWindows 按 PID 轮询（20ms）；
- 窗口出现后 6s 采 WorkingSet / PrivateUsage；
- 首帧后 25s 起测 5s 空闲 CPU（稳态口径；15s 启动轻维护已结束，
  避免 WAL/附件 GC 落进采样窗——R20 起校准，旧基线 12s 已作废）；
- 单进程（Rune 无 WebView 子进程树）。

为什么用 Python 而不是 PowerShell：本机 PowerShell `Start-Process` 在
非交互会话里会被 GUI 子进程的 stdout 句柄挂住（探针曾卡死 >90s）；
`subprocess.Popen(stdout=DEVNULL)` + ctypes 直接读 Win32 计数更稳。

用法：
  python -I apps/desktop-rune/scripts/perf_probe.py \
    --exe apps/desktop-rune/target/release/orbit-rune.exe \
    --data-dir apps/desktop-rune/target/tmp/rune20k --runs 1
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

def ensure_aumid(data_dir: Path) -> None:
    """预置 Windows 通知身份，避免受限会话下 notify-rust 等待线程自旋。

    探针以普通用户跑时 HKCU 可写；写失败（低完整性/策略）只记日志。
    没有 AUMID 时，`notify_due` 的 `wait_for_response` 线程在通知平台
    不可用时可能空转，把 50k 空闲 CPU 读成 ~95%（2026-12-14 定位）。
    """
    try:
        import winreg

        key = winreg.CreateKey(
            winreg.HKEY_CURRENT_USER,
            r"Software\Classes\AppUserModelId\cn.wait.orbit",
        )
        winreg.SetValueEx(key, "DisplayName", 0, winreg.REG_SZ, "循迹")
        icon = (data_dir / "cache" / "app-icon.ico").resolve()
        icon_uri = "file:///" + str(icon).replace("\\", "/")
        winreg.SetValueEx(key, "IconUri", 0, winreg.REG_SZ, icon_uri)
        winreg.CloseKey(key)
    except OSError as error:
        print(f"[rune-probe] AUMID precreate skipped: {error}", file=sys.stderr)


user32 = ctypes.windll.user32
psapi = ctypes.windll.psapi
kernel32 = ctypes.windll.kernel32

PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010
SIZE_T = ctypes.c_size_t
DWORD = wintypes.DWORD


class PROCESS_MEMORY_COUNTERS_EX(ctypes.Structure):
    _fields_ = [
        ("cb", DWORD),
        ("PageFaultCount", DWORD),
        ("PeakWorkingSetSize", SIZE_T),
        ("WorkingSetSize", SIZE_T),
        ("QuotaPeakPagedPoolUsage", SIZE_T),
        ("QuotaPagedPoolUsage", SIZE_T),
        ("QuotaPeakNonPagedPoolUsage", SIZE_T),
        ("QuotaNonPagedPoolUsage", SIZE_T),
        ("PagefileUsage", SIZE_T),
        ("PeakPagefileUsage", SIZE_T),
        ("PrivateUsage", SIZE_T),
    ]


class FILETIME(ctypes.Structure):
    _fields_ = [("dwLowDateTime", DWORD), ("dwHighDateTime", DWORD)]


EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def find_window(pid: int) -> int:
    found: list[int] = []

    def callback(hwnd, _lparam):
        owner = DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            found.append(hwnd)
            return False
        return True

    user32.EnumWindows(EnumWindowsProc(callback), 0)
    return found[0] if found else 0


def memory_mb(pid: int) -> tuple[float, float]:
    handle = kernel32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
    if not handle:
        return (0.0, 0.0)
    try:
        counters = PROCESS_MEMORY_COUNTERS_EX()
        counters.cb = ctypes.sizeof(counters)
        psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb)
        return (
            round(counters.WorkingSetSize / 1048576, 1),
            round(counters.PrivateUsage / 1048576, 1),
        )
    finally:
        kernel32.CloseHandle(handle)


def cpu_seconds(pid: int) -> float:
    handle = kernel32.OpenProcess(PROCESS_QUERY_INFORMATION, False, pid)
    if not handle:
        return 0.0
    try:
        creation, exit_time, kernel, user = FILETIME(), FILETIME(), FILETIME(), FILETIME()
        if not kernel32.GetProcessTimes(
            handle,
            ctypes.byref(creation),
            ctypes.byref(exit_time),
            ctypes.byref(kernel),
            ctypes.byref(user),
        ):
            return 0.0
        to_int = lambda value: (value.dwHighDateTime << 32) | value.dwLowDateTime
        return (to_int(kernel) + to_int(user)) / 10_000_000
    finally:
        kernel32.CloseHandle(handle)


def run_once(exe: Path, data_dir: Path, settle_ms: int, idle_settle_ms: int, timeout_ms: int, opaque: bool = False):
    env = os.environ.copy()
    env["ORBIT_DATA_DIR"] = str(data_dir)
    # 默认走真实 Mica 窗口（用户口径）。opaque 仅供截屏/自动化：可见桌面下
    # opaque 窗口会自由提交（160Hz），空闲 CPU 读数不代表用户态。
    if opaque:
        env["ORBIT_OPAQUE_WINDOW"] = "1"

    # 把真实指针移出窗口：探针测的是稳态空闲，不应把鼠标悬停算进来。
    user32.SetCursorPos(0, 0)

    started = time.perf_counter()
    proc = subprocess.Popen(
        [str(exe)],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        close_fds=True,
    )
    hwnd = 0
    try:
        while (time.perf_counter() - started) * 1000 < timeout_ms:
            if proc.poll() is not None:
                raise RuntimeError(f"进程提前退出（exit {proc.returncode}）")
            hwnd = find_window(proc.pid)
            if hwnd:
                break
            time.sleep(0.02)
        startup_ms = round((time.perf_counter() - started) * 1000)
        if not hwnd:
            raise RuntimeError(f"{timeout_ms}ms 内未出现可见主窗")

        time.sleep(settle_ms / 1000)
        ws_mb, private_mb = memory_mb(proc.pid)

        remaining = max(0, idle_settle_ms - settle_ms)
        time.sleep(remaining / 1000)
        ws_late_mb, _ = memory_mb(proc.pid)
        cpu_before = cpu_seconds(proc.pid)
        time.sleep(5)
        cpu_s = round(cpu_seconds(proc.pid) - cpu_before, 3)
        return {
            "startupMs": startup_ms,
            "wsMB": ws_mb,
            "privateMB": private_mb,
            "wsLateMB": ws_late_mb,
            "idleCpuS5s": cpu_s,
        }
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    parser.add_argument("--data-dir", required=True)
    parser.add_argument("--runs", type=int, default=1)
    parser.add_argument("--settle-ms", type=int, default=6000)
    parser.add_argument("--idle-settle-ms", type=int, default=25000)
    parser.add_argument("--timeout-ms", type=int, default=20000)
    parser.add_argument("--opaque", action="store_true", help="用不透明窗口（截屏/自动化；可见桌面空闲读数不作为门禁口径）")
    parser.add_argument("--out", default="target/tmp/perf-rune.json")
    args = parser.parse_args()

    exe = Path(args.exe).resolve()
    data_dir = Path(args.data_dir).resolve()
    if not exe.exists():
        print(f"[rune-probe] 缺 exe: {exe}", file=sys.stderr)
        return 1
    if not data_dir.exists():
        print(f"[rune-probe] 缺数据目录: {data_dir}", file=sys.stderr)
        return 1

    ensure_aumid(data_dir)
    samples = []
    for run in range(1, args.runs + 1):
        sample = run_once(
            exe, data_dir, args.settle_ms, args.idle_settle_ms, args.timeout_ms
        )
        sample["run"] = run
        samples.append(sample)
        print(
            f"[rune-probe] run {run}: startup={sample['startupMs']}ms "
            f"ws={sample['wsMB']}MB private={sample['privateMB']}MB "
            f"idle={sample['idleCpuS5s']}s/5s",
            flush=True,
        )

    payload = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "exe": str(exe),
        "dataDir": str(data_dir),
        "samples": samples,
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[rune-probe] wrote {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
