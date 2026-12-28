#!/usr/bin/env python3
"""Does it hold for 48 hours? What each program of the lamp takes, hour by hour, and which began anew.

On the lamp, once an hour, nothing but reading (LOOK below), each time added to the same file:

    lasts.py --look                     prints that command
    lasts.py HOURS.txt                  the table

Prints names of programs, numbers and times alone. The file itself may hold more, in the lines that begin with `j`: what a program wrote
last before it fell. It stays on the Mac it is on.
"""
import argparse
import re
import statistics
import sys
import time

LOOK = (
    "{ echo \"== $(date +%s) $(cut -d. -f1 /proc/uptime)\"; "
    "ps -eo pid,rss,nlwp,etimes,unit:60 --no-headers | grep ' pai-'; "
    "systemctl show 'pai-*.service' --state=active -p Id,NRestarts | grep . | paste -sd ' \\n' | sed 's/^/n /'; "
    "grep -E '^Mem(Total|Available)' /proc/meminfo; "
    "df -Pk / /run | tail -n +2 | sed 's/^/d /'; "
    # What systemd says of a fall, and the last forty lines of the one that fell: a journal in memory is gone with the lamp's next start.
    "F=$(journalctl -q --no-pager -o short-unix --since -61min _PID=1 | "
    "grep -E ' pai-[a-z0-9-]+[.]service: (Main process exited|Scheduled restart job)'); "
    "printf '%s\\n' \"$F\" | grep . | sed 's/^/f /'; "
    "for u in $(printf '%s\\n' \"$F\" | grep -oE 'pai-[a-z0-9-]+[.]service' | sort -u); do "
    "journalctl -q --no-pager -o short-unix --since -61min -u $u | grep -B 40 'Main process exited' | sed 's/^/j /'; done; }"
)


def read(text):
    """The looks, oldest first: `{at, up, units: {name: {mb, threads, began}}, again, mem, disks}`."""
    looks = []
    for line in text.splitlines():
        if line.startswith("== "):
            at, up = line.split()[1:3]
            looks.append({"at": int(at), "up": int(up), "units": {}, "again": {}, "mem": {}, "disks": {}, "ends": set()})
            continue
        if not looks:
            continue
        look = looks[-1]
        if m := re.match(r"\s*(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(pai-\S+)\s*$", line):
            _, rss, threads, age, unit = m.groups()
            # One that is started for each job, an act's run for instance, isn't there for long: no row for it.
            if "@" in unit:
                continue
            # A unit of several processes counts as one, as old as its oldest.
            one = look["units"].setdefault(unit, {"mb": 0.0, "threads": 0, "began": look["at"]})
            one["mb"] += int(rss) / 1024
            one["threads"] += int(threads)
            one["began"] = min(one["began"], look["at"] - int(age))
        elif line.startswith("n "):
            said = dict(re.findall(r"(\w+)=(\S+)", line))
            if said.get("Id") and said.get("NRestarts", "").isdigit():
                look["again"][said["Id"]] = int(said["NRestarts"])
        elif m := re.match(r"Mem(\w+):\s+(\d+) kB", line):
            look["mem"][m.group(1)] = int(m.group(2)) / 1024
        elif m := re.match(r"f (\d+)[.\d]* .*?(pai-[a-z0-9-]+)[.]service: (Main process exited, (.*)|Scheduled restart job)", line):
            look["ends"].add((int(m.group(1)), m.group(2), m.group(4) or "started again by systemd"))
        elif line.startswith("d "):
            part = line.split()
            look["disks"][part[-1]] = int(part[4]) / 1024
    return sorted(looks, key=lambda look: look["at"])


def slope(points):
    """By how much a value grows in an hour: the middle of all pairs, so one odd look moves nothing."""
    pairs = [(b - a) * 3600 / (t - s) for i, (s, a) in enumerate(points) for t, b in points[i + 1:] if t > s]
    return statistics.median(pairs) if pairs else None


def same_run(began, other):
    """`ps` gives whole seconds, and so does the clock."""
    return abs(began - other) <= 3


def runs(looks, unit):
    """Each run of a unit: when it began, and what it took at each look."""
    out = []
    for look in looks:
        one = look["units"].get(unit)
        if one is None:
            continue
        if not out or not same_run(out[-1]["began"], one["began"]):
            out.append({"began": one["began"], "mb": [], "threads": []})
        out[-1]["mb"].append((look["at"], one["mb"]))
        out[-1]["threads"].append((look["at"], one["threads"]))
    return out


def table(looks):
    rows = []
    for unit in sorted({unit for look in looks for unit in look["units"]}):
        of = runs(looks, unit)
        last = of[-1]
        fell = [look["again"][unit] for look in looks if unit in look["again"]]
        rows.append({
            "unit": unit,
            "mb": last["mb"][-1][1],
            "grows": slope(last["mb"]),
            "threads": slope(last["threads"]),
            "looks": len(last["mb"]),
            "began": len(of) - 1,
            # systemd counts what it started again by itself; an install or a person's start sets it to nothing.
            "fell": sum(max(0, b - a) for a, b in zip(fell, fell[1:])),
        })
    return sorted(rows, key=lambda row: -(row["grows"] or 0))


def show(looks, out=print):
    if len(looks) < 2:
        return out("Two looks at least, please, an hour apart.")
    hours = (looks[-1]["at"] - looks[0]["at"]) / 3600
    widest = max(b["at"] - a["at"] for a, b in zip(looks, looks[1:])) / 3600
    ups = [look["at"] - look["up"] for look in looks]
    out(f"{len(looks)} looks over {hours:.1f} h, the widest gap {widest:.1f} h, "
        f"the lamp itself began anew {sum(not same_run(a, b) for a, b in zip(ups, ups[1:]))} times")
    out(f"{'program':<28}{'MB now':>8}{'MB/h':>8}{'in 48 h':>9}{'threads/h':>11}{'looks':>7}{'anew':>6}{'fell':>6}")
    for row in table(looks):
        grows, threads = row["grows"], row["threads"]
        told = ("-", "-") if grows is None else (f"{grows:+.2f}", f"{grows * 48:+.0f}")
        many = "-" if threads is None else f"{threads:+.2f}"
        out(f"{row['unit'].removesuffix('.service'):<28}{row['mb']:>8.1f}{told[0]:>8}{told[1]:>9}{many:>11}"
            f"{row['looks']:>7}{row['began']:>6}{row['fell']:>6}")
    # Two looks may both tell of one fall.
    for at, unit, how in sorted({end for look in looks for end in look["ends"]}):
        out(f"{time.strftime('%d %b %H:%M:%S', time.localtime(at))} {unit}: {how}")
    left = {"free memory": [(l["at"], l["mem"]["Available"]) for l in looks if "Available" in l["mem"]]}
    for disk in sorted({disk for look in looks for disk in look["disks"]}):
        left[f"free on {disk}"] = [(l["at"], l["disks"][disk]) for l in looks if disk in l["disks"]]
    for name, points in left.items():
        change = slope(points)
        if change is None:
            continue
        ends = f", gone in {points[-1][1] / -change / 24:.0f} days" if change < 0 else ""
        out(f"{name}: {points[-1][1]:.0f} MB, {change:+.1f} an hour{ends}")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--look", action="store_true", help="print the command for the lamp")
    ask.add_argument("file", nargs="?")
    said = ask.parse_args()
    if said.look:
        return print(LOOK)
    if not said.file:
        ask.error("a file of looks, or --look")
    with open(said.file, encoding="utf-8", errors="replace") as looks:
        show(read(looks.read()))


if __name__ == "__main__":
    sys.exit(main())
