#!/usr/bin/env python3
"""A talk with the lamp has just ended, and its thoughts are no newer than at any other time (55 of 100, 28 December). Did the talk stand before it at all, and did it take anything up from it?
Counted in a day's record; no model is asked.

    after_a_talk.py RECORD [--from "2026-12-28 10:07"] [--to "2026-12-28 18:17"]     # RECORD: the folder with `day.*.jsonl`, packed or plain
    after_a_talk.py --test

Prints numbers alone, never a word, and writes nothing.

**A talk** is open and then closed in the `world/state` two thoughts were worded from. **Its words** are the lines "they said to you" and "you said" that came into what the thinking was sent while it
was open or in the first thought after, and weren't there before. One without two words that say something is left out.
**After it:** the thoughts asked in the 60 s from the first one that had it closed. So none of them was under way as it ended.
- **told:** one of its lines, word for word, stands in all that this thought was sent, history and page too
- **new:** as `what_it_sees.py` has it, not one of the last ten minutes
- **takes it up:** a word of the talk stands in the thought that is neither in what it saw just then nor in one of its ten thoughts before the talk. *Words are the least one may ask,* so beside it
  stands **by chance:** the same for the words of the talk before this one

**What it would mean, written before any run.** Told in under 50 of 100: what was said doesn't stay before it, a fact is missing. Told in 90 or more, and taken up no more than 10 of 100 above chance:
it has the talk and passes it over, and no further fact mends that. In between it says both, and nothing is concluded. Under 20 talks nothing is shown."""
import collections
import json
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import what_it_sees as sees  # noqa: E402

with_me = sees.with_me
SAID = re.compile(r'(?:they said to you|you said|you took a picture, and said from it)[^"\n]*: "([^"\n]+)"')
AFTER, ENOUGH = 60_000, 20
PLACES = (("the first", 1), ("the 2nd and 3rd", 3), ("the 4th to 10th", 10), ("later", 10**9))


def steps(folder, since, until):
    """(ms it was asked, whether a talk was open, all it was sent but for the opening, its answer), in order."""
    parts, facts, asked = {}, {}, {}
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            facts[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1:
            sent = [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or [] if one.get("role") != "system"]
            asked[name] = (row["at_ms"], "\n".join(sent))
        elif what == "answered" and name in asked:
            at, sent = asked.pop(name)
            world, text = facts.pop(name, None), with_me.of(row, "words", "text") or ""
            if world is not None and "actions:" in text and since <= at < until:
                yield at, bool(world.get("conversation_open")), sent, text


def count(found):
    out, late, before, talk, talks, former = collections.Counter(), collections.deque(), collections.deque(maxlen=10), None, 0, None
    earlier = set()          # the lines it had been sent up to the last thought with no talk
    for at, is_open, sent, text in found:
        lines, words = set(SAID.findall(sent)), sees.bag(sees.field(text, "thought"))
        while late and at - late[0][0] > sees.TEN_MIN:
            late.popleft()
        if is_open:
            if not talk or talk["over"]:
                talk = {"lines": set(), "had": set().union(*before) if before else set(), "over": None, "n": 0}
            talk["lines"] |= lines - earlier
        elif talk and not talk["over"]:
            talk["over"] = at
            talk["lines"] |= lines - earlier
            talk["words"] = frozenset().union(*map(sees.bag, talk["lines"]))
            talk["whole"], talk["chance"] = len(talk["words"]) >= 2, former
            talks += talk["whole"]
            former = talk["words"] if talk["whole"] else former
        after = talk and talk["over"] and at - talk["over"] < AFTER
        if len(words) >= 2:
            new = not any(sees.alike(words, past) for _, past in late)
            late.append((at, words))
            if after and talk["whole"]:
                talk["n"] += 1
                own = words - sees.bag(sees.field(text, "seeing")) - talk["had"]
                for row in ("all", next(name for name, most in PLACES if talk["n"] <= most), "told" if lines & talk["lines"] else "not told"):
                    out[row, "of"] += 1
                    out[row, "told"] += bool(lines & talk["lines"])
                    out[row, "new"] += new
                    out[row, "up"] += bool(own & talk["words"])
                    if talk["chance"]:
                        out[row, "chance of"] += 1
                        out[row, "chance"] += bool(own & (talk["chance"] - talk["words"]))
            if not is_open:
                before.append(words)
        if not is_open:
            earlier |= lines
    return out, talks


def tell(out, talks):
    share = lambda n, of: f"{100 * n / of:.0f}" if of else ""
    print(f"{talks} talks with words in them\n\n| of 100 thoughts in the minute after a talk | thoughts | told of it | new | takes it up | by chance |\n|---|---:|---:|---:|---:|---:|")
    for row in ("all", *(name for name, _ in PLACES), "told", "not told"):
        of = out[row, "of"]
        print(f"| {row} | {of} | {share(out[row, 'told'], of)} | {share(out[row, 'new'], of)} | {share(out[row, 'up'], of)} | {share(out[row, 'chance'], out[row, 'chance of'])} |")
    if talks < ENOUGH or not out["all", "of"]:
        said = "too few talks, nothing is shown"
    else:
        told, above = 100 * out["all", "told"] / out["all", "of"], 100 * out["told", "up"] / max(out["told", "of"], 1) - 100 * out["told", "chance"] / max(out["told", "chance of"], 1)
        said = "what was said doesn't stay before it" if told < 50 else "it has the talk and passes it over" if told >= 90 and above <= 10 else "neither, nothing is concluded"
    print(f"\n**By what was written before:** {said}")
    return said


def test():
    clock, rows = [0], []

    def one(is_open, sent, thought, seeing="a desk"):
        clock[0] += 3_000
        base = {"by": "stream", "id": f"s-{len(rows)}", "at_ms": clock[0]}
        rows.extend([{**base, "what": "facts", "words": {"world": {"conversation_open": is_open}}},
                     {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "system", "content": 'you said: "never counted"'}, {"role": "user", "content": sent}, {"role": "user", "content": "now"}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: {seeing}\nthought: {thought}\nactions: none"}}])

    def read():
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(steps(folder, 0, 10**13))

    one(False, 'you said: "an older line"', "the grey sky outside")
    one(True, 'they said to you: "my train leaves at nine"', "somebody talks")
    one(False, 'they said to you: "my train leaves at nine"\n you said: "Then hurry, runner."', "that train, will they catch it")   # told, new, takes it up
    one(False, 'you said: "Then hurry, runner."', "the grey sky outside")                                                           # told, not new
    one(False, "nothing", "a runner on the desk picture", seeing="a picture of a runner")                                            # not told; the word is of what it saw
    clock[0] += 60_000
    one(False, "nothing", "a train again")                                                                                             # too late to count
    out, talks = read()
    assert talks == 1 and [out["all", what] for what in ("of", "told", "new", "up", "chance of")] == [3, 2, 2, 1, 0], (talks, out)
    assert out["the first", "up"] == 1 and out["not told", "of"] == 1 and out["not told", "up"] == 0, out
    one(True, 'they said to you: "the garden needs water"', "somebody again")
    one(False, 'they said to you: "the garden needs water"', "at nine the flowers get water")          # "water" is of this talk, "nine" of the one before
    out, talks = read()
    assert talks == 2 and (out["all", "up"], out["all", "chance of"], out["all", "chance"]) == (2, 1, 1), (talks, out)
    assert tell(out, talks) == "too few talks, nothing is shown"
    many = collections.Counter({("all", "of"): 100, ("all", "told"): 95, ("told", "of"): 95, ("told", "up"): 20, ("told", "chance of"): 95, ("told", "chance"): 15})
    assert tell(many, 30) == "it has the talk and passes it over"
    assert tell(many + collections.Counter({("told", "up"): 30}), 30) == "neither, nothing is concluded"
    many["all", "told"] = 40
    assert tell(many, 30) == "what was said doesn't stay before it"
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(steps(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"))))
