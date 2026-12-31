#!/usr/bin/env python3
"""Why didn't an answer of our Qwen end whole? 14 of its minutes in an hour went to such answers, and at 17:00 on 31 December 49 of 344 looks, for 16 of 335 at 13:30 (tests-9674, 8253910509 on #13331). By the thinking's own day's record; no model asked.

    python3 -B why_broken.py --day FOLDER --from "2026-12-31 17:00" --to "2026-12-31 18:00"
    python3 -B why_broken.py --test

For each kind of question: how many ended how, the row's own `why`, the seconds they took, whether a first word had come, and in how many minutes of the time they lie.
**What follows, said before any run.** A look is never let go by the thinking with a row of its own: it ends whole, or `failed`, as no first word came in 20 s, the line broke or the server said no (`stream.rs`, `whole`).
- *Most of the failed looks have no first word, and lie close together:* the servers were too busy just then. Nothing to mend in a look; it's the servers' to say, and the hour isn't to be compared by its minutes.
- *A first word had come, and it broke:* the line, or a limit of ours. To be looked at by its `why`.
- *Spread evenly over the hour and one `why`:* a fault of ours, to be mended.
**Would they have come?** Nobody gets more than 8 s for a first word (`pai_mind::model::FIRST_WITHIN`, made for somebody who stands before a silent lamp), though a look allows itself 20 (`describe::WITHIN`). So: of the looks that were still without a word after 6 s, how many had it by 8 s.
*Half or more: they were on their way, and a look, which nobody waits for, may be given its own 20 s; worth a play. Under a fifth: they wouldn't have come, and it stays. Fewer than ten that waited 6 s: no verdict.*
**No word of an answer is printed;** of a `why` its first words up to a colon, a bracket or a quote, with every number as N."""
import argparse, collections, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me"), str(HERE)]
import with_me  # noqa: E402
from why_a_look import ms  # noqa: E402



def kind(name, facts):
    behind = name.rsplit("-", 1)[-1]
    return "a look" if behind == "look" else "a face" if behind == "face" else "the skill question" if behind == "fits" or facts.get("cause") == "skills" else "a thought or another"


def plain(why):
    """A reason as the program says it, without what a server may have added."""
    said = re.split(r"[:({\[\"'<]", str(why or "no reason in the row"), maxsplit=1)[0]
    return re.sub(r"\d+", "N", said).strip()[:60] or "no reason in the row"


def count(folder, since, until):
    """{(kind, how it ended, why): [(when, seconds, a first word came)]} and how many of each kind were asked"""
    asked, rows, all_ = {}, [], collections.Counter()
    for row in with_me.rows(folder):
        facts, name = row.get("facts") or {}, str(row.get("id"))
        if row.get("what") == "asked" and isinstance(row.get("at_ms"), (int, float)) and since <= row["at_ms"] < until:
            asked.setdefault(name, (row["at_ms"], kind(name, facts)))
        elif row.get("what") == "answered":
            rows.append((name, facts, row))
    out = collections.defaultdict(list)
    for at, one in asked.values():
        all_[one] += 1
    for name, facts, row in rows:
        if name in asked and facts.get("ended") not in ("whole", "stop", None, True):
            at, one = asked[name]
            out[one, str(facts["ended"])[:20], plain(with_me.of(row, "words", "why"))].append((at, (facts.get("took_ms") or 0) / 1000, facts.get("first_ms") is not None))
    return out, all_


def show(found, since):
    out, asked = found
    print("| the question | ended | why | how many | s in all, the middle | a first word had come | in how many minutes, most in one |\n|---|---|---|---:|---:|---:|---:|")
    for (one, how, why), rows in sorted(out.items(), key=lambda x: (x[0][0], -len(x[1]))):
        took = sorted(row[1] for row in rows)
        minutes = collections.Counter(int((at - since) // 60_000) for at, _, _ in rows)
        print(f"| {one}, of {asked[one]} | {how} | {why} | **{len(rows)}** | {sum(took):.0f}, {took[len(took) // 2]:.1f} | {sum(row[2] for row in rows)} | {len(minutes)}, {max(minutes.values())} |")
    by = collections.Counter()
    for (one, _, _), rows in out.items():
        for at, _, _ in rows:
            by[int((at - since) // 600_000)] += 1
    print("\nall of them by ten minutes of the time: " + " · ".join(f"{part * 10}: {n}" for part, n in sorted(by.items())))


def tail(folder, since, until):
    """For the looks: how many were still without a first word after so many seconds, and how many of those had it a second later."""
    asked, firsts = set(), {}
    for row in with_me.rows(folder):
        facts, name = row.get("facts") or {}, str(row.get("id"))
        if row.get("what") == "asked" and kind(name, facts) == "a look" and isinstance(row.get("at_ms"), (int, float)) and since <= row["at_ms"] < until:
            asked.add(name)
        elif row.get("what") == "answered":
            firsts[name] = facts.get("first_ms")
    firsts = [firsts[name] for name in asked if name in firsts]
    waits = lambda s: sum(first is None or first >= s * 1000 for first in firsts)  # noqa: E731
    print("\n| a look without a word after | " + " | ".join(f"{s} s" for s in range(1, 9)) + " |\n|---|" + "---:|" * 8)
    print("| of " + str(len(firsts)) + " | " + " | ".join(str(waits(s)) for s in range(1, 9)) + " |")
    late, came = waits(6), waits(6) - waits(8)
    print(f"\n**{came} of the {late} still waiting after 6 s had their first word by 8 s: " + ("no verdict, too few" if late < 10 else "worth a play" if came * 2 >= late else "they wouldn't have come" if came * 5 < late else "nothing said") + ".**")


def test():
    import contextlib, io  # noqa: E401
    base = ms("2026-12-31 17:00")
    ask = lambda n, s: {"what": "asked", "id": n, "at_ms": base + s * 1000, "facts": {}}  # noqa: E731
    end = lambda n, how, took, why=None, **f: {"what": "answered", "id": n, "at_ms": 0, "facts": {"ended": how, "took_ms": took, **f}, "words": {"text": None, "why": why}}  # noqa: E731
    rows = [ask("1-look", 1), end("1-look", "whole", 2000, first_ms=5), ask("2-look", 61), end("2-look", "failed", 20000, "no word in time"), ask("3-look", 62), end("3-look", "failed", 20000, "no word in time"),
            ask("4-look", 900), end("4-look", "failed", 900, "status 503: {\"secret\": 1}", first_ms=4), ask("5-face", 5), end("5-face", "failed", 100, None), ask("6-look", 9000), end("6-look", "failed", 1, "late")]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows))
        show(count(folder, base, base + 3_600_000), base)
        late = [ask(f"{n}-look", 1300 + n) for n in range(20, 32)] + [end(f"{n}-look", "whole", 9000, first_ms=6500) if n < 27 else end(f"{n}-look", "failed", 8000, "no first word") for n in range(20, 32)]
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in late))
        tail(folder, base, base + 3_600_000)
    said = out.getvalue()
    for want in ("| a look, of 4 | failed | no word in time | **2** | 40, 20.0 | 0 | 1, 2 |", "| a look, of 4 | failed | status N | **1** | 1, 0.9 | 1 | 1, 1 |", "| a face, of 1 | failed | no reason in the row | **1** |", "0: 3 · 10: 1"):
        assert want in said, (want, said)
    assert "| of 12 | 12 | 12 | 12 | 12 | 12 | 12 | 5 | 5 |" in said and "**7 of the 12 still waiting after 6 s had their first word by 8 s: worth a play.**" in said, said
    assert "secret" not in said and "late" not in said, said
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    args = ask.parse_args()
    show(count(args.day, ms(args.since), ms(args.until)), ms(args.since))
    tail(args.day, ms(args.since), ms(args.until))


if __name__ == "__main__":
    main()
