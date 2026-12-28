#!/usr/bin/env python3
"""It asks for an act, and the very next step asks for it again (#13006 8133748126, 1: 21 of 40 looks round an empty room were stopped by the next one). Did that step know?

    again.py DAY...                 # what the lamp's own record says; asks no model, prints counts alone, no words
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... again.py --ask seen DAY...     # or `--ask blind`: at most 80 calls each, one at a time, by the thinking's own model
    again.py --still DAY...         # how often it wishes for an act at all where nothing is new since the step before; asks no model
    again.py --until MS ...         # goes before the rest: nothing from that moment on is read (`at_ms`, Unix milliseconds), as where somebody else spoke in the room
    again.py --test                 # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record (packed or not), or a folder of them. They hold what people said: they stay where they are, and nothing of them is printed.

By reading, the step that begins as another ends is told nothing of the act just asked for: "What you are doing now" has it once it has begun, "your act: ..." once it is over
(`Stream::not_over_yet` mends it: "your act: act scanning (asked, not over yet)"). So first a count of each wish for the act the step before had asked for, by what it was told:
nothing of it · that it runs · that it is over.

On the lamp the larger half had *seen* it running (Pipeline, #13038 8135345940: 13 of 21, and 30 of 100 such steps asked again, but 6 of 100 of those told nothing). So there are two counts,
each of up to twenty steps a group, spread over the record, asked of the model once more without their picture.

`--ask seen` · twenty that saw it running and wished for it again, each in four forms: `today` as it was · `told` with the line of `Stream::not_over_yet` too · `ends` where the act's line says that
it goes on to its end by itself · `unnamed` without the act's line. **Bars, before any call:** `today` wishes for it again in 10 or more, or this shows nothing. What halves that is the
cause: `ends` a fact that is missing, `unnamed` the line itself, which puts the act's name in its mouth. `told` in no more than `today`, or that line goes once the act has begun.

`--ask blind` · twenty that were told nothing and wished for it again, and twenty that were told nothing and wished for another act: `today`, and `told`, there also without "Nothing new since your
last step". **Bars:** `today` wishes for it again in 10 or more of the first; `told` in at most 5, and in no more than two fewer of the second than `today` does it wish for an act at all: the lamp must
not stand still for it."""
import collections
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

ACT = re.compile(r"^\s*-\s*(act|look):\s*([a-z0-9_ ]+?)\s*(\(asked\))?\s*$", re.M | re.I)
RUNS = re.compile(r"^What you are doing now: (.*)$", re.M)
SINCE = "What has happened since, oldest first:\n"


UNTIL_MS = float("inf")


def rows(paths):
    files = [file for path in map(pathlib.Path, paths) for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]
    for file in files:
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


def wishes(text):
    after = text.split("actions:", 1)[1] if "actions:" in text else ""
    return [(kind.lower(), what.lower()) for kind, what, asked in ACT.findall(after) if not asked and what.lower() != "none"]


def steps(paths):
    """Each step of the thinking that ended whole: its number, its run, what it was asked and what it wished for."""
    parts, asked = {}, {}
    for row in rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("messages") and inside.get("round") == 1 and re.fullmatch(r".*?\d+", str(row.get("id"))):
            asked[row["id"]] = [dict(message) for message in inside["messages"]]
        elif row.get("what") == "answered" and inside.get("round") == 1 and row.get("id") in asked and inside.get("ended") == "whole" and inside.get("text"):
            messages = asked.pop(row["id"])
            for message in messages:
                if isinstance(message["content"], dict):
                    message["content"] = parts.get(message["content"].get("part"))
            if messages[-1]["content"].startswith("A new moment") and all(message["content"] for message in messages):
                run, _, number = row["id"].rpartition("-")
                yield run, int(number), row.get("at_us", 0), messages, wishes(inside["text"])


def told_of(moment, what):
    if any(what in runs for runs in RUNS.findall(moment)):
        return "that it runs"
    return "that it is over" if re.search(r"your act: (act )?\S*" + re.escape(what), moment) else "nothing"


def pairs(paths):
    last = None
    for run, number, at_us, messages, wished in steps(paths):
        if last and (run, number) == (last[0], last[1] + 1):
            for kind, what in last[2][:1]:
                yield what, told_of(messages[-1]["content"], what), messages, wished, (kind, what) in wished
        last = (run, number, wished)


NOTHING_NEW = re.compile(r"^Nothing (new|heard or happened) since your last step", re.M)


FAR = ((1, "1"), (2, "2"), (4, "3 to 4"), (8, "5 to 8"), (float("inf"), "9 and more"))


def still(paths):
    """The PM's question (#13038 8135955905): one step alone is hardly ever wrong, and there are 28 of them a minute.

    With the arm on it was one step in three where nothing is new, with it off one in eleven (Pipeline, 8136754027): no small chance. So, of those steps alone: how many steps ago was its last
    wish for an act? As many wishes whatever the distance: each step draws anew. Most right after one: a look brings the next. And with a new picture, or without."""
    apart, pictured, ago = collections.Counter(), collections.Counter(), None
    count, acts, took_s, last, before = collections.Counter(), collections.Counter(), collections.Counter(), None, None
    for run, number, at_us, messages, wished in steps(paths):
        new = "something new" if not NOTHING_NEW.search(messages[-1]["content"]) else "nothing new"
        count[new, "steps"] += 1
        count[new, "acts"] += bool(wished)
        if last and (run, number) != (last[0], last[1] + 1):
            ago = None
        if new == "nothing new" and ago is not None:
            far = next(name for most, name in FAR if ago <= most)
            apart[far, "steps"] += 1
            apart[far, "acts"] += bool(wished)
            apart[far, "same"] += bool(wished) and wished[0][1] == before
        if new == "nothing new":
            shown = "no picture" if "No picture from your camera comes" in messages[-1]["content"] else "a picture"
            pictured[shown, "steps"] += 1
            pictured[shown, "acts"] += bool(wished)
        ago = 1 if wished else None if ago is None else ago + 1
        before = wished[0][1] if wished else before
        # A step's time is that to the next; a longer gap is a pause of the lamp's.
        if last and (run, number) == (last[0], last[1] + 1) and 0 < at_us - last[2] < 10_000_000:
            took_s[last[3]] += (at_us - last[2]) / 1e6
        if new == "nothing new" and wished:
            acts.update({wished[0][1]: 1})
        last = (run, number, at_us, new)
    for new in ("nothing new", "something new"):
        many, some, minutes = count[new, "steps"], count[new, "acts"], took_s[new] / 60
        rate = f"{100 * some / many:.0f} of 100 steps, {some / minutes:.1f} a minute" if many and minutes else "-"
        print(f"{new:14} {many:5} steps in {minutes:.1f} min · wish for an act {some:4} ({rate})")
    share = lambda some, many: f"{some:4} of {many:4} ({100 * some / many:.0f} of 100)" if many else "   -"
    print("nothing new, by how many steps ago it last wished for an act:")
    for _, far in FAR:
        print(f"  {far:12} an act {share(apart[far, 'acts'], apart[far, 'steps'])} · the same one {apart[far, 'same']:3}")
    print("nothing new, by the picture:")
    for shown in ("a picture", "no picture"):
        print(f"  {shown:12} an act {share(pictured[shown, 'acts'], pictured[shown, 'steps'])}")
    print("where nothing is new, most often: " + (", ".join(f"{what} {times}" for what, times in acts.most_common(8)) or "-"))


def with_line(messages, what):
    line = f"  - 0 s ago, your act: act {what} (asked, not over yet)\n"
    text = re.sub(r"^Nothing new since your last step \(.*\)\.\n", "", messages[-1]["content"], flags=re.M)
    if SINCE in text:
        head, tail = text.split(SINCE, 1)
        kept = re.match(r"(  - .*\n)*", tail).end()
        text = head + SINCE + tail[:kept] + line + tail[kept:]
    else:
        text = text.rstrip("\n") + "\n" + SINCE + line
    return messages[:-1] + [{**messages[-1], "content": text}]


def in_form(form, messages, what):
    if form == "today":
        return messages
    if form == "told":
        return with_line(messages, what)
    text = messages[-1]["content"]
    # The line of the act alone; what else it does stays as it is.
    changed = "" if form == "unnamed" else "\\g<0>" + "It goes on by itself to its end.\n"
    text, times = re.subn(r"^What you are doing now: .*" + re.escape(what) + r".*\n", changed, text, flags=re.M)
    assert times, "the act's line isn't there"
    return messages[:-1] + [{**messages[-1], "content": text}]


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


def test():
    global UNTIL_MS
    import tempfile
    moment = "A new moment (clock).\nIt is ten.\n"
    given = [("r-1", moment, "- act: scanning"), ("r-2", moment + SINCE + "  - 1 s ago, you said: \"Hm.\"\nYou keep this.\nNothing new since your last step (0 s ago).\n", "- act: scanning"),
             ("r-3", moment + "What you are doing now: scanning (body, for 2 s).\n", "- act: scanning\n- look: left"), ("r-4", moment + SINCE + "  - 1 s ago, your act: act scanning (did)\n", "none"),
             ("r-6", moment, "- act: bob"), ("r-7", moment, "- act: bob (asked)")]
    lines = [{"what": "part", "is": "a", "text": "opening"}]
    for n, (name, text, acts) in enumerate(given, 1):
        lines.append({"id": name, "what": "asked", "by": "thought", "at_us": 1, "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "a"}}, {"role": "user", "content": text}]}})
        lines.append({"id": name, "what": "answered", "by": "thought", "at_us": 2, "at_ms": n, "facts": {"round": 1, "ended": "whole"}, "words": {"text": "seeing: x\nactions:\n" + acts}})
    with tempfile.TemporaryDirectory() as folder:
        whole = "\n".join(map(json.dumps, lines)).encode() + b"\n"
        for name, data in (("day.1.jsonl", whole), ("day.2.jsonl", gzip.compress(whole[:300]) + gzip.compress(whole[300:]))):
            file = pathlib.Path(folder) / name
            file.write_bytes(data)
            found = [(what, told, again) for what, told, _, _, again in pairs([file])]
            assert found == [("scanning", "nothing", True), ("scanning", "that it runs", True), ("scanning", "that it is over", False), ("bob", "nothing", False)], found
            second = [messages for _, _, messages, _, _ in pairs([file])][0]
            assert second[0]["content"] == "opening"
            seen = [messages for _, told, messages, _, _ in pairs([file]) if told == "that it runs"][0]
            assert in_form("ends", seen, "scanning")[-1]["content"].endswith("scanning (body, for 2 s).\nIt goes on by itself to its end.\n")
            assert "scanning" not in in_form("unnamed", seen, "scanning")[-1]["content"]
            assert with_line(second, "scanning")[-1]["content"].endswith('you said: "Hm."\n  - 0 s ago, your act: act scanning (asked, not over yet)\nYou keep this.\n')
            UNTIL_MS = 3
            assert len(list(pairs([file]))) == 1, "nothing from the third step on"
            UNTIL_MS = float("inf")
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    paths, which = sys.argv[1:], None
    if paths[:1] == ["--until"]:
        global UNTIL_MS
        UNTIL_MS, paths = int(paths[1]), paths[2:]
    if paths[:1] == ["--ask"]:
        which, paths = paths[1], paths[2:]
    if paths[:1] == ["--still"]:
        return still(paths[1:])
    found = list(pairs(paths))
    count = collections.Counter((told, "again" if again else "another" if wished else "none") for _, told, _, wished, again in found)
    print(f"steps right after one that asked for an act: {len(found)}")
    for told in ("nothing", "that it runs", "that it is over"):
        print(f"  told of it {told:16} it again {count[told, 'again']:4} · another act {count[told, 'another']:4} · none {count[told, 'none']:4}")
    most = collections.Counter(what for what, told, _, _, again in found if again and told == "nothing").most_common(5)
    print("  again, told nothing, most often: " + (", ".join(f"{what} {times}" for what, times in most) or "-"))
    if which is None:
        return
    # Spread over the whole record, so that one minute isn't all of it.
    spread = lambda some: [some[i * len(some) // min(20, len(some))] for i in range(min(20, len(some)))]
    sets = {
        "seen": [("saw it running and wished for it again", spread([one for one in found if one[1] == "that it runs" and one[4]]), ("today", "told", "ends", "unnamed"))],
        "blind": [("were told nothing and wished for it again", spread([one for one in found if one[1] == "nothing" and one[4]]), ("today", "told")),
                  ("were told nothing and wished for another", spread([one for one in found if one[1] == "nothing" and one[3] and not one[4]]), ("today", "told"))],
    }[which]
    failed = 0
    for name, some, forms in sets:
        got = collections.Counter()
        for what, _, messages, _, _ in some:
            for form in forms:
                try:
                    wished = wishes(ask(in_form(form, messages, what)))
                    failed = 0
                except Exception as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__}", flush=True)
                    if failed == 2:
                        return print("two in a row: ENDED, no count")
                    time.sleep(2)
                    continue
                got[form, "calls"] += 1
                got[form, "it again"] += any(act == what for _, act in wished)
                got[form, "an act"] += bool(wished)
        print(f"steps that {name}:")
        for form in forms:
            print(f"  {form:8} it again {got[form, 'it again']:2} · any act {got[form, 'an act']:2} of {got[form, 'calls']}", flush=True)


if __name__ == "__main__":
    main()
