"""Exercise installed artifacts using isolated local displays and disposable profiles."""

import argparse
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binary", type=Path)
parser.add_argument("adapter", type=Path)
parser.add_argument("fixtures", type=Path)
parser.add_argument("cases", nargs="*")
args = parser.parse_args()
desktop = here / "scenarios.py"
available = re.findall(r"^def case_(\w+)\(", desktop.read_text(), re.M)
cases = args.cases or available
if not __debug__ or len(available) < 41 or not set(cases) <= set(available):
    parser.error("Unknown cases, missing scenarios or assertions disabled")
paths = [args.adapter.resolve(strict=True), args.fixtures.resolve(strict=True)]
subprocess.run([sys.executable, here / "vectors.py", *paths], check=True)
env = {**os.environ, "OMP_THREAD_LIMIT": "1", "WINIT_UNIX_BACKEND": "x11"}
for var in (
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XAUTHORITY",
    "WAYLAND_SOCKET",
    "DBUS_SESSION_BUS_ADDRESS",
):
    env.pop(var, None)
failed = []
for name in cases:
    print("Testing", name, flush=True)
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="hf") as root:
        size = "1590x754" if name == "six" else "1010x754"
        command = [
            "timeout",
            "--kill-after=5",
            "75",
            "xvfb-run",
            "-a",
            "-n",
            "150",
            "-s",
            f"-screen 0 {size}x24 -nolisten tcp",
            sys.executable,
            desktop,
            args.binary.resolve(strict=True),
            name,
            root,
            *paths,
        ]
        if subprocess.run(command, env={**env, "HOME": root}).returncode:
            failed.append(name)
print(f"Passed {len(cases) - len(failed)} of {len(cases)} desktop scenarios")
if failed:
    sys.exit("Failed scenarios: " + ", ".join(failed))
