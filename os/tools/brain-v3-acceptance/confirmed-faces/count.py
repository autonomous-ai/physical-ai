"""Compile with each checkout and compare detector boxes. See README.md."""
import ast
import csv
import json
import statistics
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path


HERE = Path(__file__).resolve().parent


def compile_readers(root, version, out):
    libraries = {}
    cmd = ["cargo", "build", "--locked", "--lib", "-p", "pai-eyes", "-p", "pai-world", "-p", "pai-msgs",
           "--message-format=json-render-diagnostics"]
    os_dir = root / "os"
    for line in subprocess.check_output(cmd, cwd=os_dir, text=True).splitlines():
        record = json.loads(line)
        if record["reason"] == "compiler-artifact":
            for file in record["filenames"]:
                if file.endswith(".rlib"):
                    libraries[record["target"]["name"]] = Path(file)
    for name, deps in [("bin", ["pai_eyes", "pai_world", "pai_msgs"]), ("boxes", ["pai_eyes"])]:
        cmd = ["rustc", "--edition", "2024", "-L", f"dependency={libraries['pai_eyes'].parent}/deps"]
        for dep in deps:
            cmd += ["--extern", f"{dep}={libraries[dep]}"]
        source = HERE / ("replay.rs" if name == "bin" else "boxes.rs")
        subprocess.run(cmd + [source, "-o", out / f"{version}.{name}"], cwd=os_dir, check=True)


def single_boxes():
    for i in range(480):
        t = 100_000_000 + i * 10_000_000
        x = .03 + .05 * (i % 11)
        width = (.03, .1, .27)[i % 3]
        score = (.61, .65, .74, .90)[(i // 3) % 4]
        yield f"{t-2_000_000}\n{t-1_000_000}\n{t} {x} .25 {x+width} {.25+width*1.25} {score}\n" \
              f"{t + (120_000 if width > .15 else 600_000)}\n{t+1_300_000}\n"


def trials(out, version):
    reader = out / f"{version}.bin"
    result = subprocess.check_output([reader], input="\n".join(single_boxes()), text=True).splitlines()
    print(version, "one-picture scenes, tracks, scenes with face_came", len(result),
          sum(int(r.split()[0]) for r in result), sum('[]' not in r for r in result))
    rows = [list(map(int, r.split())) for r in subprocess.check_output([reader, "make"], text=True).splitlines()]
    for interval in [40_000, 66_667]:
        made = [r for r in rows if r[0] == interval]
        print(version, interval, "us between frames, exactly one face_came", sum(r[3] == 1 for r in made), "/", len(made))
        for col, what in [(2, "face"), (4, "face_came"), (5, "modeled turn")]:
            times = [r[col] for r in made]
            print(f"  {what} mean {statistics.mean(times):.0f}, max {max(times)} us")


def replay(out, version, frames):
    said = subprocess.check_output([out / f"{version}.boxes"], input=frames, text=True)
    ids = defaultdict(list)
    for line in said.splitlines():
        stamp, *boxes = line.split()
        for i in range(0, len(boxes), 6):
            ids[boxes[i]].append(int(stamp))
    return ids


def compare(out, frames, night=False):
    before, after = [replay(out, version, frames) for version in ["before", "after"]]
    for version, ids in [("before", before), ("after", after)]:
        times = [t for track in ids.values() for t in track]
        print(version, len(times), "boxes,", len(ids), "tracks")
        if night:
            print("  01:00 to 05:59 local", sum(1 <= (t // 3_600_000_000 + 7) % 24 <= 5 for t in times))
    repeated = {k for k, values in before.items() if len(values) > 1}
    assert repeated == set(after)
    delays = [after[k][0] - before[k][0] for k in repeated]
    if delays:
        print("time to match, recorded cadence, median/max us", statistics.median(delays), max(delays))


def run(out, root, trace=None):
    for version in ["before", "after"]:
        trials(out, version)
    boxes = defaultdict(list)
    path = "os/docs/verification/still-face-lamp-4ace-20261014/faces.csv"
    lines = subprocess.check_output(["git", "show", "HEAD:" + path], cwd=root, text=True).splitlines()
    for t, *box in list(csv.reader(lines))[1:]:
        boxes[int(t)*1000].extend(box)
    print("October recording")
    compare(out, "".join(f"{t} {' '.join(b)}\n" for t, b in sorted(boxes.items())), night=True)
    if trace:
        print("Additional trace")
        data = Path(trace).read_text()
        if data.startswith("{"):
            raw = []
            for frame in map(json.loads, data.splitlines()):
                coords = [str(v) for face in frame.get("faces", []) for v in face[1:6]]
                raw.append(" ".join([str(frame["t"] * 1000), *coords]))
            data = "\n".join(raw) + "\n"
        compare(out, data)
        for version in ["before", "after"]:
            result = subprocess.check_output([out / f"{version}.bin"], input=data, text=True)
            print(version, "face-only face_came times (us)", ast.literal_eval(result.split(maxsplit=2)[2]))


if __name__ == "__main__":
    old, new, *other = sys.argv[1:]
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        for ref, tree in [("before", old), ("after", new)]:
            compile_readers(Path(tree), ref, folder)
        run(folder, Path(new), *other)
