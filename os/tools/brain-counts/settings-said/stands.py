#!/usr/bin/env python3
"""A day among people: what the lamp said it had set, did it stand? And did anything of it change with no act of anybody's beside it?

    stands.py --try
    stands.py DAY.jsonl[.gz] [MORE …]      # no model; prints clocks, names of settings and their values, no word anybody said

`settings24` asks it of a list. This asks it of whoever was at the lamp. It reads the bus: `act/progress` says a setting is done, was this and is that; the setting's own topic, by the program that keeps it, says how
it is (`speaker/volume`, `setup/voice`, `consent/state`, `reports/state`). It can't say whether somebody asked and nothing was called: that is `promised.py`'s. The light is left out, as it changes by itself.

- stands: the setting's own topic has the new value, at the latest 3 s behind the end of the act
- by itself: its topic took another value and no act on that setting ended within 5 s of it. A touch, the app or the night may have done that, so each is told with its clock, for a person to look at
- refused: an act of the kind `setting` that failed or was stopped, by `act/progress` too, with its code (`robot/outcome` is an old name that nobody writes)

Bars, fixed on 29 December before any day was read: all but one in twenty stand; none by itself that nobody can name a cause for. Under ten acts it is only shown. A topic that isn't in the record is told, and its
acts count as not known, never as right."""
import argparse
import bisect
import datetime
import gzip
import json
import tempfile

KEPT = {
    "your volume": ("speaker/volume", lambda b: b.get("volume")),
    "how fast you speak": ("setup/voice", lambda b: b.get("speed")),
    "the voice you speak in": ("setup/voice", lambda b: b.get("voice")),
    "your looking at the people here": ("consent/state", lambda b: None if "allowed" not in (b.get("seen_activity") or {}) else "on" if b["seen_activity"]["allowed"] else "off"),
    "your health and crash reports to Autonomous": ("reports/state", lambda b: None if "share" not in b else "on" if b["share"] else "off"),
}
WITHIN, BESIDE = 3_000, 5_000


def rows_of(paths):
    """`(ms, topic, body)` of each line, by the clock."""
    out = []
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not line.strip():
                    continue
                one = json.loads(line)
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic is None or at is None:
                    raise SystemExit(f"A line without its topic or its clock, with the keys {sorted(one)}: nothing is counted.")
                if isinstance(body, dict):
                    out.append((at / 1000 if at > 1e14 else at, topic, body))
    return sorted(out, key=lambda one: one[0])


def count(paths):
    rows = rows_of(paths)
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, datetime.timezone(datetime.timedelta(hours=7))).strftime("%H:%M:%S")
    there = {topic for _, topic, _ in rows}
    print(f"{len(rows)} lines, " + (f"{clock(rows[0][0])} to {clock(rows[-1][0])}" if rows else "none"))
    for topic in sorted({"act/progress"} | {topic for topic, _ in KEPT.values()}):
        if topic not in there:
            print(f"NOT IN THE RECORD: {topic}")
    if "act/progress" not in there:
        raise SystemExit("Without act/progress nothing can be counted.")
    is_so = {thing: [(ms, value(body)) for ms, topic, body in rows if topic == its and value(body) is not None] for thing, (its, value) in KEPT.items()}
    acts, seen = [], set()
    for ms, topic, body in rows:
        if topic == "act/progress" and body.get("status") == "done":
            for change in body.get("changes") or []:
                key = (body.get("id"), change.get("thing"))
                if change.get("thing") in KEPT and change.get("was") != change.get("now") and key not in seen:
                    seen.add(key)
                    acts.append((ms, change["thing"], change.get("was"), change.get("now")))
    tally = {"stands": 0, "doesn't": 0, "not known": 0}
    for ms, thing, was, now in acts:
        its = is_so[thing]
        at = bisect.bisect_right(its, ms + WITHIN, key=lambda one: one[0]) - 1
        word = "not known" if at < 0 else "stands" if str(its[at][1]) == str(now) else "doesn't"
        tally[word] += 1
        if word != "stands":
            print(f"{word:9} {clock(ms)} {thing}: {was} -> {now}, and its own topic says {its[at][1] if at >= 0 else 'nothing'}")
    alone = 0
    for thing, its in is_so.items():
        ends = [ms for ms, of, *_ in acts if of == thing]
        for (_, was), (ms, now) in zip(its, its[1:]):
            if was != now and not any(abs(ms - end) <= BESIDE for end in ends):
                alone += 1
                print(f"by itself {clock(ms)} {thing}: {was} -> {now}")
    refused = [(ms, body) for ms, topic, body in rows if topic == "act/progress" and body.get("kind") == "setting" and body.get("status") in ("failed", "stopped")]
    for ms, body in refused:
        print(f"refused   {clock(ms)} {body.get('what')}, {body.get('status')} {body.get('why') or ''}")
    print("\n" + " · ".join(f"{word} {many}" for word, many in tally.items()) + f" · of {len(acts)} settings changed by an act · by itself {alone} · refused {len(refused)}")
    if len(acts) < 10:
        print("Under ten: only shown.")
    return tally, alone, len(refused)


def try_out():
    line = lambda ms, topic, body: json.dumps({"t": topic, "at": ms, "b": body}) + "\n"
    act = lambda ms, name, thing, was, now: line(ms, "act/progress", {"id": name, "status": "done", "changes": [{"thing": thing, "was": was, "now": now}]})
    base, volume, pace = 1_767_000_000_000, "your volume", "how fast you speak"
    text = [line(base, "speaker/volume", {"volume": 60}), line(base, "setup/voice", {"speed": "normal", "voice": "Piper"}),
            act(base + 10_000, "a-1", volume, 60, 70), line(base + 10_200, "speaker/volume", {"volume": 70}), act(base + 10_400, "a-1", volume, 60, 70),
            act(base + 20_000, "a-2", pace, "normal", "slow"),
            line(base + 40_000, "speaker/volume", {"volume": 30}),
            act(base + 50_000, "a-3", "your looking at the people here", "on", "off"),
            act(base + 60_000, "a-4", volume, 30, 30),
            line(base + 70_000, "act/progress", {"id": "a-5", "kind": "setting", "what": "speech_speed", "status": "failed", "why": "not_there"}), line(base + 71_000, "act/progress", {"id": "a-6", "kind": "move", "what": "nod", "status": "stopped"})]
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("".join(reversed(text)))
        file.flush()
        assert count([file.name]) == ({"stands": 1, "doesn't": 1, "not known": 1}, 1, 1)
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", dest="tries", action="store_true")
    parser.add_argument("days", nargs="*")
    args = parser.parse_args()
    if not args.tries and not args.days:
        parser.error("which day?")
    try_out() if args.tries else count(args.days)
