#!/usr/bin/env python3
"""The lamp said the same thing by itself again: what did its own check make of it?

    said_again.py --journal FILE [--journal FILE] RUN ...      RUN: a folder with bus.jsonl(.gz) or rec.jsonl, or such a file; topic: voice/line
    said_again.py --tries --journal FILE ...      the journal alone: how often one open thing was tried, held back and let out after all
    said_again.py --every --journal FILE RUN ...  what the check said before every remark of its own, not only before those much like another
    said_again.py --pairs --journal FILE RUN ...  the lamp's own sentence of then and of now, wherever the check let it out as a change. PRINTS THE LAMP'S OWN WORDS: for played lists alone, never for a day among people
    said_again.py --test

"How are you doing now?" three times in twenty minutes, and three times that some lines on a screen are still there (Pipeline, 29 Dec 07:21). `asked_before.rs` is to keep that back. It holds a remark against
the lines "said while whoever is there now was there". For each remark of its own that is much like one of the half hour before, this prints when, how long after, whether in the very same words, and what the mind's
journal says of the check in the 12 s before it was heard. Those lines hold numbers and yes or no. No word anybody said, the lamp's own neither.

- *the check says nothing*: it had no line to hold it against, so nobody was asked. Then what counts as "there" is the fault
- *about none of the N things*: it was asked, and the model, or its N lines, missed the earlier one
- *a reason to say them once more: yes*, or *taken up: yes*: it knew the earlier one, and the model let it through

**Set before the run:** the most frequent of the three is where it is mended, if it has at least half of 4 repeats or more. Fewer than 4: shown, and the day among people is asked.
**Read, 29 Dec 07:36** (0736-2710): one repeat of 12 remarks, known as the same and open, held back at the first try and let out at the next. "How are you doing now?" came three times in three wordings, and the measure sees one.
**`--tries`:** each wish is judged by itself, so a thing that is held back is wished for again and judged again. A thing is what the lamp had said once, by when that was (the journal's "4 min ago", so to half a minute).
*Set before that run:* if of the open things that were tried twice or more over a third came out in the end, and one try alone lets out under a fifth, then it is the trying again that lets them out, and the one verdict has to
stand until something has come since. If one try alone lets out a third or more, the question "does it tell of a change?" is what is mended.
**Read, 29 Dec 07:58** (0757-2728, 0758-2729): made-up pairs without a change pass 1 of 60 times (`tells_of_change.py`), on the lamp from 3:25 to 7:45 9 of 43 did. So what it said there tells of a change: a real one, or one its words made up.
**`--pairs`** shows them, to be read by hand: is there a change in the words, and had the list or the room one?"""
import argparse
import base64
import collections
import datetime
import gzip
import json
import os
import re
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LATELY_MS, CHECK_MS = 1_800_000, 12_000
CHECK = re.compile(r"pai-mind: (what it wishes to bring up is about none.*|it wishes to bring up what it said.*|it has brought this up before.*|it said just these words.*|whether it brought this up before isn't known"
                   r"|somebody may be hurt.*|nobody is there: somebody here.*)$")
KINDS = (("the very same words, and a reason to say them once more", re.compile(r"it said just these words")), ("known, and let through", re.compile(r"it wishes to bring up what it said|it has brought this up")),
         ("asked, and the earlier one missed", re.compile(r"is about none")), ("somebody may be hurt", re.compile(r"somebody may be hurt")), ("no answer in time", re.compile(r"isn't known")))


def opened(name):
    return gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")


def lines(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with opened(name) as file:
        for text in file:
            if "voice/line" not in text[:600]:
                continue
            try:
                one = json.loads(text)
                topic, at, body = (one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "header" in one else (one["t"], one["at"], one["b"])
            except (ValueError, KeyError, TypeError):
                continue
            # By itself: put into words by the mind, in answer to no line, and no timer's.
            if topic == "voice/line" and body.get("app") == "mind" and not body.get("answers") and not body.get("own") and (body.get("text") or "").strip():
                yield at, body["text"]


def journal(names):
    out = []
    for name in names:
        with opened(name) as file:
            for text in file:
                found = CHECK.search(text.rstrip("\n"))
                if not found:
                    continue
                head = text.split(" ", 1)[0]
                try:
                    at = float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
                except ValueError:
                    continue
                out.append((at, found[1]))
    return sorted(out)


AGO = re.compile(r"(\d+) (s|min|h) ago")
OPEN = re.compile(r"it has brought this up before, .*: (its words are left unsaid|its words are said|its words are about something else|no conclusive)")


def tries(said):
    """Of each thing it had said once and wished to bring up again: what became of every try, in its order."""
    things = []
    for at, words in said:
        verdict, ago = OPEN.search(words), AGO.search(words)
        if not verdict:
            continue
        first = at - (int(ago[1]) * {"s": 1_000, "min": 60_000, "h": 3_600_000}[ago[2]] if ago else 0)
        near = 45_000 if not ago or ago[2] != "h" else 1_800_000
        out = verdict[1] in ("its words are said",)
        thing = next((thing for thing in reversed(things) if abs(thing["at"] - first) <= near), None)
        if thing is None:
            things.append(thing := {"at": first, "tries": []})
        thing["tries"].append("another" if "something else" in verdict[1] else "out" if out else "held")
    return things


def tell_tries(things):
    all_ = [one for thing in things for one in thing["tries"]]
    judged_ = [one for one in all_ if one != "another"]
    more = [thing["tries"] for thing in things if sum(one != "another" for one in thing["tries"]) >= 2]
    out = sum("out" in one for one in more)
    print(f"{len(things)} things it had said and wished to bring up again, all open and nobody hurt; {len(all_)} tries, {all_.count('another')} of them turned out to be about something else")
    print(f"one try: let out {judged_.count('out')} of {len(judged_)}")
    print(f"tried twice or more: {len(more)} things, {out} of them came out in the end; held back at first and out later: {sum(one[0] == 'held' and 'out' in one for one in more)}")
    for n, some in sorted(collections.Counter(len(thing["tries"]) for thing in things).items()):
        print(f"  {n} tries: {some} things, {sum(len(thing['tries']) == n and 'out' in thing['tries'] for thing in things)} came out")
    if more and judged_:
        one = judged_.count("out") / len(judged_)
        print("it is the trying again" if out * 3 > len(more) and one < 0.2 else "it is the question" if one >= 1 / 3 else "neither by the bar set")
    return len(judged_), judged_.count("out"), len(more), out


def pairs(told, said):
    told = sorted(told)
    out = []
    for at, words in said:
        verdict, ago = OPEN.search(words), AGO.search(words)
        if not verdict or not ago or verdict[1] != "its words are said":
            continue
        unit = {"s": 1_000, "min": 60_000, "h": 3_600_000}[ago[2]]
        first = at - int(ago[1]) * unit
        # "4 min ago" is any time from 4 to 5 min before.
        was = [text for when, text in told if first - unit - 3_000 <= when <= first + 3_000]
        now = next((text for when, text in told if 0 <= when - at <= CHECK_MS), None)
        out.append((at, ago[0], was, now))
    return out


def tell_pairs(found):
    for at, ago, was, now in found:
        print(f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%d %b %H:%M:%S} · {ago}")
        for text in was or ["(not found on the bus)"]:
            print(f"    then: {text[:200]}")
        print(f"    now:  {(now or '(never heard)')[:200]}")
    print(f"\n{len(found)} let out as a change")


def every(told, said):
    for at, _ in sorted(told):
        kind, near = judged(at, said)
        print(f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%d %b %H:%M:%S} · {kind}")
        for words in near:
            print(f"    {words}")


def plain(text):
    return re.sub(r"<[^>]*>|\[[^\]]*\]", " ", text).lower()


def bag(text):
    return {word for word in re.findall(r"\w+", plain(text)) if len(word) > 3}


def repeats(told):
    told, out = sorted(told), []
    for n, (at, text) in enumerate(told):
        mine, exact = bag(text), re.findall(r"\w+", plain(text))
        for was, older in reversed(told[:n]):
            if at - was > LATELY_MS:
                break
            theirs = bag(older)
            very = exact == re.findall(r"\w+", plain(older))
            if very or mine and theirs and len(mine & theirs) * 2 > max(len(mine), len(theirs)):
                out.append((at, at - was, very))
                break
    return out, len(told)


def judged(at, said):
    near = [words for when, words in said if 0 <= at - when <= CHECK_MS]
    kind = next((kind for kind, looks in KINDS if any(looks.search(words) for words in near)), "the check says nothing")
    return kind, near


def tell(told, said):
    again, all_ = repeats(told)
    print(f"{all_} remarks of its own, {len(again)} much like one of the half hour before, {sum(very for *_, very in again)} of them in the very same words\n")
    sums = collections.Counter()
    for at, ago, very in again:
        kind, near = judged(at, said)
        sums[kind] += 1
        print(f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%d %b %H:%M:%S} · {ago / 60_000:.1f} min after · {'the very same words' if very else 'much the same'} · {kind}")
        for words in near:
            print(f"    {words}")
    print("\n" + (" · ".join(f"{kind}: {n}" for kind, n in sums.most_common()) or "none"))
    print("fewer than 4: shown alone" if len(again) < 4 else f"mended at: {sums.most_common(1)[0][0]}" if sums.most_common(1)[0][1] * 2 >= len(again) else "no single place")
    return sums


def test():
    line = lambda at, text, **more: json.dumps({"t": "voice/line", "at": at, "b": {"text": text, "app": "mind", **more}})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.write("\n".join([line(1_000_000, "How are you doing now?"), line(1_300_000, "How are you doing now?"), line(1_500_000, "Ten past ten.", answers="l-1"), line(1_600_000, "Those lines on the right screen are still there."),
                                  line(1_900_000, "Hm, those lines on your right screen are there still."), line(2_000_000, "Your tea!", own="reminder"), line(9_000_000, "How are you doing now?")]))
        with open(os.path.join(folder, "journal"), "w") as file:
            file.write('1296.5 lamp pai-mind[1]: pai-mind: it said just these words 5 min ago: a reason to say them once more: Some("yes"), New\n1899.0 lamp pai-mind[1]: pai-mind: what it wishes to bring up is about none of the 2 things it said to them: no\n')
        told, said = list(lines(folder)), journal([os.path.join(folder, "journal")])
    assert len(told) == 5 and len(said) == 2
    again, _ = repeats(told)
    assert [(ago, very) for _, ago, very in again] == [(300_000, True), (300_000, False)], again
    sums = tell(told, said)
    assert sums == {"the very same words, and a reason to say them once more": 1, "asked, and the earlier one missed": 1}, sums
    assert judged(5_000_000, said) == ("the check says nothing", [])
    held, let = "it has brought this up before, {}: its words are left unsaid", "it has brought this up before, {}: its words are said"
    things = tries([(300_000, held.format("4 min ago")), (360_000, held.format("5 min ago")), (425_000, let.format("6 min ago")), (900_000, held.format("40 s ago")), (901_000, "somebody may be hurt")])
    assert [thing["tries"] for thing in things] == [["held", "held", "out"], ["held"]], things
    assert tell_tries(things) == (4, 1, 1, 1)
    every(told, said)
    found = pairs([(100_000, "Is that rain?"), (345_000, "Is it still raining?")], [(343_000, let.format("4 min ago")), (900_000, held.format("4 min ago"))])
    assert found == [(343_000, "4 min ago", ["Is that rain?"], "Is it still raining?")], found
    tell_pairs(found)
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--journal", action="append", default=[])
    given.add_argument("--test", action="store_true")
    given.add_argument("--tries", action="store_true")
    given.add_argument("--every", action="store_true")
    given.add_argument("--pairs", action="store_true")
    given.add_argument("runs", nargs="*")
    given = given.parse_args()
    if given.tries:
        tell_tries(tries(journal(given.journal)))
    elif given.pairs:
        tell_pairs(pairs([one for run in given.runs for one in lines(run)], journal(given.journal)))
    elif given.every:
        every([one for run in given.runs for one in lines(run)], journal(given.journal))
    else:
        test() if given.test else tell([one for run in given.runs for one in lines(run)], journal(given.journal))
