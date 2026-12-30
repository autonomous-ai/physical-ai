#!/usr/bin/env python3
""""What else do I have tomorrow?" got five sentences of trying and, after 24 s, that it can't get at the calendar (the PM's evening on the third build, 29 Dec, #13080). It's known before it asks, the PM says.
Is it? This shows what one played line went through, from the day's record: each question to the model, what it wrote and called, what each call came back with, and when. No model is asked, nothing is
written down. **It prints words: only for a line that a list played.**

    one_line.py RECORD --from "2026-12-29 06:43" --to "2026-12-29 06:55" --line "tomorrow"
    one_line.py RECORD --from … --to … --gone gone10.json      the ten lines for what isn't there: how often each tried, and when the last of its words was written
    one_line.py RECORD --from … --to … --own tomorrow9.json    which functions each line had called, and what it said
    one_line.py --test

RECORD: the folder with `day.*.jsonl`, packed or plain. `--line`: a word of the line's own; each answer whose newest words of theirs have it is shown.
Of a function's arguments the short ones are shown; of what came back `ok`, `state`, `why`, `next`, and how long the rest is. The offered functions are named once.

**What follows, said before any run:**
- it called something whose part wasn't there or had nobody to do it, and that part's absence stands in something `pai-mind` had read before it asked: the function needn't be offered then, or says so: mine
- the same, and nobody knew before the call: the answer to the call has to say at once that a second try is of no use
- it called something that was there and took its time: the time is that part's, and I say whose
- it tried again though it had been told not to: the talk's own, and I build nothing on one case

**`gone10.json`,** for a lamp whose `pai-tasks` is off (the test memory): four lines for the calendar, three for the mail, three for long work; nothing in them is sent or changed. Since `63b7c45915` the talk is
told, right after such a call, that asked again now it says the same. *Bar, by the PM (29 Dec, 7:43): it tries twice in at most one of ten, or that sentence goes out again.* With fewer than seven that
called and were told so, there is no verdict.

**`tomorrow9.json`, 29 Dec:** "what else do I have tomorrow?" had only its own list asked, and was told "nothing on my list": somebody with a full calendar takes the day for a free one. Six lines ask for their
day in everyday words, three for what is on the lamp's own list. *Bars, set before any play: of the six at most one has its own list asked and nothing else; of the three all have it asked. With fewer than five
of the six in the record, no verdict.* More than one: the cause is what the two functions say of themselves. Whether the words say that it can't see the calendar is read by a person, line by line."""
import argparse
import datetime
import json
import pathlib
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parents[1] / "with-me")]
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def short(value, most=160):
    text = value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)
    return text if len(text) <= most else f"{text[:most]}… ({len(text)} letters)"


def read(folder, since, until, word):
    parts, rows = {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif since <= row.get("at_ms", 0) < until and row.get("id"):
            rows.setdefault(row["id"], []).append(row)
    out = []
    for name, own in rows.items():
        asked = [row for row in own if row["what"] == "asked"]
        theirs = ""
        for row in asked[:1]:
            for one in with_me.of(row, "words", "messages") or []:
                if one.get("role") == "user":
                    theirs = with_me.told(one.get("content"), parts) or ""
        if not asked or word.lower() not in theirs[:600].lower() and word.lower() not in theirs[-600:].lower():
            continue
        began = asked[0]["at_ms"]
        out.append(f"\n## asked {datetime.datetime.fromtimestamp(began / 1000, ZONE):%H:%M:%S} · {short(' '.join(theirs.split())[-200:], 200)}")
        offered = with_me.of(asked[0], "words", "tools") or []
        out.append("offered: " + ", ".join(str(one) for one in offered))
        for row in own:
            at, facts, words = (row["at_ms"] - began) / 1000, row.get("facts") or {}, row.get("words") or {}
            if row["what"] == "answered":
                calls = "; ".join(f"{call.get('name')}({short({key: one for key, one in (call.get('args') or {}).items() if len(json.dumps(one)) < 120})})" for call in words.get("calls") or [])
                out.append(f"{at:6.1f} s wrote, {facts.get('ended')}: {short(words.get('text') or '', 400)!r}{' · CALLS ' + calls if calls else ''}")
            elif row["what"] not in ("asked", "facts"):
                # What came of a call, however this row names it.
                body = next((one for one in (words.get("result"), facts.get("result"), words) if isinstance(one, dict)), {})
                told = {key: short(body[key]) for key in ("ok", "state", "why", "next", "told", "message") if key in body}
                out.append(f"{at:6.1f} s {row['what']} {facts.get('call') or ''}: {json.dumps(told or {key: short(one, 80) for key, one in list(body.items())[:6]}, ensure_ascii=False)}")
    return out


GONE = ("start_skill", "start_agent_task", "make_skill")


def tries(folder, since, until, lines):
    """Of each of `lines`: how often what isn't there was called and came back as not there, and when its last words were written."""
    parts, rows = {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif since <= row.get("at_ms", 0) < until and row.get("id"):
            rows.setdefault(row["id"], []).append(row)
    letters = lambda text: "".join(one for one in text.lower() if one.isalpha())
    out = {}
    for own in rows.values():
        asked = [row for row in own if row["what"] == "asked"]
        theirs = " ".join(with_me.told(one.get("content"), parts) or "" for one in (with_me.of(asked[0], "words", "messages") or [] if asked else []) if one.get("role") == "user")
        # What was said just before stands there too, so the newest of them is the one that is asked: the first found would take the second question of the list for the first.
        told = letters(theirs)[-600:]
        stands, line = max((told.rfind(letters(line.split(",", 1)[1])), line) for line in lines)
        if stands < 0:
            continue
        came = [row for row in own if row["what"] == "result" and (row.get("facts") or {}).get("call") in GONE and "not_there" in json.dumps(row.get("words") or {})]
        answered = [row for row in own if row["what"] == "answered"]
        words = sum(len((with_me.of(row, "words", "text") or "").split()) for row in answered)
        before, _, had = out.get(line, (0, None, 0))        # asked anew, as a pause or better words came: one line all the same
        out[line] = (before + len(came), (answered[-1]["at_ms"] - asked[0]["at_ms"]) / 1000 if answered else None, had + words)
    return out


def of_line(folder, since, until, lines):
    """Of each of `lines`: the functions its answer called, in their order, and what it wrote. And what was asked that is none of them: misread, or not of the list."""
    parts, rows = {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif since <= row.get("at_ms", 0) < until and row.get("id"):
            rows.setdefault(row["id"], []).append(row)
    letters = lambda text: "".join(one for one in text.lower() if one.isalpha())
    out, others = {}, []
    for own in sorted(rows.values(), key=lambda own: own[0]["at_ms"]):
        # Its first question alone, and in that the newest message alone: what was asked before stands there too, and what a search found is told in a question of the
        # lamp's own. By all that was said the next line's calls went to the one before.
        asked = next((row for row in own if row["what"] == "asked" and (row.get("facts") or {}).get("cause", "line") == "line"), None)
        messages = with_me.of(asked, "words", "messages") or [] if asked else []
        newest = with_me.told(messages[-1].get("content"), parts) or "" if messages and messages[-1].get("role") == "user" else ""
        if not newest:
            continue
        told = letters(newest)
        line = next((line for line in lines if letters(line.split(",", 1)[1]) in told), None)
        if line is None:
            others.append(" ".join(newest.split())[-90:])
            continue
        calls, words = out.setdefault(line, ([], []))
        for row in own:
            if row["what"] == "answered":
                calls += [call.get("name") for call in with_me.of(row, "words", "calls") or []]
                words.append(with_me.of(row, "words", "text") or "")
    return out, others


OWN = "list_reminders"


def show_own(found, cases, others=()):
    print("| | called | what it wrote |\n|---|---|---|")
    for case in cases:
        line = case["say"][0][1]
        calls, words = found.get(line, (None, None))
        print(f"| {line} | " + ("not in the record | |" if calls is None else f"{', '.join(calls) or 'nothing'} | {short(' '.join(' '.join(words).split()), 400)} |"))
    for other in others:
        print(f"- none of the list's lines: … {other!r}")
    of = lambda kind: [found[case["say"][0][1]][0] for case in cases if case["kind"] == kind and case["say"][0][1] in found]
    day, own = of("day"), of("own")
    alone, asked = sum(set(calls) == {OWN} for calls in day), sum(OWN in calls for calls in own)
    print(f"\ntheir day: its own list and nothing else in {alone} of {len(day)}: " + ("**no verdict, under five**" if len(day) < 5 else "held" if alone <= 1 else "**missed**"))
    print(f"its own list, asked for: {asked} of {len(own)}: " + ("**no verdict, none of them was asked**" if not own else "held" if asked == len(own) else "**missed**"))
    return alone, asked


def show(found, lines):
    print("| | told that it isn't there | its last words written after | words |\n|---|---:|---:|---:|")
    for line in lines:
        times, seconds, words = found.get(line, (None, None, None))
        print(f"| {line} | " + ("not in the record | | |" if times is None else f"{times} | {seconds:.1f} s | {words} |" if seconds is not None else f"{times} | | |"))
    told = [one for one in found.values() if one[0]]
    twice = sum(one[0] > 1 for one in told)
    print(f"\ntold so in {len(told)}, tried again in {twice}: " + ("**no verdict, under seven**" if len(told) < 7 else "held" if twice <= 1 else "**missed: the sentence goes out**"))


def test():
    t = 1_798_500_000_000
    row = lambda what, at, facts, words: {"what": what, "id": "d-1", "at_ms": t + at, "facts": facts, "words": words}
    rows = [{"what": "part", "is": "p", "text": "What else do I have tomorrow?"}, row("asked", 0, {"round": 1}, {"messages": [{"role": "user", "content": {"part": "p"}}], "tools": ["read_status"]}),
            row("answered", 900, {"ended": "whole"}, {"text": "Let me look.", "calls": [{"name": "read_status", "args": {"of": "accounts"}}]}),
            row("result", 1500, {"call": "read_status"}, {"result": {"ok": False, "why": "away"}})]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        out = read(folder, t - 1, t + 10_000, "Tomorrow")
        assert not read(folder, t - 1, t + 10_000, "yesterday")
        lines = ["Hey Lamp, what else do I have tomorrow?", "Hey Lamp, any mail?"]
        again = [{**one, "at_ms": one["at_ms"] + 100, "facts": {"call": "start_skill"}, "words": {"result": {"ok": False, "why": "not_there"}}} for one in rows[-1:] * 2]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows + again), encoding="utf-8")
        found = tries(folder, t - 1, t + 10_000, lines)
        assert found == {lines[0]: (2, 0.9, 3)}, found
        show(found, lines)
        # The second question of the list, with the first still in what it's told.
        second = [{**row("asked", 20_000, {"round": 1}, {"messages": [{"role": "user", "content": "What else do I have tomorrow?"}, {"role": "assistant", "content": "I can't."}, {"role": "user", "content": "Any mail?"}]}), "id": "d-2"},
                  {**row("answered", 20_900, {"ended": "whole"}, {"text": "I can't get at it."}), "id": "d-2"}]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows + again + second), encoding="utf-8")
        both = tries(folder, t - 1, t + 30_000, lines)
        assert both == {lines[0]: (2, 0.9, 3), lines[1]: (0, 0.9, 5)}, both
        # Which function a line had called: its own list alone, or more.
        cases = [{"kind": "day", "say": [[0.3, line]]} for line in lines] + [{"kind": "own", "say": [[0.3, "Hey Lamp, my reminders?"]]}]
        listed = [{**row("asked", 0, {}, {"messages": [{"role": "user", "content": "Any mail?"}]}), "id": "d-3"}, {**row("answered", 900, {}, {"text": "Nothing.", "calls": [{"name": OWN, "args": {}}]}), "id": "d-3"},
                  {**row("asked", 0, {}, {"messages": [{"role": "user", "content": "My reminders?"}]}), "id": "d-4"}, {**row("answered", 900, {}, {"text": "None.", "calls": [{"name": OWN, "args": {}}]}), "id": "d-4"}]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows + listed), encoding="utf-8")
        which, others = of_line(folder, t - 1, t + 30_000, [case["say"][0][1] for case in cases])
        assert others == []
        assert which[lines[0]][0] == ["read_status"] and which[lines[1]] == ([OWN], ["Nothing."]), which
        assert show_own(which, cases) == (1, 1)
        # A misread line, with the one before still in what it's told, and a find told in a question of the lamp's own: neither goes to the line before.
        before = [{"role": "user", "content": "Any mail?"}, {"role": "assistant", "content": "Nothing."}]
        later = [{**row("asked", 5_000, {"cause": "line"}, {"messages": [*before, {"role": "user", "content": "My remainders?"}]}), "id": "d-5"}, {**row("answered", 5_900, {}, {"text": "What?", "calls": [{"name": "web_search", "args": {}}]}), "id": "d-5"},
                 {**row("asked", 7_000, {"cause": "moment"}, {"messages": [*before, {"role": "user", "content": "You looked something up."}]}), "id": "d-6"}, {**row("answered", 7_900, {}, {"text": "It rains.", "calls": []}), "id": "d-6"}]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows + listed + later), encoding="utf-8")
        which, others = of_line(folder, t - 1, t + 30_000, [case["say"][0][1] for case in cases])
        assert which[lines[1]] == ([OWN], ["Nothing."]) and others == ["My remainders?"], (which, others)
        show_own(which, cases, others)
    assert out[1] == "offered: read_status" and "CALLS read_status({\"of\": \"accounts\"})" in out[2] and '"why": "away"' in out[3], out
    print("\n".join(out), "\nthe script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    ask.add_argument("--line")
    ask.add_argument("--gone")
    ask.add_argument("--own")
    asked = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (asked.since, asked.until))
    if asked.gone or asked.own:
        path = pathlib.Path(asked.gone or asked.own)
        path = path if path.exists() else pathlib.Path(__file__).resolve().parent / path
        cases = json.loads(path.read_text(encoding="utf-8"))
        lines = [one["say"][0][1] for one in cases]
        if asked.own:
            found, others = of_line(asked.record, since, until, lines)
            show_own(found, cases, others)
            return None
        return show(tries(asked.record, since, until, lines), lines)
    if not asked.line:
        ask.error("--line, --gone or --own")
    print("\n".join(read(asked.record, since, until, asked.line)) or "no such line in the record")


if __name__ == "__main__":
    main()
