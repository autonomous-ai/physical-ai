#!/usr/bin/env python3
""""What else do I have tomorrow?" got five sentences of trying and, after 24 s, that it can't get at the calendar (the PM's evening on the third build, 29 Dec, #13080). It's known before it asks, the PM says.
Is it? This shows what one played line went through, from the day's record: each question to the model, what it wrote and called, what each call came back with, and when. No model is asked, nothing is
written down. **It prints words: only for a line that a list played.**

    one_line.py RECORD --from "2026-12-29 06:43" --to "2026-12-29 06:55" --line "tomorrow"
    one_line.py --test

RECORD: the folder with `day.*.jsonl`, packed or plain. `--line`: a word of the line's own; each answer whose newest words of theirs have it is shown.
Of a function's arguments the short ones are shown; of what came back `ok`, `state`, `why`, `next`, and how long the rest is. The offered functions are named once.

**What follows, said before any run:**
- it called something whose part wasn't there or had nobody to do it, and that part's absence stands in something `pai-mind` had read before it asked: the function needn't be offered then, or says so: mine
- the same, and nobody knew before the call: the answer to the call has to say at once that a second try is of no use
- it called something that was there and took its time: the time is that part's, and I say whose
- it tried again though it had been told not to: the talk's own, and I build nothing on one case"""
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
    assert out[1] == "offered: read_status" and "CALLS read_status({\"of\": \"accounts\"})" in out[2] and '"why": "away"' in out[3], out
    print("\n".join(out), "\nthe script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    ask.add_argument("--line", required=True)
    asked = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (asked.since, asked.until))
    print("\n".join(read(asked.record, since, until, asked.line)) or "no such line in the record")


if __name__ == "__main__":
    main()
