#!/usr/bin/env python3
import json
import os
import shutil
import subprocess
import sys

if sys.stdin.isatty():
    sys.exit(0)

raw = sys.stdin.read().strip()
if not raw:
    sys.exit(0)

try:
    data = json.loads(raw)
except Exception:
    sys.exit(0)

tool_input = data.get("tool_input") or {}
file_path = tool_input.get("file_path") or tool_input.get("path") or ""

if not file_path or not os.path.isfile(file_path):
    sys.exit(0)

ext = os.path.splitext(file_path)[1].lower()

if ext == ".py" and shutil.which("ruff"):
    subprocess.run(["ruff", "check", "--fix", "--quiet", file_path], capture_output=True)
    subprocess.run(["ruff", "format", "--quiet", file_path], capture_output=True)

elif ext in {".js", ".jsx", ".ts", ".tsx", ".json", ".css"}:
    local_prettier = os.path.join(os.getcwd(), "node_modules", ".bin", "prettier")
    prettier_bin = local_prettier if os.path.isfile(local_prettier) else shutil.which("prettier")
    if prettier_bin:
        subprocess.run([prettier_bin, "--write", "--log-level", "silent", file_path], capture_output=True)

sys.exit(0)
