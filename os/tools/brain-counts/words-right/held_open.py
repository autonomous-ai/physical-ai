"""What holds a line open once the last word has been played? (#13080, row 2: four answers of 144 waited 3.2 to 6.5 s for their line to be over)

  held_open.py LIST ... [--over 2.0]     folders of played lists: cases.jsonl[.gz], and bus.jsonl[.gz] beside it where that is kept

From the player's end of a line to the moment `hearing/turn` says that it ended, each piece of time goes to one of these:
  sounds     somebody or something is heard as speech: the ear says `speaking`, `resumed` or `goes_on`
  middle     they pause, and the mind has said of this pause that they are in the middle of it (`call/pause`, `no`)
  asked      they pause, and the mind says that it is being asked
  silence    they pause, and nobody has said anything of it yet
`call/pause` missing from a record is said and not taken for silence. No word is printed.
"""
import base64, collections, gzip, json, os, statistics, sys

from words_right import cases, lists

TOPICS = ("hearing/turn", "hearing/line", "call/pause")
WHYS = ("sounds", "middle", "asked", "silence")


def bus_of(folder):
    """The three topics of the whole record, by the lamp's clock; none where it isn't kept."""
    name = next((n for n in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(folder, n))), None)
    if name is None:
        return []
    rows = []
    with (gzip.open if name.endswith("gz") else open)(os.path.join(folder, name), "rt") as stream:
        for text in stream:
            if not any(topic in text for topic in TOPICS):
                continue
            try:
                row = json.loads(text)
            except ValueError:
                continue
            head = row.get("header") or {}
            topic, body, at = head.get("topic", row.get("t")), row.get("payload", row.get("b")), head.get("at_unix_ms", row.get("at", row.get("at_unix_ms")))
            if topic in TOPICS and body is None and row.get("payload_b64"):
                try:
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                except ValueError:
                    continue
            if topic in TOPICS and isinstance(body, dict) and at is not None:
                rows.append({"at": at, "t": topic, "b": body})
    return rows


def key(event):
    b = event["b"]
    return event["t"], b.get("line"), b.get("state"), b.get("since_us"), b.get("until_us"), b.get("final"), b.get("words")


def together(events, bus):
    """The case's events, and the record's by the player's clock: how far the two are apart is known by what stands in both."""
    seen = {}
    for event in events:
        seen.setdefault(key(event), event["at"])
    apart = [seen[key(row)] - row["at"] for row in bus if key(row) in seen]
    if not apart:
        return events
    off = statistics.median(apart)
    return events + [{**row, "at": row["at"] + off} for row in bus]


def held(events, line, end):
    """How long after `end` the line was over, and what held it, in ms. None where its end isn't in the record."""
    of = sorted((e for e in events if e["b"].get("line") == line and e["t"] in ("hearing/turn", "call/pause")), key=lambda e: e["at"])
    over = next((e["at"] for e in of if e["t"] == "hearing/turn" and e["b"].get("state") == "ended"), None)
    if over is None:
        return None
    parts, why, at, pause, said = collections.Counter(), "sounds", end, None, {}
    for e in of:
        b, now = e["b"], e["at"]
        if now > over:
            break
        if now > at:
            parts[why] += now - at
            at = now
        if e["t"] == "call/pause":
            said[b.get("until_us")] = b.get("finished")
        elif b.get("state") == "pausing":
            pause = b.get("since_us")
        else:
            pause = None
        why = "sounds" if pause is None else {"no": "middle", "asked": "asked"}.get(said.get(pause), "silence")
    return over - end, parts


def main(arguments):
    least = float(arguments[arguments.index("--over") + 1]) if "--over" in arguments else 2.0
    paths = [a for k, a in enumerate(arguments) if a != "--over" and (k == 0 or arguments[k - 1] != "--over")]
    rows, without, unheard = [], [], 0
    for name, file in sorted(set(lists(paths))):
        bus = bus_of(os.path.dirname(file))
        asks = any(row["t"] == "call/pause" for row in bus)
        for case in cases(file):
            events = [e for e in case.get("events", []) if e.get("t") in TOPICS and isinstance(e.get("b"), dict)]
            asks |= any(e["t"] == "call/pause" for e in events)
            said = [s for s in case["said"] if s.get("from") and s.get("to")]
            near = [row for row in bus if not said or said[0]["from"] - 120_000 < row["at"] < said[-1]["to"] + 180_000]
            events = together(events, near)
            for k, s in enumerate(said):
                upto = said[k + 1]["from"] if k + 1 < len(said) else s["to"] + 6_000
                turns = [e for e in events if e["t"] == "hearing/turn"]
                old = {e["b"].get("line") for e in turns if e["at"] < s["from"] - 300}
                mine = list(dict.fromkeys(e["b"].get("line") for e in sorted(turns, key=lambda e: e["at"]) if s["from"] - 300 <= e["at"] < min(upto, s["to"]) and e["b"].get("line") not in old))
                if not mine:
                    unheard += 1
                    continue
                # Heard in pieces, it is the last piece that ends it.
                if (went := held(events, mine[-1], s["to"])) is not None:
                    rows.append((name, str(case.get("id")), k + 1, len(mine), *went))
        if not asks:
            without.append(name)
    if not rows:
        raise SystemExit("no line with its end in these records: it proves nothing")
    took = sorted(row[4] for row in rows)
    print(f"{len(rows)} played lines with their end, {unheard} with none; over after the last word: the middle {statistics.median(took) / 1000:.2f} s, nine in ten {took[-(-9 * len(took) // 10) - 1] / 1000:.2f} s")
    if without:
        print("no call/pause in the record of:", ", ".join(without), "- there `silence` may be anything")
    print("\n| | lines | " + " | ".join(WHYS) + " |\n|---|---:|" + "---:|" * len(WHYS))
    late = [row for row in rows if row[4] >= least * 1000]
    for label, some in (("all, mean s", rows), (f"over after {least:g} s and more, mean s", late)):
        if some:
            print(f"| {label} | {len(some)} | " + " | ".join(f"{sum(row[5][why] for row in some) / len(some) / 1000:.2f}" for why in WHYS) + " |")
    print(f"| the largest part, of the late ones | {len(late)} | " + " | ".join(str(sum(max(WHYS, key=lambda one: row[5][one]) == why for row in late)) for why in WHYS) + " |")
    print("\n| late | over after, s | pieces | " + " | ".join(WHYS) + " |\n|---|---:|---:|" + "---:|" * len(WHYS))
    for row in sorted(late, key=lambda row: -row[4]):
        print(f"| {row[0]} {row[1]} ({row[2]}) | {row[4] / 1000:.1f} | {row[3]} | " + " | ".join(f"{row[5][why] / 1000:.1f}" for why in WHYS) + " |")


if __name__ == "__main__":
    main(sys.argv[1:])
