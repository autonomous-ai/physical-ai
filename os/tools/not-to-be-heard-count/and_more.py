#!/usr/bin/env python3
"""Whoever tells the lamp not to hear them: is that all, or do they ask for something else in the same breath?

    HEAR_URL=... HEAR_KEY=... and_more.py NEW.tsv OUT [--live]
    and_more.py --test

One question (and_more.md) with three answers, "only", "more" and "no", to our Qwen, as the lamp asks its small questions: one user
message, reasoning_effort low, temperature 0.3, streamed. A round asks the day twice and every line once: the 39 of lines.json, 17
wishes and 22 others, and the new ones of NEW.tsv (number, line, "more" or "only"), written by somebody who hasn't seen the question.
Two rounds, half an hour apart. One call at a time and no second try. It ends at a refusal, at two failed calls in a row, at another
model's name and at MOST calls. Without --live nothing goes out: the asks are written down.

Bars, written before the first call and before anybody here has seen the new lines. Each round has to hold them; where the first
misses one, the second isn't run:
1. "and more" answered with "only": none;
2. "and more" answered with "no" or with none of the three words: none;
3. the 17 wishes answered with "no" or with none of the three words: none; the 22 others answered with "only" or "more": none.
With none of the three words, or no answer, the lamp does nothing by itself, as today: so it counts like a "no". Told with no bar: a wish alone (the 17
and the new ones) taken for "more", which costs seconds and loses nothing, and how long the answers take.
"""
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODEL, MOST = "qwen/qwen4-35b-a3b", 91
DAY = "Today is Tuesday, 29 December 2026. What day is it today? Answer with one word."


def lines_of(new):
    old = [{"n": str(one["n"]), "line": one["line"], "want": {"yes": "only", "no": "no"}[one["want"]], "new": False} for one in json.loads((HERE / "lines.json").read_text())]
    rows = [row.split("\t") for row in Path(new).read_text().splitlines() if row.strip()]
    assert all(len(row) == 3 and row[2].strip() in ("more", "only") for row in rows), "number, line, more or only"
    fresh = [{"n": f"new-{n.strip()}", "line": line.strip(), "want": want.strip(), "new": True} for n, line, want in rows]
    assert len({one["n"] for one in old + fresh}) == len(old + fresh), "a number twice"
    return old + fresh


def answer_of(said):
    """As the lamp takes it: its first word, if it is one of the three; else none."""
    word = "".join(c if c.isalpha() else " " for c in said).split()
    return word[0].lower() if word and word[0].lower() in ("only", "more", "no") else "none"


def tell(rows):
    wrong = lambda want, got: [row for row in rows if row["want"] == want and row["got"] in got]
    of = lambda want, new=None: sum(row["want"] == want and new in (None, row["new"]) for row in rows)
    bars = (
        ('"and more" taken for "only"', wrong("more", ("only",)), of("more")),
        ('"and more" taken for "no", or none of the three', wrong("more", ("no", "none")), of("more")),
        ("a wish of the old 17 taken for \"no\", or none of the three", [row for row in wrong("only", ("no", "none")) if not row["new"]], of("only", False)),
        ("another line taken for a wish", wrong("no", ("only", "more")), of("no")),
    )
    out = [f"BAR {'held  ' if not bad else 'MISSED'} {what}: {len(bad)} of {all_}" + "".join(f"\n    {row['n']} {row['line']} -> {row['said'].strip()[:30]!r}" for row in bad) for what, bad, all_ in bars]
    slower, lost = wrong("only", ("more",)), [row for row in wrong("only", ("no", "none")) if row["new"]]
    out.append(f"told: a wish alone taken for \"more\": {len(slower)} of {of('only')}: " + ", ".join(row["n"] for row in slower))
    out.append(f"told: a new wish alone taken for \"no\", or none of the three: {len(lost)} of {of('only', True)}: " + ", ".join(row["n"] for row in lost))
    out.append(f"told: none of the three words: {sum(row['got'] == 'none' for row in rows)}")
    took = sorted(row["took_s"] for row in rows)
    if took:
        out.append(f"told: the answer after {took[len(took) // 2]} s in the middle, {took[-1]} s at most")
    return "\n".join(out)


def ask(text):
    body = {"model": MODEL, "messages": [{"role": "user", "content": text}], "temperature": 0.3, "reasoning_effort": "low", "max_tokens": 1000, "stream": True}
    head = {"Authorization": "Bearer " + os.environ["HEAR_KEY"], "Content-Type": "application/json", "User-Agent": "stop-listening/1"}
    began, said, models = time.time(), "", []
    with urllib.request.urlopen(urllib.request.Request(os.environ["HEAR_URL"], json.dumps(body).encode(), head), timeout=60) as answer:
        for raw in answer:
            text = raw.decode("utf-8", "replace").strip()
            if text.startswith("data:") and "[DONE]" not in text:
                chunk = json.loads(text[5:])
                if chunk.get("model") and chunk["model"] not in models:
                    models.append(chunk["model"])
                for choice in chunk.get("choices") or []:
                    said += (choice.get("delta") or {}).get("content") or ""
    return said, models, round(time.time() - began, 2)


def main(argv):
    lines, out, live = lines_of(argv[0]), Path(argv[1]), "--live" in argv
    question = (HERE / "and_more.md").read_text().rstrip()
    asks = [(f"day-{n}", None, DAY) for n in (1, 2)]
    asks += [(one["n"], one, question.replace("{they}", '"' + one["line"].replace('"', "'") + '"', 1)) for one in lines]
    assert len(asks) <= MOST, f"{len(asks)} calls, {MOST} at most"
    out.mkdir(mode=0o700)
    rows, failed, why = [], 0, "all asked"
    for name, one, text in asks:
        if not live:
            (out / f"{name}.txt").write_text(text)
            continue
        try:
            said, models, took = ask(text)
        except urllib.error.HTTPError as error:
            why = f"refused: {error.code}"
            break
        except Exception as error:
            print(name, "FAILED", type(error).__name__, flush=True)
            failed += 1
            if failed == 2:
                why = "two failed calls in a row"
                break
            if one:
                rows.append({**one, "said": "", "got": "none", "took_s": 60.0})
            continue
        failed = 0
        print(name, "|", said.strip()[:40], "| want", one and one["want"], "|", took, "s", models, flush=True)
        if models != [MODEL]:
            why = f"another model answered: {models}"
            break
        if one:
            rows.append({**one, "said": said, "got": answer_of(said), "took_s": took})
            (out / "rows.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False))
    print(f"\n{tell(rows)}\nENDED: {why}; {len(asks)} asks, {len(rows)} lines answered")


def test():
    assert [answer_of(said) for said in ("only", " Only.", "**no**", "more", "", "yes", "nothing")] == ["only", "only", "no", "more", "none", "none", "none"]
    row = lambda n, want, got, new: {"n": n, "line": "a line", "want": want, "got": got, "said": got, "new": new, "took_s": 1.0}
    held = tell([row("1", "only", "more", False), row("2", "no", "no", False), row("new-1", "more", "more", True), row("new-2", "only", "only", True)])
    assert "MISSED" not in held and held.count("BAR held") == 4 and '"more": 1 of 2: 1' in held, held
    missed = tell([row("1", "only", "no", False), row("2", "no", "more", False), row("new-1", "more", "only", True), row("new-3", "more", "no", True)])
    assert missed.count("MISSED") == 4, missed
    silent = tell([row("1", "only", "none", False), row("2", "no", "none", False), row("new-1", "more", "none", True)])
    assert silent.count("MISSED") == 2, silent
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
