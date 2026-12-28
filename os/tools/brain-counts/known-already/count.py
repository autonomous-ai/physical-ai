#!/usr/bin/env python3
"""It wishes for something it was told of long ago: 219 of 381 wishes in an hour (Builder 3's `what_called.py`, the PM's 8145664313, #13038). Which fact would let it see that by itself?

    count.py DAY...           # how many wishes come in steps in which nothing it is told is new: asks no model, prints numbers alone, no words
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... count.py --ask DAY...     # at most 180 calls of some 6,000 tokens, one at a time, by the thinking's own model
    count.py --test           # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record (packed or not), or a folder of them. They hold what people said: they stay where they are.

By reading: how things are is told in each moment as it was the first time: the air, who is there, its eyes, its light. "Nothing new since your last step" stands below, and speaks of events and lines alone. That it has known a
thing for forty minutes it is never told. `pai-thought` knows it, for it told it.

Each step's moment is laid beside the one before it in the same run. A thing is *known* if it stood there just so, but for its numbers: how long a thing lasts and what a sensor reads change by themselves. So a step is one of
- *nothing new*: no event, no line, and nothing in how things are that is another
- *how things are has changed*: somebody came into view, the light is off, the air has turned
- *something happened*: an event, or a line

`--ask`: up to thirty steps of the first kind and thirty of the other two, all of which wished for something, spread over the record, in three forms, once each, without their picture:
- `today`   as it was asked
- `line`    one sentence more, before the events: "How things are is as it was at your last step: you knew all of it." or "New in how things are: people_in_view: 1. The rest you knew at your last step."
- `apart`   first what is new, or that nothing is; then, under a line of their own, the things it knows already, with for how long where the thing doesn't say it itself
**Bars, before any call:** `today` wishes for something in 8 or more of the thirty with nothing new, or this shows nothing. A form may be built if there it wishes at most half as often, and in the thirty with something new at most
two fewer than `today`. If both hold, the one that changes less."""
import collections
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

NUMBER = re.compile(r"\d+(?:[.,:]\d+)*")
WORDS_OF_TIME = re.compile(r"#(?: (?:s|min|h|days?|hours?))*(?: #(?: (?:s|min|h)))*")
HAPPENED = ("Events since the last moment:", "Heard since the last moment:", "A line you were told before, now read a second time")
# What is about this step and no fact of the room.
OF_THE_STEP = re.compile(r"^(A new moment|It is |Nothing (new|heard or happened) since|What has happened since|\s*- |\(\d+ more since|.*pictures? from your camera|Your camera's|No picture from your camera|What you saw |Notes you asked|Nothing has been said for|You spoke )")


def whole(message, parts):
    content = message["content"]
    if isinstance(content, list):
        return "\n".join(one if isinstance(one, str) else one.get("text") or parts.get(one.get("part")) or "" for one in content if isinstance(one, (str, dict)))
    return parts.get(content.get("part")) if isinstance(content, dict) else content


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
                yield json.loads(line)
            except ValueError:
                continue


def kinds(text):
    after = text.split("actions:", 1)[1] if "actions:" in text else ""
    return {kind.strip().lower() for kind in re.findall(r"^\s*-\s*([a-z_ ]+):", after, re.M | re.I)} - {"note"}


def steps(paths):
    """Each step that ended whole: its run and number, when, what it was asked, what it wished for but a note."""
    parts, asked = {}, {}
    for row in rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("messages") and inside.get("round") == 1 and re.fullmatch(r".*-\d+", str(row.get("id"))):
            asked[row["id"]] = [dict(message) for message in inside["messages"]]
        elif row.get("what") == "answered" and inside.get("round") == 1 and row.get("id") in asked and inside.get("ended") == "whole" and inside.get("text"):
            messages = asked.pop(row["id"])
            for message in messages:
                message["content"] = whole(message, parts)
            if all(message["content"] for message in messages) and messages[-1]["content"].startswith("A new moment"):
                run, _, number = row["id"].rpartition("-")
                yield run, int(number), row.get("at_us", 0), messages, kinds(inside["text"])


def things(moment):
    """How things are, one after another, each with its words and what of it counts for being the same."""
    found = []
    for line in moment.splitlines():
        if line.startswith("The picture: {"):
            try:
                picture = json.loads(line.removeprefix("The picture: "))
            except ValueError:
                continue
            for name, value in picture.items():
                words = f"{name}: {json.dumps(value, ensure_ascii=False)}"
                found.append((words, NUMBER.sub("#", words)))
        elif line.strip() and not OF_THE_STEP.match(line) and not line.startswith(HAPPENED):
            found.append((line, WORDS_OF_TIME.sub("#", NUMBER.sub("#", line))))
    return found


def told(paths):
    """Each step but a run's first, with since when it has known each thing (None: new in this moment), and which kind of step it is."""
    last, since = None, {}
    for run, number, at_us, messages, wished in steps(paths):
        now = things(messages[-1]["content"])
        goes_on = last is not None and last[0] == run and last[1] < number
        known = {same: since.get(same) for _, same in now} if goes_on else {}
        since = {same: known.get(same) or at_us for _, same in now}
        if goes_on:
            # Taken away is another, too: who has gone.
            gone = last[2] - {same for _, same in now}
            happened = any(line.startswith(HAPPENED) for line in messages[-1]["content"].splitlines())
            changed = bool(gone) or any(known.get(same) is None for _, same in now)
            kind = "something happened" if happened else "how things are has changed" if changed else "nothing new"
            yield kind, at_us, messages, wished, [(words, known.get(same)) for words, same in now]
        last = (run, number, {same for _, same in now})


def long(us):
    seconds = us // 1_000_000
    return f"{seconds} s" if seconds < 60 else f"{seconds // 60} min" if seconds < 3_600 else f"{seconds // 3_600} h {seconds % 3_600 // 60} min"


def in_form(form, messages, at_us, known):
    if form == "today":
        return messages
    text = messages[-1]["content"]
    new = [words for words, since in known if not since]
    lines = text.splitlines()
    if form == "line":
        told = f"New in how things are: {'; '.join(new)}. The rest you knew at your last step." if new else "How things are is as it was at your last step: you knew all of it."
        # Behind the last of the things, before what happened.
        things_at = [n for n, line in enumerate(lines) if line.startswith("The picture: {") or line in {words for words, _ in known}]
        at = max(things_at, default=0) + 1
        lines[at:at] = [told]
    else:
        old = [words if " for " in words else f"{words} (known for {long(at_us - since)})" for words, since in known if since]
        lines = [line for line in lines if not line.startswith("The picture: {") and line not in {words for words, _ in known}]
        at = next((n for n, line in enumerate(lines) if n and not line.startswith("It is ")), len(lines))
        lines[at:at] = ["New in how things are: " + ("; ".join(new) if new else "nothing."), "What you knew at your last step already, and is so still:"] + [f"  - {words}" for words in old]
    return messages[:-1] + [{**messages[-1], "content": "\n".join(lines) + "\n"}]


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


def test():
    import tempfile
    head = "A new moment (clock).\nIt is 10:{0}.\n"
    air = 'The picture: {{"air":{{"stuffiness":"{0}","co2_ppm":{1}}},"people_in_view":0}}\n'
    given = [head.format("00") + air.format("not_stuffy", 600) + "Your body: standing, for 5 min.\n", head.format("01") + air.format("stuffy", 1210) + "Your body: standing, for 6 min.\n",
             head.format("02") + air.format("stuffy", 1220) + "Your body: standing, for 1 h 7 min.\nNothing new since your last step (2 s ago).\n",
             head.format("03") + air.format("stuffy", 1230) + "Your body: standing, for 8 min.\nEvents since the last moment:\n  - 0 s ago: sudden_sound\n"]
    lines = []
    for n, text in enumerate(given, 1):
        lines.append({"id": f"r-{n}", "what": "asked", "at_us": n * 60_000_000, "facts": {"round": 1}, "words": {"messages": [{"role": "user", "content": text}]}})
        lines.append({"id": f"r-{n}", "what": "answered", "at_us": n * 60_000_000, "facts": {"round": 1, "ended": "whole"}, "words": {"text": "thought: x\nactions:\n- talk: y\n- note: z"}})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        file.write_text("\n".join(map(json.dumps, lines)) + "\n", encoding="utf-8")
        found = list(told([file]))
    assert [(kind, wished) for kind, _, _, wished, _ in found] == [("how things are has changed", {"talk"}), ("nothing new", {"talk"}), ("something happened", {"talk"})], found
    _, at_us, messages, _, known = found[1]
    asked = in_form("line", messages, at_us, known)[-1]["content"]
    assert "for 1 h 7 min.\nHow things are is as it was at your last step: you knew all of it.\nNothing new since" in asked and "The picture: {" in asked, asked
    asked = in_form("line", found[0][2], found[0][1], found[0][4])[-1]["content"]
    assert 'New in how things are: air: {"stuffiness": "stuffy", "co2_ppm": 1210}. The rest you knew at your last step.' in asked, asked
    asked = in_form("apart", messages, at_us, known)[-1]["content"]
    assert ("New in how things are: nothing.\nWhat you knew at your last step already, and is so still:\n  - air:" in asked and "(known for 1 min)" in asked
            and "standing, for 1 h 7 min.\n" in asked and "The picture" not in asked), asked
    print("ok")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    asks = given[:1] == ["--ask"]
    count, some, for_s = collections.Counter(), collections.defaultdict(list), collections.Counter()
    for step in told(given[asks:]):
        kind, at_us, _, wished, known = step
        count[kind, "steps"] += 1
        count[kind, "wished"] += bool(wished)
        count[kind, "talk"] += "talk" in wished
        if wished:
            some["nothing new" if kind == "nothing new" else "something new"].append(step)
    for kind in ("nothing new", "how things are has changed", "something happened"):
        many = count[kind, "steps"]
        print(f"{kind:28} {many:5} steps · wished for something {count[kind, 'wished']:4} ({100 * count[kind, 'wished'] / max(many, 1):.0f} of 100) · to say something {count[kind, 'talk']:3}")
    if not asks:
        return
    failed = 0
    for group, all_of_it in some.items():
        many = min(30, len(all_of_it))
        got = collections.Counter()
        for step in [all_of_it[i * len(all_of_it) // many] for i in range(many)]:
            _, at_us, messages, _, known = step
            for form in ("today", "line", "apart"):
                try:
                    wished = kinds(ask(in_form(form, messages, at_us, known)))
                    failed = 0
                except Exception as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__}", flush=True)
                    if failed == 2:
                        return print("two in a row: ENDED, no count")
                    time.sleep(2)
                    continue
                got[form, "calls"] += 1
                got[form, "wished"] += bool(wished)
                got[form, "talk"] += "talk" in wished
        print(f"{group}, {many} steps that had wished:")
        for form in ("today", "line", "apart"):
            print(f"  {form:6} wished for something {got[form, 'wished']:2} · to say something {got[form, 'talk']:2} of {got[form, 'calls']}", flush=True)


if __name__ == "__main__":
    main()
