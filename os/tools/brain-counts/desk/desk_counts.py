#!/usr/bin/env python3
"""Does the world tell of the desk what the eyes' own topics tell? Counts from the lamp's journal, for #13399. No picture, no name, no time of day.

    sudo python3 desk_counts.py --since "2027-01-01 03:10"        on the lamp; reads only
    python3 desk_counts.py --test

While pai-seen has both ways side by side, it writes a line only where they're APART. So its silence counts only for a sitting whose end reached it. One time counts if
- pai-eyes wrote "sitter's face lost: ... rising", and within 8 s pai-seen "the sitting's timers wiped at once (stood_up)",
- none of the three programs began anew since the time before (or since the hours began) and until 10 s after it.
HELD: three such times at least, and neither of the two sentences about a difference anywhere in these hours.
A pai-seen without the two sentences in it compares nothing, and its silence would look like a proof: then this stops. Where the hours were another build's, give that one's file: --binary PATH.
"""
import argparse, json, pathlib, subprocess, sys  # noqa: E401

UNITS = ("pai-eyes", "pai-seen", "pai-world")
SEEN = "/opt/pai/seen/current/pai-seen"
SITTING, STOOD = "room/activity and the world differ in the sitting", "room/stood_up came, and the world didn't say so"
WIPED = "the sitting's timers wiped at once (stood_up)"
BEHIND, AFTER, ENOUGH = 8_000_000, 10_000_000, 3


def rows_of(lines):
    """(when, unit, start's id, text) of each journal line of the three."""
    rows = []
    for line in lines:
        one = json.loads(line)
        text = one.get("MESSAGE")
        if isinstance(text, list):
            text = bytes(text).decode(errors="replace")
        # systemd's own lines of a program ("Started ...") tell of a new start even where the program itself writes nothing
        unit, start = (one.get("UNIT"), one.get("INVOCATION_ID")) if one.get("UNIT") else (one.get("_SYSTEMD_UNIT"), one.get("_SYSTEMD_INVOCATION_ID"))
        unit = (unit or "").removesuffix(".service")
        if unit in UNITS and text and start:
            rows.append((int(one["__REALTIME_TIMESTAMP"]), unit, start, text))
    return sorted(rows, key=lambda row: row[0])


def counts(rows):
    did = dict.fromkeys(("rose", "reached", "began", "counts", "sitting", "stood", "alone"), 0)
    rose, reached, began, run = [], [], [], {}
    for at, unit, start, text in rows:
        if run.setdefault(unit, start) != start:
            run[unit] = start
            began.append(at)
        if unit == "pai-eyes" and "sitter's face lost" in text and text.rstrip().endswith(": rising"):
            rose.append(at)
        elif unit == "pai-seen" and WIPED in text:
            reached.append(at)
        elif unit == "pai-seen" and SITTING in text:
            did["sitting"] += 1
        elif unit == "pai-seen" and STOOD in text:
            did["stood"] += 1
    did["rose"], did["reached"], did["began"] = len(rose), len(reached), len(began)
    before = rows[0][0] if rows else 0
    last = rows[-1][0] if rows else 0
    for at in reached:
        if not any(0 <= at - up <= BEHIND for up in rose):
            did["alone"] += 1
        elif last >= at + AFTER and not any(before < new <= at + AFTER for new in began):
            did["counts"] += 1
        before = at
    return did


def show(did):
    print(f"- pai-eyes, somebody rose from the desk: {did['rose']}")
    print(f"- pai-seen, the timers wiped at once (stood_up): {did['reached']}, {did['alone']} of them without such a line of pai-eyes' before it")
    print(f"- one of the three programs began anew: {did['began']}")
    print(f"- differ in the sitting: {did['sitting']}")
    print(f"- stood_up came, and the world didn't say so: {did['stood']}")
    print(f"- **times that count: {did['counts']}**")
    apart = did["sitting"] + did["stood"]
    print("NOT HELD: the two are apart" if apart else "HELD" if did["counts"] >= ENOUGH else "TOO FEW to say: the row stays out")


def test():
    s = 1_000_000
    up = lambda at: [(at * s, "pai-eyes", "e", "pai-eyes: sitter's face lost: over its last 8 looks it rose 0.90 of its height (standing up needs 0.50): rising"),  # noqa: E731
                     (at * s + 2 * s, "pai-seen", "s", f"pai-seen: {WIPED}")]
    world = lambda at, run="w": [(at * s, "pai-world", run, "pai-world: x")]  # noqa: E731
    day = world(0) + up(100) + up(200) + up(300) + world(400)
    assert counts(day)["counts"] == 3 and counts(day)["sitting"] == counts(day)["stood"] == 0
    assert counts(sorted(day + world(250, "w2") + []))["counts"] < 3, "begun anew within one"
    turned = (150 * s, "pai-eyes", "e", "pai-eyes: sitter's face lost: over its last 8 looks (standing up needs 0.50): not standing up")
    assert counts(sorted(day + [turned]))["rose"] == 3
    assert counts([one for one in day if one[1] != "pai-eyes"])["counts"] == 0, "the eyes' own line is needed"
    assert counts([one for one in day if one[1] != "pai-seen"])["counts"] == 0, "it never reached pai-seen"
    assert counts(day[:-1])["counts"] == 2, "the hours end before the last one's ten seconds"
    for said, what in ((SITTING, "sitting"), (STOOD, "stood")):
        assert counts(sorted(day + [(210 * s, "pai-seen", "s", "pai-seen: " + said)]))[what] == 1
    line = json.dumps({"__REALTIME_TIMESTAMP": "5", "_SYSTEMD_UNIT": "pai-seen.service", "_SYSTEMD_INVOCATION_ID": "s", "MESSAGE": list(WIPED.encode())})
    assert rows_of([line, json.dumps({"__REALTIME_TIMESTAMP": "4", "_SYSTEMD_UNIT": "init.scope", "MESSAGE": "x"})]) == [(5, "pai-seen", "s", WIPED)]
    began = json.dumps({"__REALTIME_TIMESTAMP": "6", "_SYSTEMD_UNIT": "init.scope", "UNIT": "pai-world.service", "INVOCATION_ID": "w2", "MESSAGE": "Started pai-world.service."})
    assert rows_of([began]) == [(6, "pai-world", "w2", "Started pai-world.service.")]
    print("ok")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--since")
    ask.add_argument("--until")
    ask.add_argument("--binary", default=SEEN, help="the pai-seen that ran in these hours")
    ask.add_argument("--test", action="store_true")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.since:
        ask.error("--since is needed: when the train with both ways side by side began to run")
    built = pathlib.Path(args.binary).read_bytes()
    if not all(said.encode() in built for said in (SITTING, STOOD)):
        sys.exit("STOPPED: this pai-seen compares nothing, so its silence says nothing. Give --binary the one that ran in these hours.")
    command = ["journalctl", "--no-pager", "-o", "json", "--since", args.since]
    command += ["--until", args.until] if args.until else []
    for unit in UNITS:
        command += ["-u", unit]
    read = subprocess.run(command, capture_output=True, text=True, check=True)
    rows = rows_of(read.stdout.splitlines())
    if missing := set(UNITS) - {unit for _, unit, _, _ in rows}:
        sys.exit(f"STOPPED: no line of {', '.join(sorted(missing))} in these hours. Is it run with sudo, and does --since go back to the last start?")
    show(counts(rows))


main()
