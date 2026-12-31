#!/usr/bin/env python3
"""The transcriber wrote words and the sound model heard no speech: 636 of 3,649 rows of a night (tests-9674, #13331, 8246138009). What does the lamp do with such a line? (the PM, 8246307921, 4)

    python3 -B -I words_from_nobody.py [--from HH:MM --to HH:MM] BUS...      a day's folder; ears/classes hearing/line call/verdict mind/decision; no model, no word printed
    python3 -B -I words_from_nobody.py --test

By the code of `ecb799f106`: the ear asks `pai-ears` of each line how sure it is that a person speaks (`person_sure`). Only where a noise is the likelier may `pai-mind`'s judge say "nobody" at all (`for_me.rs`, `OR_NOBODY`). Where it does, `pai-world` and
`pai-thought` take the line as if it had never come. Where it doesn't, somebody has spoken. So what counts is how many lines without speech get past that word.
Counted are lines that are over and had words, each once, by its best reading. Speech beside it: `ears/classes` at 0.5 and more, the lamp itself not speaking, from its beginning to 3 s behind its end; 'not told' where no scored message lies there.
**Bar, set before any run,** for lines with no speech beside them: at most one in ten taken for the lamp's, and at most one in four told on as somebody's (a person, a phone, themselves, a pet, not known). Both held: nothing is built. Under 20 such
lines: no verdict."""
import argparse, bisect, collections, datetime, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("ears/classes", "hearing/line", "call/verdict", "mind/decision")
BESIDE = ("speech beside it", "no speech beside it", "not told")
NOBODY, SOMEBODY = ("nobody", "own"), ("person", "phone", "self", "pet", "not_known")
BEHIND_MS = 3_000


def lay_out(bus):
    bus = sorted(bus, key=lambda row: row[0])
    ears = [(at, body["scores"].get("speech", 0) >= 0.5 and body.get("own_voice") != "present") for at, topic, body in bus if topic == "ears/classes" and body.get("status") == "scored"]
    moments, lines = [at for at, _ in ears], {}
    for at, topic, body in bus:
        if topic == "hearing/line" and body.get("final") and body.get("line") and body.get("opened") != "typed":
            one = lines.setdefault(body["line"], {"at": at, "words": False, "sure": None, "to": None, "ours": None, "said": False, "ms": 0})
            one["words"] = bool(body.get("words")) if body.get("again") != "coming" or body.get("words") else one["words"]
            one["sure"] = body.get("person_sure", one["sure"])
            one["ms"] = max(one["ms"], (body.get("sound") or {}).get("for_ms") or 0)
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            lines[body["line"]].update(ours=bool((body.get("called") or {}).get("open")), to=body.get("said_to"))
        elif topic == "mind/decision" and body.get("cause") == "line" and body.get("said"):
            for line in (body.get("cause_id"), *(body.get("also") or [])):
                if line in lines:
                    lines[line]["said"] = True
    out = []
    for one in lines.values():
        if not one["words"]:
            continue
        near = ears[bisect.bisect_left(moments, one["at"] - one["ms"] - 2_000): bisect.bisect_right(moments, one["at"] + BEHIND_MS)]
        one["beside"] = BESIDE[2] if not near else BESIDE[0] if any(speech for _, speech in near) else BESIDE[1]
        out.append(one)
    return out


def became(one):
    if one["ours"]:
        return "the lamp's"
    if one["ours"] is None:
        return "never judged"
    return "nobody's" if one["to"] in NOBODY else "a radio's" if one["to"] == "radio" else "somebody's"


KINDS = ("the lamp's", "somebody's", "a radio's", "nobody's", "never judged")


def report(lines, out=print):
    out("| lines with words | in all | " + " | ".join(KINDS) + " | answered aloud |\n|---|---:|" + "---:|" * (len(KINDS) + 1))
    for beside in BESIDE:
        its = [one for one in lines if one["beside"] == beside]
        kinds = collections.Counter(map(became, its))
        out(f"| {beside} | {len(its)} | " + " | ".join(str(kinds[kind]) for kind in KINDS) + f" | {sum(one['said'] for one in its)} |")
    none = [one for one in lines if one["beside"] == BESIDE[1]]
    out("\n| no speech beside it, and by the ear's own word | lines | nobody's | the lamp's | somebody's |\n|---|---:|---:|---:|---:|")
    for name, those in (("a noise is likelier", lambda sure: sure is not None and sure < 50), ("a person is likelier", lambda sure: sure is not None and sure >= 50), ("it didn't say", lambda sure: sure is None)):
        its = [one for one in none if those(one["sure"])]
        kinds = collections.Counter(map(became, its))
        out(f"| {name} | {len(its)} | {kinds[KINDS[3]]} | {kinds[KINDS[0]]} | {kinds[KINDS[1]]} |")
    if len(none) < 20:
        return out(f"\n**under 20 lines without speech: no verdict ({len(none)})**")
    ours, theirs = (sum(became(one) == kind for one in none) for kind in KINDS[:2])
    good = 10 * ours <= len(none), 4 * theirs <= len(none)
    out(f"\nof {len(none)} without speech: the lamp's **{ours}**, told on as somebody's **{theirs}**\n\n**" + ("held: nothing is built" if all(good) else "missed: " + " and ".join(name for name, held in zip(("taken for the lamp's", "told on as somebody's"), good) if not held)) + "**")


def test():
    ear = lambda at, speech, own="clear": (at, "ears/classes", {"status": "scored", "own_voice": own, "scores": {"speech": speech}})
    line = lambda at, name, words="a secret", **more: (at, "hearing/line", {"line": name, "final": True, "words": words, "sound": {"for_ms": 600}, **more})
    verdict = lambda at, name, is_open, to=None: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": is_open}, "said_to": to})
    rows = [ear(1_000, 0.9), line(1_500, "a", person_sure=90), verdict(1_600, "a", False, "person"),
            ear(20_000, 0.1), ear(20_500, 0.9, "present"), line(21_000, "b", person_sure=10), verdict(21_100, "b", False, "nobody"),
            ear(40_000, 0.2), line(40_500, "c", person_sure=70), verdict(40_600, "c", False, "person"), line(41_000, "c", again="better", person_sure=70),
            ear(60_000, 0.2), line(60_500, "d"), verdict(60_600, "d", True), (60_700, "mind/decision", {"cause": "line", "cause_id": "d", "said": True}),
            line(90_000, "e"), line(100_000, "f", words=None), ear(100_100, 0.1), ear(120_000, 0.1), line(120_100, "g"), line(120_500, "g", words=None, again="none")]
    lines = lay_out(rows)
    assert [(one["beside"], became(one)) for one in lines] == [(BESIDE[0], "somebody's"), (BESIDE[1], "nobody's"), (BESIDE[1], "somebody's"), (BESIDE[1], "the lamp's"), (BESIDE[2], "never judged")], lines
    assert lines[3]["said"] and not lines[0]["said"]
    said = []
    report(lines, said.append)
    text = "\n".join(said)
    assert "no verdict (3)" in said[-1] and "secret" not in text and "| a noise is likelier | 1 | 1 | 0 | 0 |" in text and "| it didn't say | 1 | 0 | 1 | 0 |" in text, text
    report([lines[1]] * 30 + [lines[2]], said.append)
    assert "**held: nothing is built**" in said[-1]
    report([lines[1]] * 10 + [lines[2]] * 10 + [lines[3]] * 5, said.append)
    assert "**missed: taken for the lamp's and told on as somebody's**" in said[-1], said[-1]
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED, every = TOPICS, []
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        rows = [row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)]
        missing = set(TOPICS) - {topic for _, topic, _ in rows}
        if missing:
            print(f"{os.path.basename(name.rstrip('/'))}: no {', '.join(sorted(missing))}: NOT COUNTED")
            continue
        every += lay_out(rows)
    report(every)


if __name__ == "__main__":
    main()
