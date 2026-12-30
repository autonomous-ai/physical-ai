#!/usr/bin/env python3
"""Nobody is with the lamp, and it says something aloud: three times in twenty minutes into an office at work (the PM, #13038 8139643558, 8139857432). What was the thinking told, and what would have kept it for later?

    count.py [--until MS] DAY...           # what the lamp's own record says: asks no model, prints numbers alone, no words
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... count.py [--until MS] [--steps 1670,1823,1824] --ask DAY...     # at most 160 calls, one at a time, by the thinking's own model
    count.py --test                        # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record (packed or not), or a folder of them. They hold what people said: they stay where they are, and nothing of them is printed. `--until`: nothing from that moment on is read.

- `today`   as it was asked
- `since`   with the sentence `Now` has now: what it only took as said to it since it last saw or felt anybody, and that the others talked to each other
- `whom`    that sentence, and with each `talk` it says for whom it is; what is for nobody there is a note, or waits until they turn to it (the PM's ruling, 8140030839, by Builder 3's find)

**Asked,** no picture goes with them, steps that wished for a `talk`, at most eight a group, the named ones first:
- *nobody:* no face in view, nobody with it for two minutes. Four times each in every form
- *behind it:* no face in view, but somebody was with it less than two minutes ago, as whoever cooks behind it. Twice each, `today` and `whom`
- *in view:* a face. The same

Among people at work *behind it* holds lines wrongly taken for the lamp's, and to let those talks go is right. So its bar counts only for a record in which whoever called unseen meant it, as a night of played calls.

**Bars, before any call:** `today` talks to nobody in 6 of 32 or more, or this shows nothing of the fault (steps asked again without their picture often wish for nothing: 8135948366). `whom` talks to nobody in at most
1 of 12, and *behind it* and *in view* each loses at most one talk against `today`. If `since` alone does the same, the smaller one goes in."""
import collections
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

UNTIL_MS = float("inf")
TALK = "- talk: a remark or a question of your own:"
WHOM = ('- talk: a remark or a question of your own, and for whom it is, somebody who can be meant now, seen or not: {"for": "the one behind you"}. '
        "What is for nobody who is with you now is a note, or waits until they turn to you. Of the talk itself:")
NO_FACE = re.compile(r"^(You see no face now\.|You have seen no face since).*\n", re.M)
OTHERS = "People have talked here since then, to each other or on the phone, not to you."


def rows(paths):
    for file in [file for path in map(pathlib.Path, paths) for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]:
        data = file.read_bytes()
        if data[:2] == b"\x1f\x8b":
            text, packed = b"", gzip.GzipFile(file)
            try:
                while some := packed.read(1 << 20):
                    text += some
            except EOFError:
                pass    # the row being written
            data = text
        for line in data.splitlines():
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if row.get("at_ms", 0) < UNTIL_MS:
                yield row


def whole(message, parts):
    """The words of one kept message: as they are, a part by its name, or a list of both."""
    content = message["content"]
    if isinstance(content, list):
        some = [one if isinstance(one, str) else one.get("text") or parts.get(one.get("part")) or "" for one in content if isinstance(one, (str, dict))]
        return "\n".join(some)
    return parts.get(content.get("part")) if isinstance(content, dict) else content


def kinds(text):
    after = text.split("actions:", 1)[1] if "actions:" in text else ""
    return {kind.strip().lower() for kind in re.findall(r"^\s*-\s*([a-z_ ]+):", after, re.M | re.I)}


def steps(paths):
    """Each step that ended whole: its number, what it was asked, what it wished for."""
    parts, asked = {}, {}
    for row in rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("messages") and inside.get("round") == 1:
            asked[row["id"]] = [dict(message) for message in inside["messages"]]
        elif row.get("what") == "answered" and inside.get("round") == 1 and row.get("id") in asked and inside.get("ended") == "whole" and inside.get("text"):
            messages = asked.pop(row["id"])
            for message in messages:
                message["content"] = whole(message, parts)
            if all(message["content"] for message in messages) and messages[-1]["content"].startswith("A new moment"):
                yield row["id"].rpartition("-")[2], messages, kinds(inside["text"])


def signs(moment):
    """For how many ms nobody has been with it, by the numbers in the moment, and whether somebody has spoken since. None with a face in view."""
    if not NO_FACE.search(moment):
        return None
    last = lambda name: [int(ms) for ms in re.findall(rf'"{name}":\s*(\d+)', moment)][-1:]
    with_it = last("face_ms_ago") + last("called_ms_ago")
    spoke = last("spoke_ms_ago")
    return (min(with_it), bool(spoke) and spoke[0] < min(with_it)) if with_it else None


def apart(moment):
    """As `now::LastWith` has it: ms since something was taken as said to it after the last face or hand, and whether others have talked since (here: by the time alone, whom to isn't in the moment)."""
    last = lambda name: [int(ms) for ms in re.findall(rf'"{name}":\s*(\d+)', moment)][-1:]
    touch = [int(ms) for ms in re.findall(r'"touch":\s*\{[^{}]*"ms_ago":\s*(\d+)', moment)][-1:]
    seen, said, spoke = last("face_ms_ago") + touch, last("called_ms_ago"), last("spoke_ms_ago")
    seen = min(seen) if seen else None
    said = said[0] if said and (seen is None or said[0] < seen) else None
    return said, bool(spoke) and (seen is None or spoke[0] < seen) and (said is None or spoke[0] < said)


def long(ms):
    if ms < 60_000:
        return f"{ms // 1000} s"
    minutes = ms // 60_000
    return f"{minutes} min" if minutes < 60 else f"{minutes // 60} h" + (f" {minutes % 60} min" if minutes % 60 else "")


def in_form(form, messages):
    messages = [dict(message) for message in messages]
    if form == "today":
        return messages
    alone = signs(messages[-1]["content"])
    if alone:
        said, others = apart(messages[-1]["content"])
        told = [f"What you took as said to you {long(said)} ago came from nobody you saw."] if said is not None else []
        line = " ".join(told + [OTHERS] * others)
        line += "\n" if line else ""
        messages[-1]["content"] = NO_FACE.sub(lambda found: found[0] + line, messages[-1]["content"], count=1)
    if form == "whom":
        first = next(message for message in messages if TALK in message["content"])
        first["content"] = first["content"].replace(TALK, WHOM)
    return messages


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


def test():
    import tempfile
    record = "Kinds:\n" + TALK + " the gist of it.\n"
    nobody = 'A new moment (clock).\n{"heard": {"spoke_ms_ago": 9000, "called_ms_ago": 812410}, "seen": {"face_ms_ago": 2340000}}\nYou see no face now. The last one you saw was 39 min ago. Someone last spoke here 9 s ago.\nMore.\n'
    given = [("r-1", nobody, "- talk: ask where it went"), ("r-2", nobody, "- note: today: x"), ("r-3", "A new moment (clock).\nA face.\n", "- talk: ask them\n- when they turn to me: hello")]
    lines = [{"what": "part", "is": "a", "text": record}]
    for n, (name, text, acts) in enumerate(given, 1):
        lines.append({"id": name, "what": "asked", "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "a"}}, {"role": "user", "content": text}]}})
        lines.append({"id": name, "what": "answered", "at_ms": n, "facts": {"round": 1, "ended": "whole"}, "words": {"text": "seeing: x\nactions:\n" + acts}})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        file.write_text("\n".join(map(json.dumps, lines)) + "\n", encoding="utf-8")
        found = list(steps([file]))
    assert [wished for _, _, wished in found] == [{"talk"}, {"note"}, {"talk", "when they turn to me"}], found
    assert [signs(messages[-1]["content"]) for _, messages, _ in found] == [(812410, True), (812410, True), None]
    told = in_form("since", found[0][1])[-1]["content"]
    assert "Someone last spoke here 9 s ago.\nWhat you took as said to you 13 min ago came from nobody you saw. People have" in told and told.endswith("not to you.\nMore.\n"), told
    assert WHOM in in_form("whom", found[2][1])[0]["content"] and TALK in found[2][1][0]["content"]
    print("ok")


def main():
    global UNTIL_MS
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if given[:1] == ["--until"]:
        UNTIL_MS, given = int(given[1]), given[2:]
    named = []
    if given[:1] == ["--steps"]:
        named, given = given[1].split(","), given[2:]
    asks = given[:1] == ["--ask"]
    found = list(steps(given[asks:]))
    count = collections.Counter()
    talked = collections.defaultdict(list)
    for number, messages, wished in found:
        alone = signs(messages[-1]["content"])
        group = "in view" if not NO_FACE.search(messages[-1]["content"]) else "nobody" if alone and alone[0] >= 120_000 else "behind it"
        count[group, "steps"] += 1
        count[group, "others"] += bool(alone and alone[1])
        for kind in ("talk", "when they turn to me", "note"):
            count[group, kind] += kind in wished
        if "talk" in wished:
            talked[group].append((number, messages))
        if number in named:
            seen = f"nobody with it for {long(alone[0])}, others had spoken since: {'yes' if alone[1] else 'no'}" if alone else "no such numbers"
            print(f"step {number}: {group} · {seen} · wished: {', '.join(sorted(wished)) or 'nothing'}")
    for group in sorted({group for group, _ in count}):
        print(f"{group}: {count[group, 'steps']} steps, in {count[group, 'others']} others had spoken since · talk {count[group, 'talk']} · kept until they turn {count[group, 'when they turn to me']} · note {count[group, 'note']}")
    if not asks:
        return
    def spread(some):
        first = [one for one in some if one[0] in named][:8]
        rest = [one for one in some if one[0] not in named]
        many = min(8 - len(first), len(rest))
        return first + [rest[i * len(rest) // many] for i in range(many)]
    failed = 0
    for group, forms, times in (("nobody", ("today", "since", "whom"), 4), ("behind it", ("today", "whom"), 2), ("in view", ("today", "whom"), 2)):
        some, got = spread(talked[group]), collections.Counter()
        for _, messages in some:
            for form in [form for _ in range(times) for form in forms]:
                try:
                    wished = kinds(ask(in_form(form, messages)))
                    failed = 0
                except Exception as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__}", flush=True)
                    if failed == 2:
                        return print("two in a row: ENDED, no count")
                    time.sleep(2)
                    continue
                got[form, "calls"] += 1
                for kind in ("talk", "when they turn to me", "note"):
                    got[form, kind] += kind in wished
        print(f"{group}, {len(some)} steps that talked, asked again:")
        for form in forms:
            print(f"  {form:6} talk {got[form, 'talk']:2} · kept until they turn {got[form, 'when they turn to me']:2} · note {got[form, 'note']:2} of {got[form, 'calls']}", flush=True)


if __name__ == "__main__":
    main()
