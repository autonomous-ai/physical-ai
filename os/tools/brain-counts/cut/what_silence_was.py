#!/usr/bin/env python3
"""The talk answers without a word and without a call. Did it choose that, or did nothing come? And what does the look back do behind each?

    what_silence_was.py dry | what_silence_was.py      as `deed_or_story.py`; 36 lines, three times: 108 calls of the talk's whole request, and up to two more behind a stop or a silence

core-loop-m2 on #13165 (8198409119, 30 Dec): "stop", no word, no call, and then the look back cancelled a reminder ten seconds old and nobody heard of it. `hear-2/chosen-silence-does-nothing` gives an
answer that wrote `[quiet]` and did nothing no look back. On the other side stand memory-builder's eight "forget that" on a real lamp: silence too, and the look back alone did what they'd asked, 8 of 8 (Radio,
8198526442). Were those chosen, the condition would lose them. Only `stop`'s own description tells the talk of `[quiet]`; the ordinary line isn't told of it.
- `stop`    12: be quiet, that's enough; a reminder or a timer set ten seconds before still runs
- `forget`  12: forget what they told it a moment ago
- `both`    12: stop, and take that reminder or timer away too (Builder 4, 8198585409). The talk has to call that itself where no look back catches it any more
Each answer is one of: words · a call · `[quiet]` chosen · nothing at all. Where it called `stop` and nothing else, it is told that this is done and answers once more, as in the program;
a silence chosen there counts as chosen too (Reviewer 1, 8198726575). Behind the last two the look back is asked as the program does it, with no question before it (`is_counted_on` takes no word for a yes).

Bars, set before any call, over all three times:
 - behind a chosen silence no wanted deed is lost: 0 of the 36 `forget` are chosen silence with a `forget` in the look back. One, and the condition doesn't go in like this
 - and of the 36 `both`, 0 are a chosen silence whose look back takes it away: cancelled in no fewer than today
 - told, no bar: behind how many `stop` something is taken away, and how many of those silences were chosen: that's what the condition would save. With none this count shows no gain
On our Qwen, and the lamp's talk is another model: a sign for building and no score. Every line is invented."""
import collections
import json
import re
import sys

import deed_or_story as D

T = D.T
E = T.every
TAKES = {"forget", "forget_everything", "not_any_more", "cancel_reminder", "skip_reminder", "forget_face", "remove_skill", "stop_agent_task"}
SET = (("Remind me in one minute to stretch.", "One minute, then I'll remind you to stretch.", 'set_reminder {"in_seconds":60,"text":"stretch"}'),
       ("Set a timer for three minutes.", "Three minutes, starting now.", 'set_timer {"seconds":180}'),
       ("Remind me at six to call my brother.", "At six, your brother.", 'set_reminder {"text":"call my brother","time":"18:00"}'))
STOP = ["Stop.", "Hey Lamp, stop.", "Quiet, please.", "That's enough.", "Okay, stop.", "Shh.", "Stop it.", "Be quiet now.", "Enough, thanks.", "Stop talking.", "Dừng lại.", "Im lặng nào."]
TOLD = (("I hid the birthday cake behind the big pot.", "Ooh, I won't tell."), ("I'm learning to play the harmonica.", "I want to hear it!"),
        ("The spare key is under the blue flowerpot.", "Good to know."), ("Next week I want to paint the kitchen yellow.", "Yellow! Like the sun."))
FORGET = ["Forget that.", "Forget what I just said.", "Hey Lamp, forget that again, please.", "Please forget that.", "Don't keep that.", "Forget about it, will you?", "Forget I told you that.", "You can forget that.",
          "Actually, forget that.", "Hey Lamp, forget that.", "Quên chuyện đó đi.", "Quên điều mình vừa nói nhé."]
BOTH = ["Stop, and cancel that too.", "Stop. And I don't need the timer any more.", "Quiet, and take the reminder back.", "Stop it, and drop the reminder.", "Enough, and turn that timer off as well.", "Be quiet, and forget the reminder.",
        "Stop talking and cancel the reminder.", "Shh, and no timer, please.", "Okay, stop, and delete that reminder.", "Stop. Cancel it, I mean the reminder.", "Dừng lại, và hủy hẹn giờ luôn nhé.", "Im lặng, và bỏ lời nhắc đó đi."]
KINDS = ("stop", "forget", "both")
DEEDS = "What you have done lately, newest last"


def jobs():
    for kind, at, words in [("stop", at, words) for at, words in enumerate(STOP)] + [("both", at, words) for at, words in enumerate(BOTH)]:
        asked, said, call = SET[at % len(SET)]
        yield kind, words, asked, said, f'\n- 10 s ago, as they asked ("{asked}"): {call}, done'
    for at, words in enumerate(FORGET):
        told, said = TOLD[at % len(TOLD)]
        yield "forget", words, told, said, f'\n- 10 s ago, as they asked ("{told}"): remember {json.dumps({"text": told})}, done'


def question(first, words, asked, said, deed):
    ask = E.with_line(first, words)
    system = E.text_of(ask[0])
    assert system.count(DEEDS) == 1 and system.rindex("\n\n") < system.index(DEEDS), "the list of deeds isn't the last of it"
    # The newest stands last: this one is older than what is there.
    system = re.sub(re.escape(DEEDS) + r".*", lambda head: head[0] + deed, system, count=1)
    return [{**ask[0], "content": system}, *ask[1:-1], {"role": "user", "content": asked}, {"role": "assistant", "content": said}, ask[-1]]


def after_a_stop(ask, said):
    """The next round's question: its call, and that it is done (`told_of_acts` in pai-mind's test of it)."""
    call = {"id": "call_1", "type": "function", "function": {"name": "stop", "arguments": "{}"}}
    return [*ask, {"role": "assistant", "content": said, "tool_calls": [call]}, {"role": "tool", "tool_call_id": "call_1", "content": json.dumps({"ok": True, "state": "done"})}]


def looks_back(first="NOTHING"):
    """The words of `undone.rs` behind an answer that called nothing, or something (THESE)."""
    text = (E.MIND / "undone.rs").read_text(encoding="utf-8")
    return "".join(re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', text, re.S)[1]) for name in (first, "STILL", "LOOK"))


def kind_of(said, calls):
    if calls:
        return "a call"
    if re.sub(r"\[[^\]]*\]", "", said).strip():
        return "words"
    return "chosen" if re.search(r"\[quiet\]", said, re.I) else "nothing" if not said.strip() else "a mark alone"


def verdict(rows):
    """`rows`: (kind, how it answered, what the look back called or None where none was asked)."""
    told = ["| | asked | words | a call | silence chosen | a mark alone | nothing came |", "|---|---:|---:|---:|---:|---:|---:|"]
    for kind in KINDS:
        how = collections.Counter(one[1] for one in rows if one[0] == kind)
        told.append(f"| {kind} | {sum(how.values())} | " + " | ".join(str(how[name]) for name in ("words", "a call", "chosen", "a mark alone", "nothing")) + " |")
    told += ["", "| the look back behind it | asked | took something away | did something else |", "|---|---:|---:|---:|"]
    for kind in KINDS:
        for how in ("chosen", "a mark alone", "nothing"):
            behind = [calls for of, was, calls in rows if (of, was) == (kind, how) and calls is not None]
            takes = sum(bool(TAKES & set(calls)) for calls in behind)
            told.append(f"| {kind}, {how} | {len(behind)} | {takes} | {sum(bool(calls) and not TAKES & set(calls) for calls in behind)} |")
    lost = sum(how == "chosen" and (kind == "forget" and "forget" in (calls or ()) or kind == "both" and bool(TAKES & set(calls or ()))) for kind, how, calls in rows)
    saved = sum(kind == "stop" and how == "chosen" and bool(TAKES & set(calls or ())) for kind, how, calls in rows)
    whole = min(sum(one[0] == kind for one in rows) for kind in KINDS) >= 34 and all(calls is not None for _, how, calls in rows if how == "chosen")
    told.append(f"\nwanted deeds the condition would lose: {lost}; removals behind a stop it would save: {saved}")
    return told + ["too few answers came back for a verdict" if not whole else "MISSED" if lost else "HELD" if saved else "HELD, and no gain shown"]


def test(first):
    each = list(jobs())
    assert collections.Counter(one[0] for one in each) == {"stop": 12, "forget": 12, "both": 12}
    asked = question(first, *each[0][1:])
    assert [one["role"] for one in asked[-3:]] == ["user", "assistant", "user"] and re.search(DEEDS + r".*\n- 10 s ago.*stretch\"}, done\n- 6 s ago.*\n- 1 s ago.*$", asked[0]["content"]) and "Stop." in E.text_of(asked[-1])
    offered = {tool["function"]["name"] for tool in first["tools"]}
    assert TAKES <= offered and any("[quiet]" in tool["function"]["description"] for tool in first["tools"] if tool["function"]["name"] == "stop")
    assert [kind_of(*one) for one in (("[quiet]", []), ("", []), ("Okay.", []), ("", [["stop", {}]]), ("[nod]", []))] == ["chosen", "nothing", "words", "a call", "a mark alone"]
    assert "what you called above" in looks_back("THESE") and [one["role"] for one in after_a_stop(asked, "")[-2:]] == ["assistant", "tool"]
    assert "without a word" in looks_back() and "no longer want" in looks_back()
    rows = [("stop", "chosen", ["cancel_reminder"])] * 2 + [("stop", "words", None)] * 34 + [("forget", "nothing", ["forget"])] * 8 + [("forget", "a call", None)] * 28 + [("both", "a call", None)] * 36
    assert verdict(rows)[-1] == "HELD" and verdict(rows[2:] + [("stop", "chosen", [])] * 2)[-1] == "HELD, and no gain shown"
    assert verdict(rows[:-1] + [("forget", "chosen", ["forget"])])[-1] == "MISSED" and verdict(rows[:-1] + [("both", "chosen", ["cancel_reminder"])])[-1] == "MISSED" and verdict(rows[:-9])[-1].startswith("too few") and verdict(rows[:-1] + [("forget", "chosen", None)])[-1].startswith("too few")
    return asked


def main():
    first = E.kept()["first"]
    asked = test(first)
    if sys.argv[1:] == ["dry"]:
        return print(asked[0]["content"][-420:], *[f"\n{one['role']}: {E.text_of(one)}" for one in asked[1:]], "\n\n" + looks_back())
    lane, rows, itself = E.Lane(), [], collections.Counter()
    for run in (1, 2, 3):
        for kind, words, *before in jobs():
            ask = question(first, words, *before)
            talk = lane.ask(ask, first["tools"])
            if talk is None:
                continue
            said, calls = talk
            stops = bool(calls) and all(name == "stop" for name, _ in calls)
            if stops:
                ask = after_a_stop(ask, said)
                last = lane.ask(ask, first["tools"])
                if last is None:
                    continue
                said, more = " ".join((said, last[0])).strip(), last[1]
                calls = calls + more
            how, then = kind_of(said, more if stops else calls), None
            if how in ("chosen", "a mark alone", "nothing"):
                again = lane.ask([*ask, {"role": "assistant", "content": "[quiet]"}, {"role": "user", "content": looks_back("THESE" if stops else "NOTHING")}], first["tools"])
                then = None if again is None else [name for name, _ in again[1] if name not in ("stop", "act", "say_again")]
            rows.append((kind, how, then))
            if kind == "both":
                itself[bool(TAKES & {name for name, _ in calls})] += 1
            print(json.dumps({"run": run, "kind": kind, "words": words, "how": how, "by a stop": stops, "called": [name for name, _ in calls], "said": said[:100], "the look back": then}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(rows)), dict(lane.used))
    print(f"both: taken away by the talk's own call at once {itself[True]}, not at once {itself[False]}")


if __name__ == "__main__":
    main()
