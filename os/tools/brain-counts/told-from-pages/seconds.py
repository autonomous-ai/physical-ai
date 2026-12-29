#!/usr/bin/env python3
"""The answer with what it found is heard 6.9 s after the question in the middle, 8.6 at nine in ten, and in 39 of 48 within 8 s (bar 43; `t1229a-look48`, #13080). The search takes 0.74 of
these. Where do the others go? No model is asked, nothing is written down, and no word is printed: steps and seconds alone.

    seconds.py RECORD BUS --from "2026-12-29 02:00" --to "2026-12-29 02:33"
    seconds.py --test

RECORD: the folder with `day.*.jsonl`. BUS: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record`, packed or not.
Each question whose answer called `web_search`, from the end of its last word to the next such question. A step is there the first time it is seen, in seconds after that end:
 asked · called: the talk's first question, and its answer with the call, whole
 told · first words · whole: the note with the pages goes to the model, its first piece, its last
 turn …: what the bus says of the turn that tells it (`found-…`), by topic and status
 **the find is heard**: the turn's own start (it comes with its first sound, 55 of 55 by Reviewer 1), else the voice's second beginning
 voice: when "Let me look." begins and ends to sound, and when the voice begins again
Then what lies between, for the middle, for nine in ten, and for those over 8 s.

**What follows, said before any run.** Of the step that takes most between "called" and the find is heard, the search left aside:
- *the model writes to its end before anything is said* a second or more: its first sentence could go as it is there
- *whole, and the voice still says "Let me look."*: nothing is lost there, the bridge does its work
- *whole and the voice free, and nothing sounds* half a second or more: turn or sound come late, `pai-act`'s, `pai-speak`'s or `pai-mind`'s, by the turn's own steps
First print (`0509-2592-…`): the find is whole at 4.0 s in the middle and heard at 7.1. For 2.4 s of that the voice still says that it looks, "Ooh, Berlin. Let me look. One second.". So the last table tells
who wrote those words: the talk beside its call (then the find waits for their end by design), or the call's own `say` (then it may go in at their next break); in how many sentences; when the turn was
asked for, and when it was heard after that. *Set before its run:* two thirds or more the talk's own: the find has to know that such words only bridge, mine · two thirds or more the call's: the break isn't
taken, and it's looked for in who asks for the turn (`pai-mind`) or who grants it (`pai-act`), by the larger of the two waits.
If none takes half a second, the time is the model's and the search's own, and I build nothing."""
import argparse
import base64
import datetime
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me")]
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
NOTE, FOUND = "You looked something up on the web for the person:", re.compile(r'"(found-[^"]+)"')
HEARD = "**the find is heard**"
TURN = ("act/request", "act/progress", "robot/outcome")
TOPICS = ("hearing/line", "voice/state", *TURN)


def bus(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                if not any(f'"{topic}"' in text for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        one = {"at": one["header"]["at_unix_ms"], "t": one["header"]["topic"], "b": json.loads(base64.b64decode(one["payload_b64"]))}
                    if one["t"] in TOPICS and isinstance(one["b"], dict):
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
        except EOFError:
            pass


def bridge(row):
    """Who wrote what they hear meanwhile, and in how many sentences: ("the talk", n), ("the call", n) or None."""
    own = re.sub(r"\[[^\]]*\]", "", with_me.of(row, "words", "text") or "").strip()
    says = [((call.get("args") or call.get("arguments") or {}) if isinstance(call, dict) else {}) for call in with_me.of(row, "words", "calls") or []]
    says = [json.loads(one) if isinstance(one, str) else one for one in says]
    say = next((one["say"].strip() for one in says if isinstance(one, dict) and one.get("say")), "")
    words = own or say
    return (("the talk" if own else "the call"), min(3, len(re.findall(r"[^.!?]+[.!?]*", words)))) if words else None


def read(record, rows, since, until):
    """Each look-up's steps, in ms after the question's last word."""
    parts, talks, notes, answers = {}, [], [], {}
    for row in with_me.rows(record):
        what, name, at = row.get("what"), row.get("id"), row.get("at_ms", 0)
        if what == "part":
            parts[row["is"]] = row["text"]
        elif not since <= at < until:
            continue
        elif what == "asked":
            messages = with_me.of(row, "words", "messages") or []
            last = with_me.told(messages[-1].get("content"), parts) if messages else ""
            if (last or "").startswith(NOTE):
                notes.append((at, name))
            elif row["facts"].get("round") == 1 and row["facts"].get("cause") == "line":
                talks.append((at, name, row["facts"].get("cause_id")))
        elif what == "answered":
            calls = json.dumps(with_me.of(row, "words", "calls") or [])
            answers.setdefault(name, []).append((at, row["facts"].get("first_ms"), row["facts"].get("took_ms"), "web_search" in calls, bridge(row)))
    own, offsets, ends = [], [], {}
    for at, topic, body in rows:
        own.append((at, topic, body))
        if topic == "act/progress" and body.get("at_us"):
            offsets.append(at * 1000 - body["at_us"])
        elif topic == "hearing/line" and body.get("final") and body.get("sound"):
            ends.setdefault(body["line"], (body["start_us"] / 1000 + body["sound"]["for_ms"], at))
    if not offsets:
        raise SystemExit("no clock in common")
    offset = min(offsets) / 1000
    looks = []
    for at, name, line in talks:
        called = next((when for when, _, _, looked, _ in answers.get(name, []) if looked), None)
        by = next((by for _, _, _, looked, by in answers.get(name, []) if looked), None)
        if called and line in ends:
            looks.append((ends[line][0] + offset, at, called, by))
    looks.sort(key=lambda one: one[0])
    out = []
    for n, (end, asked, called, by) in enumerate(looks):
        till = min(looks[n + 1][0] if n + 1 < len(looks) else end + 60_000, end + 60_000)
        steps = {"asked": asked, "called": called}
        note = next(((at, name) for at, name in notes if called - 50 <= at < till), None)
        if note:
            steps["told"] = note[0]
            done = next((one for one in answers.get(note[1], []) if one[0] >= note[0]), None)
            if done:
                steps["whole"] = done[0]
                if done[1] is not None and done[2] is not None:
                    steps["first words"] = done[0] - done[2] + done[1]
        voice, sounds = [], False
        for at, topic, body in own:
            if not end - 200 <= at < till:
                continue
            if topic == "voice/state":
                now = body.get("state") == "speaking"
                if now != sounds:
                    voice.append(at)
                sounds = now
            elif topic in TURN and (FOUND.search(json.dumps(body))):
                status = body.get("status") or body.get("state") or body.get("outcome") or "is there"
                if isinstance(status, str):
                    steps.setdefault(f"turn, {topic} {status}", at)
        for name, at in zip(("voice begins", "voice ends", "voice begins again"), voice):
            steps[name] = at
        # The voice may go from "Let me look." into the find with no break: then the find's own start is its beginning, and the bridge's end.
        heard = steps.get("turn, act/progress started") or steps.get("voice begins again")
        if heard:
            steps[HEARD] = heard
            if steps.get("voice ends", heard + 1) > heard:
                steps["voice ends"] = heard
        out.append({name: at - end for name, at in steps.items()} | ({"by": by} if by else {}) | {"asked at": asked})
    return out


def middle(values, of=0.5):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * of))] / 1000 if values else float("nan")


def show(looks):
    print(f"{len(looks)} look-ups\n")
    order = sorted({name for one in looks for name in one if name not in ("by", "asked at")}, key=lambda name: middle([one[name] for one in looks if name in one]))
    late = [one for one in looks if one.get(HEARD, 0) > 8000]
    print(f"| step | seen in | middle | nine in ten | of the {len(late)} over 8 s, middle |\n|---|---:|---:|---:|---:|")
    for name in order:
        have = [one[name] for one in looks if name in one]
        print(f"| {name} | {len(have)} | {middle(have):.2f} | {middle(have, 0.9):.2f} | {middle([one[name] for one in late if name in one]):.2f} |")

    def gap(name, one, to, since):
        if to not in one or any(what not in one for what in since):
            return None
        return max(0, one[to] - max(one[what] for what in since))
    print("\n| between | of | middle | nine in ten | over 8 s, middle | half a second and more |\n|---|---:|---:|---:|---:|---:|")
    for name, to, since in (("the question's end, and the talk is asked", "asked", ()), ("the talk writes, to its call", "called", ("asked",)), ("the search, and the note is made", "told", ("called",)),
                            ("the note, to its first piece", "first words", ("told",)), ("from there to its last", "whole", ("first words",)),
                            ("whole, and the voice still says that it looks", "voice ends", ("whole",)), ("whole and the voice free, and nothing sounds", HEARD, ("whole", "voice ends"))):
        have = [(gap(name, one, to, since) if since else one.get(to), one) for one in looks]
        have = [(ms, one) for ms, one in have if ms is not None]
        slow = [ms for ms, one in have if one in late]
        print(f"| {name} | {len(have)} | {middle([ms for ms, _ in have]):.2f} | {middle([ms for ms, _ in have], 0.9):.2f} | {middle(slow):.2f} | {sum(ms >= 500 for ms, _ in have)} |")
    print("\n| the words they hear meanwhile | of | the find is whole | its turn is asked for | the voice is through with them | the find is heard | asked for after it was whole | heard after it was asked for |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    request = "turn, act/request is there"
    for by in sorted({one.get("by") for one in looks}, key=str):
        those = [one for one in looks if one.get("by") == by and all(what in one for what in ("whole", request, "voice ends", HEARD))]
        if those:
            steps = [middle([one[what] for one in those]) for what in ("whole", request, "voice ends", HEARD)]
            waits = middle([one[request] - one["whole"] for one in those]), middle([one[HEARD] - one[request] for one in those])
            print(f"| {by[0]}'s, {by[1]} sentence{'s' * (by[1] > 1)} | {len(those)} | " .replace("3 sentences", "3 sentences or more") + " | ".join(f"{one:.2f}" for one in (*steps, *waits)) + " |" if by else f"| none | {len(those)} |" + " |" * 6)
    print("\neach, in seconds: asked, called, told, first words, whole, voice begins, ends, the find is heard")
    for one in looks:
        print(" ".join(f"{one[name] / 1000:5.1f}" if name in one else "    –" for name in ("asked", "called", "told", "first words", "whole", "voice begins", "voice ends", HEARD)))


def test():
    t = 1_798_484_400_000
    note = {"role": "user", "content": NOTE + ' "q".'}
    row = lambda what, name, at, facts, words: {"what": what, "id": name, "at_ms": t + at, "facts": facts, "words": words}
    record = [row("asked", "d-1", 900, {"round": 1, "cause": "line", "cause_id": "l-1"}, {"messages": [{"role": "user", "content": "x"}]}),
              row("answered", "d-1", 1900, {"first_ms": 700, "took_ms": 1000}, {"text": "[curious] ", "calls": [{"name": "web_search", "args": {"query": "q", "say": "Ooh, look. One second."}}]}),
              row("asked", "d-2", 2700, {"round": 1}, {"messages": [note]}), row("answered", "d-2", 4700, {"first_ms": 600, "took_ms": 2000}, {"text": "y", "calls": []})]
    host = 7_000
    rows = [(t + 500, "act/progress", {"at_us": (t + 500 - host) * 1000, "id": "x"}), (t + 300, "hearing/line", {"line": "l-1", "final": True, "start_us": (t - 2000 - host) * 1000, "sound": {"for_ms": 2000}}),
            (t + 2100, "voice/state", {"state": "speaking"}), (t + 3000, "voice/state", {"state": "listening"}), (t + 5000, "act/request", {"id": "found-1"}),
            (t + 5600, "act/progress", {"at_us": (t + 5600 - host) * 1000, "id": "found-1", "status": "started"}), (t + 6000, "voice/state", {"state": "speaking"})]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in record), encoding="utf-8")
        name = pathlib.Path(folder) / "bus.jsonl"
        name.write_text("".join(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in rows), encoding="utf-8")
        looks = read(folder, sorted(bus(name), key=lambda one: one[0]), t - 1000, t + 60_000)
    assert looks == [{"asked": 900, "called": 1900, "told": 2700, "whole": 4700, "first words": 3300, "voice begins": 2100, "voice ends": 3000, "voice begins again": 6000,
                      "turn, act/request is there": 5000, "turn, act/progress started": 5600, HEARD: 5600, "by": ("the call", 2), "asked at": t + 900}], looks
    show(looks)
    print("the script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("bus", nargs="+")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    asked = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (asked.since, asked.until))
    show(read(asked.record, sorted((row for name in asked.bus for row in bus(name) if since <= row[0] < until), key=lambda row: row[0]), since, until))


if __name__ == "__main__":
    main()
