#!/usr/bin/env python3
"""Rune 壳真实窗口「输入到呈现」延迟探针（Windows 本机）。

原理：Rune 0.0.1（2f4529ff 起）内置 interaction tracing——设置 `RUNE_PERF=1`
（并可用 `RUNE_PERF_SLOW_MS` 降低慢交互阈值）后，每个被计时的输入会以 OTLP/HTTP JSON
形式 POST 到 `127.0.0.1:27686/v1/traces`，span `ui.interaction` 带
`rune.input_to_present_ms`（输入到达 → GPU 呈现等待结束，含 queue/update/encode/present）。
本探针起一个本地收集服务、用 `--window-script` 在真实窗口回放一段切视图/切页/切设置分区
的输入脚本，采集并汇总 p50/p95/max，打印 JSON。

用法：
  python -I apps/desktop-rune/scripts/present_probe.py \
    --exe apps/desktop-rune/target/release/orbit-rune.exe \
    --data-dir apps/desktop-rune/target/tmp/rune-demo \
    --out apps/desktop-rune/target/tmp/present-rune.json
"""

from __future__ import annotations

import argparse
import http.server
import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

DEFAULT_SCRIPT = [
    {"t": 1.0, "type": "tap", "key": "view-board"},
    {"t": 1.6, "type": "tap", "key": "view-list"},
    {"t": 2.2, "type": "tap", "key": "view-table"},
    {"t": 2.8, "type": "tap", "key": "view-calendar"},
    {"t": 3.4, "type": "tap", "key": "view-matrix"},
    {"t": 4.0, "type": "tap", "key": "view-list"},
    {"t": 4.6, "type": "tap", "key": "quick-today"},
    {"t": 5.2, "type": "tap", "key": "footer-settings"},
    {"t": 5.8, "type": "tap", "key": "set-security"},
    {"t": 6.4, "type": "tap", "key": "set-data"},
    {"t": 7.0, "type": "tap", "key": "set-backup"},
    {"t": 7.6, "type": "tap", "key": "theme"},
]


class Collector:
    def __init__(self, port: int) -> None:
        self.bodies: list[dict] = []
        self.lock = threading.Lock()
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):  # noqa: N802
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length)
                try:
                    body = json.loads(raw.decode("utf-8"))
                    with outer.lock:
                        outer.bodies.append(body)
                except Exception:
                    pass
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", "2")
                self.end_headers()
                self.wfile.write(b"{}")

            def log_message(self, *_args):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def close(self) -> None:
        self.server.shutdown()
        self.server.server_close()

    def spans(self) -> list[dict]:
        out = []
        with self.lock:
            bodies = list(self.bodies)
        for body in bodies:
            for rs in body.get("resourceSpans", []):
                for ss in rs.get("scopeSpans", []):
                    out.extend(ss.get("spans", []))
        return out


def attr_map(span: dict) -> dict[str, object]:
    out = {}
    for item in span.get("attributes", []):
        value = item.get("value", {})
        for key in ("stringValue", "doubleValue", "intValue", "boolValue"):
            if key in value:
                out[item.get("key", "")] = value[key]
                break
    return out


def percentile(values: list[float], p: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    rank = round((len(ordered) - 1) * p)
    return ordered[rank]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    parser.add_argument("--data-dir", required=True)
    parser.add_argument("--script", default="")
    parser.add_argument("--seconds", type=float, default=9.0)
    parser.add_argument("--port", type=int, default=27686)
    parser.add_argument("--out", default="")
    args = parser.parse_args()

    exe = Path(args.exe).resolve()
    data_dir = Path(args.data_dir).resolve()
    if not exe.exists():
        print(f"missing exe: {exe}", file=sys.stderr)
        return 2
    if args.script:
        script_path = Path(args.script).resolve()
    else:
        base = Path(args.out) if args.out else Path("present-rune.json")
        script_path = base.with_suffix(".script.json")
        script_path.parent.mkdir(parents=True, exist_ok=True)
        script_path.write_text(json.dumps(DEFAULT_SCRIPT, ensure_ascii=False), encoding="utf-8")

    collector = Collector(args.port)
    env = os.environ.copy()
    env["ORBIT_DATA_DIR"] = str(data_dir)
    env["RUNE_PERF"] = "1"
    env["RUNE_PERF_SLOW_MS"] = "0.001"
    env.setdefault("OTEL_SERVICE_NAME", "orbit-rune")

    proc = subprocess.Popen(
        [str(exe), "--window-script", str(script_path)],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    deadline = time.time() + args.seconds
    while time.time() < deadline and proc.poll() is None:
        time.sleep(0.1)
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
    stdout = proc.stdout.read() if proc.stdout else ""
    time.sleep(0.5)
    spans = collector.spans()
    collector.close()

    interactions = []
    for span in spans:
        if span.get("name") != "ui.interaction":
            continue
        attrs = attr_map(span)
        value = attrs.get("rune.input_to_present_ms")
        if isinstance(value, (int, float)):
            interactions.append(
                {
                    "ms": float(value),
                    "action": attrs.get("rune.action", ""),
                    "route": attrs.get("rune.route", ""),
                    "work_ms": attrs.get("rune.work_ms", 0),
                    "nodes": attrs.get("rune.nodes", 0),
                }
            )
    values = [item["ms"] for item in interactions]
    actions: dict[str, list[float]] = {}
    for item in interactions:
        actions.setdefault(str(item["action"]), []).append(item["ms"])
    summary = {
        "schema": 1,
        "exe": str(exe),
        "samples": len(values),
        "p50_ms": percentile(values, 0.50),
        "p95_ms": percentile(values, 0.95),
        "max_ms": max(values) if values else 0.0,
        "by_action": {
            action: {
                "count": len(rows),
                "p50_ms": percentile(rows, 0.50),
                "p95_ms": percentile(rows, 0.95),
                "max_ms": max(rows),
            }
            for action, rows in sorted(actions.items())
        },
        "trace_batches": len(collector.bodies),
        "stdout_tail": stdout[-2000:],
    }
    text = json.dumps(summary, ensure_ascii=False, indent=2)
    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(text, encoding="utf-8")
    print(text)
    return 0 if values else 1


if __name__ == "__main__":
    raise SystemExit(main())
