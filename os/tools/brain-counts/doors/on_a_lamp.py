"""How long Python takes to start on a robot's own board, and what an agent's script finds there.

    python3 on_a_lamp.py [FOLDER with pai/ and websockets/] [--runs 10]

It opens nothing of the robot: no bus, no socket, no part of it. It starts Python and imports, and writes only compiled files,
in a folder of its own that it takes away. Without FOLDER it times what the robot itself has."""

import argparse
import os
import pathlib
import platform
import statistics
import subprocess
import sys
import tempfile
import time

ON_IT = "/usr/local/lib/pai/sdk-python"  # pai_tasks::skill_task::SDK_PYTHONPATH


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder", nargs="?")
    p.add_argument("--runs", type=int, default=10)
    args = p.parse_args()
    here = pathlib.Path(ON_IT)
    print(f"{platform.machine()}, {os.cpu_count()} processors, load {os.getloadavg()[0]:.1f}, {sys.executable} {platform.python_version()}")
    print(f"{ON_IT}:", ", ".join(sorted(f.name for f in here.iterdir())) if here.is_dir() else "not there")
    ways = {"Python alone": (None, "pass")}
    for name, folder in (("lampos", here), ("pai", here), ("pai", pathlib.Path(args.folder) if args.folder else None)):
        if folder is not None and (folder / name).is_dir():
            ways[f"import {name}"] = (str(folder.resolve()), f"import {name}")
    with tempfile.TemporaryDirectory(prefix="on-a-lamp-") as kept:
        times = {}

        def once(way, keep):
            folder, code = ways[way]
            env = {k: v for k, v in os.environ.items() if not k.startswith("PYTHON")}
            if folder:
                env["PYTHONPATH"] = folder
            env.update({"PYTHONPYCACHEPREFIX": kept} if keep else {"PYTHONDONTWRITEBYTECODE": "1"})
            began = time.perf_counter()
            subprocess.run([sys.executable, "-c", code], env=env, check=True, capture_output=True, text=True)
            return (time.perf_counter() - began) * 1000

        for way in list(ways):  # the first writes the compiled files, and reads all from the disk
            try:
                times[way, "first"] = [once(way, False)]
                once(way, True)
            except subprocess.CalledProcessError as no:
                print(f"{way}: this Python can't: {no.stderr.strip().splitlines()[-1]}")
                del ways[way]
        for _ in range(args.runs):  # by turns, so that a busy moment meets them all
            for way in ways:
                for keep in (False, True):
                    times.setdefault((way, keep), []).append(once(way, keep))
    print(f"\nms from start to end, middle of {args.runs} (least to most)\n")
    print("| | The first time | No compiled copy, as now | Compiled copy kept |\n|---|---:|---:|---:|")
    for way in ways:
        cells = [f"{statistics.median(t):.0f} ({min(t):.0f} to {max(t):.0f})" for t in (times[way, False], times[way, True])]
        print(f"| {way} | {times[way, 'first'][0]:.0f} | {cells[0]} | {cells[1]} |")
    print(f"\nLoad at the end {os.getloadavg()[0]:.1f}")


main()
