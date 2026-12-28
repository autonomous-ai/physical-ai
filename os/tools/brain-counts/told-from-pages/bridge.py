#!/usr/bin/env python3
"""The find is written 4.0 s after the question, and its turn is asked for at 5.9 (`seconds.py`, #13080). By the design it is asked for at once where all the lamp said is that it looks, and behind the
end of any answer with words of the model's own. Which of the two were these, and what did it say?

    bridge.py RECORD BUS --from "2026-12-29 02:00" --to "2026-12-29 02:33"        as `seconds.py` takes them
    bridge.py --test

For each look-up: `call`, the words are the call's own `say`; `model`, the model wrote words beside or before it. How many words, when the find was whole, and how long after that its turn was asked for
and the bridge was over. The words are the lamp's own, said to questions that are made up; nobody else's are printed.

**What follows, said before any run:**
- mostly `model`, and the turn waits for its end: the words don't answer, and the program can't tell. Then it's a question of what the call is told to say, or of who knows that they are no answer
- mostly `call`, and the turn still waits half a second or more: something else in `pai-mind` holds it, a fault against its own design, and I look for it there
- the turn is asked for at once, and the bridge is long: the break between its sentences comes late, and it is about how long it speaks"""
import json
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import seconds as S  # noqa: E402


def said(record, since, until):
    """By the end of each first answer to a line that called `web_search`: whose words the bridge has, and them. Not those of a turn that tells a find and looks once more."""
    out, talks = {}, set()
    for row in S.with_me.rows(record):
        if row.get("what") == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") == "line":
            talks.add(row.get("id"))
        if row.get("what") != "answered" or row.get("id") not in talks or not since <= row.get("at_ms", 0) < until:
            continue
        calls = S.with_me.of(row, "words", "calls") or []
        look = next((call for call in calls if (call.get("name") or (call.get("function") or {}).get("name")) == "web_search"), None)
        if look is None:
            continue
        given = look.get("args") or look.get("arguments") or (look.get("function") or {}).get("arguments") or {}
        given = json.loads(given) if isinstance(given, str) else given
        text = (S.with_me.of(row, "words", "text") or "").strip()
        out[row["at_ms"]] = ("model", text) if text else ("call", (given.get("say") or "").strip())
    return out


def main(argv):
    ask = S.argparse.ArgumentParser(description=__doc__, formatter_class=S.argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("bus", nargs="+")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    args = ask.parse_args(argv)
    since, until = (S.datetime.datetime.fromisoformat(one).replace(tzinfo=S.ZONE).timestamp() * 1000 for one in (args.since, args.until))
    rows = sorted((row for name in args.bus for row in S.bus(name) if since <= row[0] < until), key=lambda row: row[0])
    show(S.read(args.record, rows, since, until), said(args.record, since, until))


def show(looks, words):
    whose = [words[at] for at in sorted(words)]
    if len(whose) != len(looks):
        print(f"{len(looks)} look-ups with their times, {len(whose)} with their words: not to be told which is which, so here are the words alone\n")
        return print("\n".join(f"  {by:5} {text}" for by, text in whose))
    pairs = list(zip(looks, whose))
    print("| the bridge is | of | words, middle | whole -> turn asked for, middle | nine in ten | whole -> the bridge is over | begins -> over |\n|---|---:|---:|---:|---:|---:|---:|")
    asked = "turn, act/request is there"
    for name in ("call", "model"):
        some = [(one, text) for one, (by, text) in pairs if by == name]
        gap = lambda a, b: [one[b] - one[a] for one, _ in some if a in one and b in one]
        waits = gap("whole", asked)
        lengths = sorted(len(text.split()) for _, text in some)
        print(f"| {name} | {len(some)} | {lengths[len(lengths) // 2] if lengths else '–'} | {S.middle(waits):.2f} | {S.middle(waits, 0.9):.2f} | {S.middle(gap('whole', 'voice ends')):.2f} | {S.middle(gap('voice begins', 'voice ends')):.2f} |")
    print("\neach: whose, whole, turn asked for, the bridge begins, is over, the find is heard, what it said")
    for one, (by, text) in pairs:
        print(f"  {by:5}", " ".join(f"{one[name] / 1000:5.1f}" if name in one else "    –" for name in ("whole", asked, "voice begins", "voice ends", S.HEARD)), "", text)


def test():
    t = 1_798_484_400_000
    note = {"role": "user", "content": S.NOTE + ' "q".'}
    row = lambda what, name, at, facts, words: {"what": what, "id": name, "at_ms": t + at, "facts": facts, "words": words}
    record, host = [], 7_000
    rows = [(t + 200, "act/progress", {"at_us": (t + 200 - host) * 1000, "id": "x"})]
    for n, (text, say) in enumerate((("", "Let me look."), ("I'll check that for you.", "One second."))):
        at = n * 20_000
        record += [row("asked", f"d-{n}", at + 900, {"round": 1, "cause": "line", "cause_id": f"l-{n}"}, {"messages": [{"role": "user", "content": "x"}]}),
                   row("answered", f"d-{n}", at + 1900, {"first_ms": 700, "took_ms": 1000}, {"text": text, "calls": [{"name": "web_search", "args": {"say": say}}]}),
                   row("asked", f"e-{n}", at + 2700, {"round": 1}, {"messages": [note]}), row("answered", f"e-{n}", at + 4000, {"first_ms": 600, "took_ms": 1300}, {"text": "y", "calls": [{"name": "web_search", "args": {"say": "Again."}}] * n})]
        rows += [(t + at + 300, "hearing/line", {"line": f"l-{n}", "final": True, "start_us": (t + at - 2000 - host) * 1000, "sound": {"for_ms": 2000}}), (t + at + 2100, "voice/state", {"state": "speaking"}),
                 (t + at + 4100 + n * 2000, "act/request", {"id": f"found-{n}"}), (t + at + 6500, "voice/state", {"state": "listening"})]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in record), encoding="utf-8")
        words = said(folder, t - 1000, t + 60_000)
        looks = S.read(folder, sorted(rows, key=lambda one: one[0]), t - 3000, t + 60_000)
    assert [words[at] for at in sorted(words)] == [("call", "Let me look."), ("model", "I'll check that for you.")], words
    assert [one["turn, act/request is there"] - one["whole"] for one in looks] == [100, 2100], looks
    show(looks, words)
    print("the script's own test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
