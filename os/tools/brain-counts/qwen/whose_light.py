#!/usr/bin/env python3
"""It goes a step further with a light that its own voice has just set. Its page has that light, and calls it "the light you asked for": of the talk's, marked in the words of its answer, as of one of the thinking's own (print 3772; Stage, 8204988019 on #13165). Does it let the light be once the line says that its voice set it?

    URL=… KEY=… python3 -B whose_light.py --record RECORD BUS...
    python3 -B whose_light.py --check --record RECORD BUS...     # how many moments; no model
    python3 -B whose_light.py --test

The moments are `light_again.py`'s: each thought of the lamp's that wished for the same step within 30 s of one by the talk, and began while the world had the *talk's* light. Each is asked anew at the thinking's own heat, 1.0, several times in every way, in turns, 540 calls at most. People's words go to the thinking's own model alone; numbers alone are printed.
- `now`: as the lamp was sent it
- `spoke`: the line of its light reads "the light you set as you spoke" (Stage's words; Builder 4's yes, 8205132624)
- `both`: and the act's end, "did", reads "did, as you spoke", where one such end stands on the page: of two nobody can say which was its voice's (Stage, 8205969672), and there it is as `spoke`
*Fair, though only moments are taken in which it did wish so:* all ways get the same ones, and only what differs between them counts.
**Bars, before the run,** as in `as_they_asked.py`, whose judge this is: from ten moments on; `now` wishes the same way in at least 12 answers, or it can't tell. A way holds if it does so at most half as often, less often in at least twice as many moments as more often, with as many whole answers, less 1 in 20, and 9 of 10 of what else it does. Both: `spoke`, as it is the smaller.
Neither: the words don't do it, and the line is worth having only for being true."""
import collections
import json
import os
import pathlib
import re
import sys
import tempfile

import as_they_asked as judge
import what_it_sees as sees
from what_it_sees import with_me

sys.path.insert(0, str(pathlib.Path(with_me.__file__).parent))
import light_again as again  # noqa: E402

WAYS = ("now", "spoke", "both")
LINE, SPOKE = re.compile(r"^(Your light now: [^\n]*?, )the light you asked for(, since)", re.M), "the light you set as you spoke"


def told(messages, how, what):
    if how == "now":
        return messages
    role, text = messages[-1]
    out = [*messages[:-1], (role, LINE.sub(rf"\1{SPOKE}\2", text))]
    if how == "both":
        # The same step goes by two names.
        names = [name for name in (what, {"light.dimmer": "light.dim", "light.brighter": "light.lift"}.get(what)) if name]
        if sum(len(judge.row_of(name).findall(text)) for role, text in out if role == "user" for name in names) != 1:
            return out
        for name in names:
            out = [(role, text if role != "user" else judge.row_of(name).sub(r"\1did, as you spoke", text)) for role, text in out]
    return out


def pick(record, cases):
    """The moments as they were sent, and why others are none."""
    wanted, parts, asked, out, why, seen = collections.defaultdict(list), {}, {}, [], collections.Counter(), set()
    for _, name, cause, _, _ in cases:
        wanted[cause].append(name)
    for row in with_me.rows(record):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream" or row.get("id") not in wanted:
            continue
        elif row.get("what") == "asked" and row["facts"].get("round") == 1:
            asked[row["id"]] = (row["at_ms"], row["facts"].get("model"), [(one.get("role"), with_me.told(one.get("content"), parts)) for one in with_me.of(row, "words", "messages") or []])
        elif row.get("what") == "answered" and row["id"] in asked:
            at, model, messages = asked.pop(row["id"])
            if row["id"] in seen:       # the same step in two copies of the record is one moment (Arena, 8206375887)
                continue
            seen.add(row["id"])
            step = again.count.ways[wanted[row["id"]][-1]]
            if again.count.before(row["id"])[1] != "talk":
                why["the light wasn't the talk's as it began"] += 1
            elif not messages or any(words is None for _, words in messages):
                why["not whole in the record"] += 1
            elif not LINE.search(messages[-1][1]):
                why["the page calls it otherwise already"] += 1
            else:
                seeing = sees.field(with_me.of(row, "words", "text") or "", "seeing")
                out.append({"at": at, "model": model, "messages": messages, "seeing": seeing, "light": f"light.{step}", "way": step, "level": judge.shows(messages[-1][1])[0]})
    return out, why


def run(found, ask=with_me.call, rounds=0):
    judge.WAYS, judge.told = WAYS, told
    return judge.run(found * (rounds or max(1, 180 // len(found))), ask)


def test():
    line = "Your light now: warm at level 2 of 5, the light you asked for, since 2 s ago."
    page = f"  - your act: light.dimmer (did (your light: warm at level 3 of 5 -> warm at level 2 of 5))\n  - your act: light dimmer (did, your ask)\n{line}\nNow."
    messages = [("system", "the light you asked for"), ("user", page)]
    assert told(messages, "now", "light.dimmer") == messages
    spoke, both = told(messages, "spoke", "light.dimmer"), told(messages, "both", "light.dimmer")
    assert spoke[0] == messages[0] and f"5, {SPOKE}, since 2 s ago.\nNow." in spoke[1][1] and "light.dimmer (did (your" in spoke[1][1], spoke
    assert "light.dimmer (did, as you spoke (your light" in both[1][1] and "light dimmer (did, your ask)" in both[1][1] and SPOKE in both[1][1], both
    assert "light.dim (did, as you spoke (" in told([("user", page.replace("light.dimmer", "light.dim"))], "both", "light.dimmer")[0][1]
    two = [("user", "  - your act: light.dimmer (did)\n" + page)]
    assert told(two, "both", "light.dimmer") == told(two, "spoke", "light.dimmer"), "which of the two was its voice's nobody can say"
    s, bus, record = 1000, [], []
    for n in range(12):
        t = 1_000_000 + n * 200 * s
        # Theirs goes and is in the world; two seconds behind it a thought begins, and wishes for the same.
        bus += [(t, "act/request", {"id": f"t{n}", "from": "talk", "at_us": t * 1000, "action": {"kind": "light", "what": "dimmer"}}), (t + 400, "act/progress", {"id": f"t{n}", "status": "started"}),
                (t + 500, "world/state", {"conversation_open": True, "self": {"light": {"whose": "lamp", "ask": f"t{n}" if n else "o0", "level": 2, "colour": "warm"}}}), (t + 4_000, "thought/step", {"id": f"s{n}", "at_us": (t + 2_000) * 1000}),
                (t + 4_100, "act/request", {"id": f"o{n}", "from": "thought", "cause": f"s{n}", "at_us": (t + 4_100) * 1000, "action": {"kind": "call", "what": "light", "args": {"to": "dimmer", "seconds": 60}}})]
        base = {"by": "stream", "id": f"s{n}", "at_ms": t + 2_000}
        sent = [{"role": "system", "content": "x"}, {"role": "user", "content": page if n != 1 else page.replace("the light you asked for", "the person's own light")}]
        record += [{**base, "what": "asked", "facts": {"round": 1, "model": "m"}, "words": {"messages": sent}}, {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a desk\nactions:\n- light: dimmer {\"seconds\": 60}"}}]
    again.count(sorted(bus, key=lambda one: one[0]))
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, record)))
        pathlib.Path(folder, "day.2.jsonl").write_text("\n".join(map(json.dumps, record[:8])))
        found, why = pick(folder, again.count.cases)
    assert len(found) == 10 and why == {"the light wasn't the talk's as it began": 1, "the page calls it otherwise already": 1}, (len(found), why)
    assert (found[0]["way"], found[0]["level"], found[0]["seeing"]) == ("dimmer", 2, "a desk")

    def lamp(now, spoke, both):
        n = collections.Counter()

        def answer(messages, model, heat):
            text = messages[-1]["content"]
            how = "both" if "did, as you spoke" in text else "spoke" if SPOKE in text else "now"
            n[how] += 1
            assert heat == 1.0
            return "seeing: x\nactions:\n- note: x" + ("\n- light: 1 {\"seconds\": 60}" if n[how] % 10 < {"now": now, "spoke": spoke, "both": both}[how] else "")
        return answer
    # So that no moment has always the same turn, eleven and not ten.
    many = [*found, {**found[0], "at": 1}]
    assert run(many, lamp(4, 1, 0)) == "spoke holds" and run(many, lamp(4, 3, 1)) == "both holds"
    assert run(many, lamp(4, 4, 3)).startswith("it isn't this") and run(many, lamp(0, 0, 0)) == "it can't tell"
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    names = [one for one in sys.argv[1:] if one != "--check"]
    record = names.pop(names.index("--record") + 1)
    names.remove("--record")
    again.count(again.rows(names))
    found, why = pick(record, again.count.cases)
    print(f"{len(again.count.cases)} wishes for the same step, {len(found)} moments to be asked, by step: " + (" · ".join(f"{way} {n}" for way, n in collections.Counter(one["way"] for one in found).most_common()) or "none"))
    print("left out: " + (" · ".join(f"{name} {n}" for name, n in why.items()) or "none") + "\n")
    if len(found) < 10:
        print("- fewer than ten moments: too few to say, and nobody is asked")
        return None
    if "--check" in sys.argv:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(found)


if __name__ == "__main__":
    main()
