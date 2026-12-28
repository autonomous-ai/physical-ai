#!/usr/bin/env python3
"""Lines with words of which the lamp's own ear says "more likely a noise than a person": how many, where do they go, and is a real person among them?

    python3 -B -I nobody_spoke.py [--from HH:MM] [--to HH:MM] RUN...   |   nobody_spoke.py --try

RUN: a folder with a file a topic, bus.jsonl[.gz] or day.*.jsonl[.gz], or such a file; {"t", "at", "b"} a line, or `pai-bus record`'s own. It wants hearing/line,
call/verdict, world/state. No model, no sound; it prints counts and clocks, and no word of anybody's.

A line says how sure the sound model is that a person spoke in it (`person_sure`, 0 to 100). Under 50 a noise is likelier; `pai-mind` tells its judge so
(`for_me.rs`, `noise_likelier`). The world takes each line with words as somebody speaking, whatever that number is.

What decides, written before any run:
  - worth building: at least 1 in 10 of an empty hour's lines with words are such, or 5 an hour, and the world said "somebody spoke" for them
  - harmless: of the lines that were for the lamp by its name, at most 1 in 50 are such. More, and the number says "nobody" of people."""
import argparse, base64, collections, datetime, glob, gzip, json, os, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict", "world/state")


def rows(names):
    files = []
    for name in names:
        files += sorted(glob.glob(os.path.join(name, "**", "*.jsonl*"), recursive=True)) if os.path.isdir(name) else [name]
    for name in files:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            for text in file:
                if not any(topic in text[:600] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic in TOPICS:
                        body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                        if isinstance(body, dict):
                            yield at, topic, body
                except (ValueError, KeyError, TypeError):
                    continue


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def count(all_rows, say=print):
    last, verdict, spoke, begun, ended = {}, {}, [], None, None
    for at, topic, body in sorted(all_rows, key=lambda row: row[0]):
        begun, ended = begun or at, at
        if topic == "hearing/line" and body.get("line"):
            was = last.get(body["line"], {})
            sure = body.get("person_sure", was.get("sure"))
            words = body.get("words") if body.get("words") is not None else was.get("words")
            last[body["line"]] = {"at": at, "sure": sure, "words": words, "final": body.get("final") or was.get("final")}
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            verdict[body["line"]] = body.get("called") or {}
        elif topic == "world/state":
            ago = (body.get("heard") or {}).get("spoke_ms_ago")
            if ago is not None:
                spoke.append((at, at - ago))
    hours = (ended - begun) / 3.6e6 if begun else 0
    worded = {name: one for name, one in last.items() if one["words"] and one["final"]}
    known = {name: one for name, one in worded.items() if one["sure"] is not None}
    noise = {name: one for name, one in known.items() if one["sure"] < 50}
    if not worded:
        say("no line with words in it"); return None
    say(f"from {clock(begun)} to {clock(ended)}, {hours:.1f} h: {len(worded)} lines with words, how sure of a person is known of {len(known)}")
    tens = collections.Counter(min(9, one["sure"] // 10) for one in known.values())
    say("- how sure, in tens: " + ", ".join(f"{ten * 10}: {tens[ten]}" for ten in range(10)))
    say(f"- a noise is likelier: {len(noise)} ({len(noise) * 100 / max(1, len(known)):.0f} of 100), {len(noise) / max(hours, 1e-9):.1f} an hour; one word {sum(len(one['words'].split()) == 1 for one in noise.values())}")
    told = sum(any(abs(when - one["at"]) < 2500 and at >= one["at"] - 200 for at, when in spoke) for one in noise.values()) if spoke else None
    say(f"- the world said somebody spoke within 2.5 s of it: {told if spoke else 'no world/state in it'} of {len(noise)}")
    out = {}
    for name, some in (("by its name", lambda called: called.get("open") and called.get("why") == "name"), ("for the lamp, any way", lambda called: called.get("open"))):
        those = [line for line in known if some(verdict.get(line, {}))]
        wrong = [line for line in those if line in noise]
        out[name] = (len(wrong), len(those))
        say(f"- lines {name}: {len(those)}, of them a noise likelier: {len(wrong)}" + (": " + ", ".join(clock(noise[line]["at"]) + f" ({noise[line]['sure']})" for line in wrong[:8]) if wrong else ""))
    say("- why it took a line for itself: " + ", ".join(f"{why} {n}" for why, n in collections.Counter(str(called.get("why")) for line, called in verdict.items() if called.get("open") and line in known).most_common()))
    return len(worded), len(noise), told, out


def trying():
    t0, day = 1_798_300_000_000, []
    for n, (sure, words, called) in enumerate(((97, "a b", {"open": True, "why": "name"}), (8, "Okay.", {"open": False}), (12, "Right.", {"open": True, "why": "for_me"}), (5, None, {}), (None, "x", {}))):
        at = t0 + n * 60_000
        line = {"line": f"l{n}", "final": True} | ({"person_sure": sure} if sure is not None else {}) | ({"words": words} if words else {})
        day += [(at, "hearing/line", line), (at + 100, "call/verdict", {"line": f"l{n}", "settled": True, "called": called}), (at + 1000, "world/state", {"heard": {"spoke_ms_ago": 1000 if words else 61_000}})]
    assert count(day, lambda *_: None) == (4, 2, 2, {"by its name": (0, 1), "for the lamp, any way": (1, 2)})
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="*"); ask.add_argument("--from", dest="since"); ask.add_argument("--to", dest="until"); ask.add_argument("--try", dest="trying", action="store_true")
    given = ask.parse_args()
    if given.trying:
        trying(); sys.exit()
    def within(at):
        now, a, b = clock(at)[:5], given.since or "00:00", given.until or "24:00"
        return a <= now < b if a <= b else now >= a or now < b
    count(row for row in rows(given.runs) if within(row[0]))
