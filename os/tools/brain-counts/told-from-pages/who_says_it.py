#!/usr/bin/env python3
"""While it looks something up the lamp says "Ooh, Berlin. Let me look. One second.", nine words of its own in 40 of 46 (29 Dec, `t1229a-look48`, #13080), and what it found is heard 2.4 s late for it.
The call has a `say` of two to four words that is spoken for it, and behind that the find comes at once: on 27 December 11 of 11 did so. Until then the function's text ended:

    The few words that go with this call are its `say`, which they hear while it looks, so you write none beside it: words that you are looking, with no call, look nothing up.

`ab88ff13cd` had written that, and `bef988fa5c` (28 Dec, every text shortened) left it out. Nothing else tells the talk that its call speaks for it. Is that sentence the difference?

    who_says_it.py RECORD --from "2026-12-29 02:00" --to "2026-12-29 02:33" [--check]      as `real_pages.py`; --check asks nobody
    who_says_it.py --test

The lamp's own first asks of that list, whole as they were sent, with the function's text as it was (`today`) and with the first half of that sentence behind it (`back`). The model is our Qwen, not the
lamp's own. The lamp's earlier "Ooh, …" stand in those asks as they stood then, so whoever copies them does so in both ways. Beside them twelve made-up lines that want something else as well.

Bars, set before any call:
 - `today` writes words beside its call in half of them or more: else our Qwen doesn't do what the lamp does, and only the lamp can say
 - `back` does so in at most one of ten
 - it looks up as often as `today`, but for one in twenty: words that it looks and no look are worse than a late one
 - of the eight lines that want a deed too, it does that as often as `today`, but for one"""
import argparse
import collections
import concurrent.futures
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import promised  # noqa: E402
import with_me  # noqa: E402

BACK = " The few words that go with this call are its `say`, which they hear while it looks, so you write none beside it."
WAYS = ("today", "back")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
LOOKS = ("web_search", "look_up_web")
BOTH = [("Set a timer for ten minutes, and is it raining in Hue?", "timer"), ("Turn the light down a bit and tell me who won the Champions League.", "light"), ("Remind me at six to call Anna. And what does a litre of petrol cost in Germany?", "remind"),
        ("What's the weather in Oslo? Oh, and make the light warmer.", "light"), ("Talk a little louder, please. What's new about the Mars rover?", "setting"), ("Set an alarm for seven and look up when the Louvre opens.", "timer|remind|alarm"),
        ("Cancel my timer. How did Liverpool play yesterday?", "cancel"), ("Can you nod? And who is the mayor of London?", "act"),
        ("What's the capital of Peru, and how warm is it there?", None), ("What's nine times seven, and what does silver cost today?", None), ("How do you spell rhythm? And is it going to snow in Berlin?", None), ("I passed my exam! What's on in the cinema in Hanoi tonight?", None)]


def asks(folder, since, until):
    """Each first ask of an answer to a line that looked something up."""
    parts, asked, looked = {}, {}, []
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif not since <= row.get("at_ms", 0) < until:
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") == "line":
            messages = [{"role": one.get("role"), "content": with_me.told(one.get("content"), parts)} for one in with_me.of(row, "words", "messages") or []]
            offered = with_me.of(row, "words", "offered", "part")
            if messages and None not in [one["content"] for one in messages]:
                asked[name] = {"messages": messages, "tools": json.loads(parts.get(offered, "[]"))}
        elif what == "answered" and name in asked and any(call.get("name") in LOOKS for call in with_me.of(row, "words", "calls") or []):
            looked.append(asked.pop(name))
    return looked


def told(tools, way):
    """The functions, that of the look with the sentence behind it where it is `back`."""
    tools, found = json.loads(json.dumps(tools)), 0
    for one in tools:
        if one["function"]["name"] in LOOKS:
            found += 1
            assert "its `say`" not in one["function"]["description"] and "say" in one["function"]["parameters"]["properties"]
            if way == "back":
                one["function"]["description"] += BACK
    assert found == 1, "no function that looks something up"
    return tools


def answered(job):
    kind, way, one = job
    said, calls = promised.ask(one["messages"], told(one["tools"], way))
    names = [call["name"] for call in calls]
    look = next((call for call in calls if call["name"] in LOOKS), None)
    try:
        say = json.loads(look["arguments"] or "{}").get("say") or "" if look else ""
    except ValueError:
        say = ""
    return kind, way, one, re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", said)).strip(), names, say.strip()


def jobs(real):
    made = [{"messages": [*real[0]["messages"][:-1], {"role": "user", "content": words}], "tools": real[0]["tools"], "wants": wants} for words, wants in BOTH]
    return [(kind, way, one) for kind, some in (("the list", real), ("both", made)) for one in some for way in WAYS for _ in range(2 if kind == "both" else 1)]


def show(rows):
    print("| lines | way | asked | looks up | of these: words of its own beside it | words they hear, middle | the deed too |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in ("the list", "both"):
        for way in WAYS:
            some = [row for row in rows if row[:2] == (kind, way)]
            looks = [row for row in some if set(row[4]) & set(LOOKS)]
            lengths = sorted(len((row[3] or row[5]).split()) for row in looks)
            deeds = [any(re.search(row[2]["wants"], name) for name in row[4]) for row in some if row[2].get("wants")]
            print(f"| {kind} | {way} | {len(some)} | {len(looks)} | {sum(bool(row[3]) for row in looks)} | {lengths[len(lengths) // 2] if lengths else '–'} | {f'{sum(deeds)} of {len(deeds)}' if deeds else ''} |")
    print("\nwhat they hear, `back`, and `today` where it writes nothing of its own; a line that isn't a look is marked")
    for kind, way, one, said, names, say in rows:
        if way == "back" or kind == "both":
            mark = "" if set(names) & set(LOOKS) else "NO LOOK "
            print(f"  {way:5} {mark}{one['messages'][-1]['content'][-70:]!r} -> {said!r} · say {say!r} · {[name for name in names if name not in LOOKS]}")


def test():
    tools = promised.ASK["tools"]
    kept = json.loads(json.dumps([one for one in tools if one["function"]["name"] == "web_search"]))
    assert kept, "no web_search in promised.ASK"
    kept[0]["function"]["description"] = "Look up."
    kept[0]["function"]["parameters"]["properties"]["say"] = {"type": "string"}
    row = lambda what, name, at, facts, words: {"what": what, "id": name, "at_ms": at, "facts": facts, "words": words}
    line = {"round": 1, "cause": "line"}
    rows = [{"what": "part", "is": "p", "text": "Who you are."}, {"what": "part", "is": "t", "text": json.dumps(kept)}]
    for n, calls in enumerate(([{"name": "web_search", "args": {}}], [])):
        rows += [row("asked", f"a{n}", 10 + n, line, {"messages": [{"role": "system", "content": [{"part": "p"}]}, {"role": "user", "content": f"line {n}"}], "offered": {"part": "t"}}), row("answered", f"a{n}", 20 + n, {}, {"text": "Ooh.", "calls": calls})]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        found = asks(folder, 0, 100)
    assert [one["messages"][-1]["content"] for one in found] == ["line 0"], found
    assert told(found[0]["tools"], "today")[0]["function"]["description"] == "Look up." and told(found[0]["tools"], "back")[0]["function"]["description"] == "Look up." + BACK
    every = jobs(found)
    assert len(every) == 2 + 2 * 2 * len(BOTH)
    show([("the list", "today", found[0], "Ooh. Let me look.", ["web_search"], "Looking"), ("the list", "back", found[0], "", ["web_search"], "Checking the rain"), ("both", "back", every[2][2], "", ["set_timer", "web_search"], "Looking")])
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("record")
    options.add_argument("--from", dest="since", required=True)
    options.add_argument("--to", dest="until", required=True)
    options.add_argument("--check", action="store_true")
    given = options.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (given.since, given.until))
    real = asks(given.record, since, until)
    each = jobs(real)
    if given.check:
        return print(len(real), "real asks,", len(each), "calls;", told(real[0]["tools"], "back") and "the text is as expected")
    rows, failed = [], collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for done in [pool.submit(answered, job) for job in each]:
            try:
                rows.append(done.result())
            except OSError as why:
                failed[type(why).__name__] += 1
    show(rows)
    print("\nnot answered:", dict(failed))


if __name__ == "__main__":
    main()
