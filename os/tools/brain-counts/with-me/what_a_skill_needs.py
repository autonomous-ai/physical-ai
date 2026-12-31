#!/usr/bin/env python3
"""Of all that a skill question is told, some 17,000 letters, what did those need that ended in a skill? The PM, 8263660623 (5) on #13392: if a handful of facts decides it, only they stand in the question. No model, no key, a minute.

    python3 -B what_a_skill_needs.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM     RECORD as in `what_must_be_so.py`
    python3 -B what_a_skill_needs.py --test

**How:** an answer is "name: why now, in a few words". Each word of that reason that says something is looked up in the question, line by line. Where a reason stands in several places, the shorter text has it.
**What a skill is for is no proof** (Quiet, 8264029694): its own sentence stands in front of every text, and a reason mostly speaks in its words. So a word of it is looked up behind "Now:", in the day and in the page first; one that stands in the sentence alone is told as "only what the skill is for", and such a pick is a yes for no text. The end of the skill's own line is a fact and counts: "Now: air.feel says stuffy (met)", "You last did it 40 min ago".
**It knows no other forms of a word:** "sat" and "sit" are strangers. What stands nowhere is printed beside the verdicts.
**Prints numbers, names of skills and beginnings of lines that stand in our own source, no word of anybody.** A line that begins otherwise is "another line".

**The texts, each with the skills and their job in front:** `now`: what stands from "Now:" on · `now + 5`: and the newest five lines of the day · `now + 20` · `the day`: all of it, without the page behind the skills and what stands before the day · `all`: as today.

**Bars, set on 1 January, 2:50, before any run, for each text by itself:** no pick whose reason has a word that stands in the question, and not in that text · at most 6,000 letters, the middle of all questions. Fewer than ten picks with a reason: no verdict. The air's picks are counted apart, as they are most of them and their fact stands in the skill's own line.

**What it can't say:** what a "none" needed. That they had said "not now" an hour ago is no reason for a skill, and without it the question names one more. So a text that holds here goes to our Qwen before anything is built, picks and nones alike. And a reason is what the model says of itself afterwards."""
import argparse, collections, contextlib, datetime, functools, io, json, pathlib, re, statistics, sys  # noqa: E401

import a_shorter_skill_question as shorter
from what_must_be_so import between, read
from with_me import ZONE

CRATES = pathlib.Path(__file__).resolve().parents[3] / "crates"
TEXTS = ("now", "now + 5", "now + 20", "the day", "all")
MOST_LETTERS, ENOUGH = 6_000, 10
AIR = {"stuffy-air", "smoky-air"}
SMALL = set("""a about after again all already also am an and any are as at be been before being but by can could day did do does doing done down for from get gets go goes good got had has have having he her here
him his how i if in into is it its just last lets like long made make many may me might minute minutes more most much my new no none not now of off on once one only or other our out over own right said same say
says she should since so some still such than that the their them then there these they thing this those through time to too two under until up us very was way we well were what when where which while who why
will with without would yet you your""".split())
DAY = "Your day so far, oldest first:\n"


def content(text):
    """The words that say something, each without its ending."""
    out = set()
    for word in re.findall(r"[a-z0-9₂]+", text.lower().replace("’", "'")):
        if word in SMALL or len(word) < 3 and not word.isdigit():
            continue
        for ending in ("iness", "ing", "ed", "es", "s", "y"):
            if word.endswith(ending) and len(word) - len(ending) >= 3:
                word = word[: -len(ending)]
                break
        out.add(word)
    return out


@functools.lru_cache(None)
def source():
    said = "\n".join(path.read_text(encoding="utf-8") for name in ("world-text", "thought", "mind") for path in sorted((CRATES / name / "src").rglob("*.rs")) if "test" not in path.name)
    return re.sub(r"\\\n\s*", "", said)


@functools.lru_cache(None)
def begins(line):
    """How the line begins, as far as our own source says it, two words at least."""
    each = line.split(" ")
    for much in range(min(5, len(each)), 1, -1):
        start = " ".join(each[:much])
        if len(start) > 5 and re.search(r'["\n}]' + re.escape(start), source()):
            return re.sub(r"[0-9]+", "N", start.rstrip(".,:;")) + " …"
    return "another line"


def places(one):
    """[(which text has it first, what kind of line, the line)], from the shortest text on"""
    head, page, before, now = one["parts"]
    out = []
    for line in head.split("\n\n")[0].split("\n"):
        if match := re.match(r"- ([a-z0-9-]+): ", line):
            fact = re.search(r"(?: Now: | You last | Last run ).*$", line)
            if fact:
                out.append(("now", "a fact in the skill's own line" if match[1] == one["pick"] else "a fact in another skill's line", fact[0]))
    out += [("now", f"Now: {begins(line)}", line) for line in now.split("\n")[1:] if line.strip()]
    summary, day, each = before.partition(DAY)
    lines = [line for line in each.split("\n") if line.strip()] if day else []
    for ago, line in enumerate(reversed(lines), 1):
        out.append(("now + 5", "the day, its newest 5", line) if ago <= 5 else ("now + 20", "the day, 6 to 20 back", line) if ago <= 20 else ("the day", "the day, further back", line))
    out += [("all", "the page behind the skills", line) for line in page.split("\n") if line.strip()]
    out += [("all", "what stands before the day", line) for line in summary.split("\n") if line.strip()]
    return out


def letters(one):
    head, page, before, now = one["parts"]
    summary, day, each = before.partition(DAY)
    lines = [line for line in each.split("\n") if line.strip()]
    just = len(head) + len(now)
    of = lambda much: just + sum(len(line) + 1 for line in lines[-much:])
    return {"now": just, "now + 5": of(5), "now + 20": of(20), "the day": of(len(lines)) if lines else just, "all": sum(map(len, one["parts"]))}


def meant(one):
    """The words of the picked skill's own sentence, without the facts at its end."""
    line = re.search(rf"^- {re.escape(one['pick'])}: (.*)$", one["parts"][0].split("\n\n")[0], re.M)
    return content(re.sub(r"(?: Now: | You last | Last run ).*$", "", line[1])) if line else set()


def needs(one):
    """(the kinds of lines its reason stands in, the shortest text that has all of it, or None where a word stands only in what the skill is for, words that stand nowhere), or None without a reason"""
    said = one["said"].strip().split("\n")[0].partition(":")[2]
    left = content(said)
    if not left:
        return None
    every, kinds, first = [(text, kind, content(line)) for text, kind, line in places(one)], [], "now"
    for text in TEXTS:
        while True:
            best = max((each for each in every if each[0] == text), key=lambda each: len(each[2] & left), default=None)
            if best is None or not best[2] & left:
                break
            left -= best[2]
            kinds.append(best[1])
            first = text
    alone = left & meant(one)
    if alone:
        kinds.append("only what the skill is for")
        first = None
    return kinds, first, len(left - alone)


def words(held):
    return {True: "HELD", False: "MISSED", None: "NO VERDICT"}[held]


def tell(found, hours=None):
    picks = [(one, needs(one)) for one in found if one["pick"]]
    bare = sum(need is None for _, need in picks)
    picks = [(one, need) for one, need in picks if need]
    print(f"{len(found)} questions{f' in {hours:.1f} h' if hours else ''}, {len(picks) + bare} ended in a skill, {bare} of these without a reason\n")
    middle = {text: statistics.median(letters(one)[text] for one in found) for text in TEXTS}
    out = {}
    for group, of in (("all but the air", [each for each in picks if each[0]["pick"] not in AIR]), ("the air", [each for each in picks if each[0]["pick"] in AIR])):
        unproven = sum(need[1] is None for _, need in of)
        print(f"**{group}: {len(of)} picks**, {unproven} with a word that stands only in what the skill is for: a yes for no text\n\n| text | letters, the middle | picks whose reason needs more | of these, by skill | |\n|---|---:|---:|---|---|")
        for at, text in enumerate(TEXTS):
            lost = [one["pick"] for one, need in of if need[1] and TEXTS.index(need[1]) > at]
            held = False if lost or middle[text] > MOST_LETTERS else None if len(of) - unproven < ENOUGH else True
            held = None if len(of) < ENOUGH else held
            out[group, text] = (len(lost), held)
            print(f"| `{text}` | {middle[text]:,.0f} | {len(lost)} | {', '.join(f'{name} {n}' for name, n in collections.Counter(lost).most_common()) or '–'} | **{words(held)}** |")
        kinds = collections.Counter(kind for _, need in of for kind in set(need[0]))
        print("\n| where a reason stands | picks |\n|---|---:|")
        for kind, n in kinds.most_common(25):
            print(f"| {kind} | {n} |")
        print(f"\nwords of a reason that stand nowhere in the question: {sum(need[2] for _, need in of)}, in {sum(need[2] > 0 for _, need in of)} picks\n")
    return out


def test():
    def one(pick, why, day=(), now=("It is 09:32 on Tuesday.",), page=""):
        head = "You are a lamp:\n- stand-up: They have sat for long.\n- stuffy-air: The air has turned. Now: air.feel says stuffy (met).\n\nHas it come?"
        before = "Yesterday was quiet.\n\n" + DAY + "\n".join(day) + "\n" if day else ""
        return {"at": 0, "pick": pick, "said": f"{pick}: {why}" if pick else "none", "parts": [head, page, before, "Now:\n" + "\n".join(now) + "\n"]}
    old = [f"- {n} min ago: a zebra passed" for n in range(30)]
    assert needs(one("stuffy-air", "the air feels stuffy")) == (["a fact in the skill's own line"], "now", 0)
    assert needs(one("stand-up", "they stretched", ["- they stretched"] + old))[1] == "the day"
    assert needs(one("stand-up", "they stretched", old[:7] + ["- they stretched"] + old[:7]))[1] == "now + 20"
    assert needs(one("stand-up", "a zebra", old))[:2] == (["the day, its newest 5"], "now + 5")
    assert needs(one("stand-up", "yesterday", old))[:2] == (["what stands before the day"], "all")
    assert needs(one("stand-up", "gloomy", old))[2] == 1 and needs(one("stand-up", "")) is None
    # What the skill is for is no proof: the oldest line of the day is.
    long = ["- 180 min ago: they sat down at the desk for long"]
    assert needs(one("stand-up", "they sat", long + old))[1] == "the day"
    assert needs(one("stand-up", "they sat", old))[:2] == (["only what the skill is for"], None)
    assert content("Their stretching, stretched and the 40 minutes") == {"stretch", "40"}
    secret = "Marguerite Oberholzer says hello"
    assert begins(secret) == "another line", begins(secret)
    with contextlib.redirect_stdout(io.StringIO()) as shown:
        out = tell([one("stand-up", "they stretched", ["- they stretched", secret])] * 9 + [one("stand-up", "a zebra", old)] + [one(None, "", old)] * 3 + [one("stuffy-air", "stuffy air")])
    assert out["all but the air", "now"] == (10, False) and out["all but the air", "now + 5"] == (0, True) and out["the air", "now"] == (0, None), out
    assert "Marguerite" not in shown.getvalue() and "zebra" not in shown.getvalue()
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--without", nargs="+", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M" + ":%S" * (clock.count(":") == 2)).replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = read(given.record, ms(given.begin), ms(given.to))
    spans = [tuple(map(ms, span.split("-"))) for span in given.without]
    found = [one for one in found if "said" in one and not any(begin <= one["at"] <= end for begin, end in spans)]
    if not found:
        sys.exit("NOTHING READ: no such question with its answer in that time")
    print(f"{strange} not built as we know")
    tell(found, between(spans, found[0]["at"], found[-1]["at"]) / 3_600_000)
    return None


if __name__ == "__main__":
    main()
