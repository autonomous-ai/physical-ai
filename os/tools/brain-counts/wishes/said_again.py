#!/usr/bin/env python3
"""The lamp said the same thing by itself again: what did its own check make of it?

    said_again.py --journal FILE [--journal FILE] RUN ...      RUN: a folder with bus.jsonl(.gz) or rec.jsonl, or such a file; topic: voice/line
    said_again.py --test

"How are you doing now?" three times in twenty minutes, and three times that some lines on a screen are still there (Pipeline, 29 Dec 07:21). `asked_before.rs` is to keep that back. It holds a remark against
the lines "said while whoever is there now was there". For each remark of its own that is much like one of the half hour before, this prints when, how long after, whether in the very same words, and what the mind's
journal says of the check in the 12 s before it was heard. Those lines hold numbers and yes or no. No word anybody said, the lamp's own neither.

- *the check says nothing*: it had no line to hold it against, so nobody was asked. Then what counts as "there" is the fault
- *about none of the N things*: it was asked, and the model, or its N lines, missed the earlier one
- *a reason to say them once more: yes*, or *taken up: yes*: it knew the earlier one, and the model let it through

**Set before the run:** the most frequent of the three is where it is mended, if it has at least half of 4 repeats or more. Fewer than 4: shown, and the day among people is asked."""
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
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--journal", action="append", default=[])
    given.add_argument("--test", action="store_true")
    given.add_argument("runs", nargs="*")
    given = given.parse_args()
    test() if given.test else tell([one for run in given.runs for one in lines(run)], journal(given.journal))
