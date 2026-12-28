#!/usr/bin/env python3
"""What `told_to_stop` (`pai-mind`'s for_me.rs) says of real readings: sounds like "stop" over the lamp's own voice, as the two readers wrote them.

    python3 -B real_readings.py --put READ.jsonl PLAN.json RECORDINGS MOMENTS.json    no model: puts beside each what the lamp was saying, and what its ears had noticed
    python3 -B real_readings.py --lists OUT.json LIST…    the same from played lists, with what the lamp's readers wrote on the day (`hearing/word`)
    URL=… KEY=… MODEL=… python3 -B real_readings.py MOMENTS.json    each verdict goes into MOMENTS.json.judged, beside it
    python3 -B real_readings.py --try

READ.jsonl and PLAN.json are of `stop_word_read` (147 pieces, 29 Dec): `real`, a "stop" was played there; `own`, the lamp's voice alone with nobody in the room. The invented lines of
`stop_in_two.py` are how such readings might look; these are how they do. MOMENTS.json holds what was heard: it stays on the lamp's own Mac, and only counts are printed.
As on the lamp: nothing is asked of a reading without words or with none but the lamp's own; the quick reading ends the talk if it is a stop or a wait, and else the better one decides.
**Bars, written before the first call:** its own voice ends its talk in at most 2 of the 80 (it hears itself so 28 times an hour of its talk, and one an hour is the row's bar);
of the real ones in which a reader wrote a stop or a wait, at least 9 in 10 end it. What no reader wrote is counted beside them, without a bar."""
import base64
import bisect
import collections
import gzip
import json
import os
import re
import sys
import time

WORD = re.compile(r"\b(stop|stopped|wait|hold on)\b", re.I)
BEFORE_US, BEHIND_US = 2_030_000, 20_000


def said(path):
    path = path if os.path.exists(path) else path + ".gz"
    with gzip.open(path, "rt") if path.endswith(".gz") else open(path) as lines:
        for line in lines:
            one = json.loads(line)
            if "header" in one:
                yield one["header"], json.loads(base64.b64decode(one["payload_b64"]))


def saying(pieces, played, from_us, until_us):
    """`Own::between` of `pai-mind`'s call/saying.rs: each word that sounded then, each letter as long as the next."""
    there = []
    for one in played:
        if one["start_us"] < until_us and one["end_us"] > from_us:
            at = lambda us: one["from"] + (one["to"] - one["from"]) * (min(max(us, one["start_us"]), one["end_us"]) - one["start_us"]) // (one["end_us"] - one["start_us"])
            there.append((one["of"], at(from_us), at(until_us)))
    heard = []
    for piece in pieces:
        letters, at = len(piece["words"].encode()), 0
        for word in re.findall(r"\S*\s|\S+$", piece["words"]):
            begins, at = at, at + len(word.encode())
            lies = lambda letter: piece["from"] + (piece["to"] - piece["from"]) * letter // letters
            began, ended = (lies(begins), lies(at)) if piece.get("to") is not None else (piece["from"], 1 << 62)
            if any(of == piece["of"] and low < ended and high > began for of, low, high in there):
                heard.append(word.strip())
    return " ".join(filter(None, heard))


def put(read, plan, recordings, out):
    words, moments, left = collections.defaultdict(dict), [], collections.Counter()
    for line in open(read):
        one = json.loads(line)
        if one["way"] == "today" and "words" in one:
            words[one["file"]][one["reader"]] = one["words"]
    by_run = collections.defaultdict(list)
    for one in json.load(open(plan)):
        by_run[one["run"]].append(one)
    folders = {os.path.basename(folder): folder for folder, _, files in os.walk(recordings) if any(name.startswith("voice_saying.jsonl") for name in files)}
    for run, some in sorted(by_run.items()):
        if run not in folders:
            left[run] += len(some)
            continue
        its = talk(folders[run])
        hits = {header["at_unix_ms"]: body.get("word_us") or header["at_us"] - 6_000 for header, body in said(f"{folders[run]}/stop_heard.jsonl")}
        for one in some:
            word_us = hits.get(one["at"])
            if word_us is None:
                left["no hit"] += 1
                continue
            moments.append(dict(kind=one["kind"], words=words[one["file"]], **around(its, word_us)))
    keep(moments, out, left)


def lists(out, *folders):
    """`own`: no line was played from 4 s before the hit to 1.5 s behind it. `real`: one with a stop or a wait in it was. Any other line there: left out."""
    moments, left = [], collections.Counter()
    for folder in folders:
        its, read = talk(f"{folder}/lamp"), collections.defaultdict(dict)
        for _, body in said(f"{folder}/lamp/hearing_word.jsonl"):
            read[body["word_us"]]["quick" if body.get("first") else "better"] = body.get("words") or ""
        path = f"{folder}/cases.jsonl"
        with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as cases:
            for case in map(json.loads, cases):
                for event in case["events"]:
                    word_us = event["t"] == "stop/heard" and event["b"].get("word_us")
                    if not word_us or word_us not in read:
                        left["no reading"] += bool(word_us)
                        continue
                    near = [line["words"] for line in case["said"] if line["from"] - 1_500 <= event["at"] <= line["to"] + 4_000]
                    if near and not any(WORD.search(words) for words in near):
                        left["another line played"] += 1
                        continue
                    moments.append(dict(kind="real" if near else "own", words=read.pop(word_us), of=os.path.basename(folder), **around(its, word_us)))
    keep(moments, out, left)


def talk(folder):
    """What it said, when that was played, and each line its ears opened."""
    pieces, lines = {}, {}
    for _, body in said(f"{folder}/voice_saying.jsonl"):
        if not body.get("private_read"):
            pieces[body["of"], body["at"]] = body
    played = [body for _, body in said(f"{folder}/speaker_played.jsonl") if body.get("of") and body.get("to", 0) > body.get("from", 0) and body["end_us"] > body["start_us"]]
    played.sort(key=lambda body: body["start_us"])
    for _, body in said(f"{folder}/hearing_turn.jsonl"):
        line = lines.setdefault(body["line"], [body["since_us"], None])
        if body["state"] == "ended":
            line[1] = body["since_us"]
    return list(pieces.values()), played, [body["start_us"] for body in played], list(lines.values())


def around(its, word_us):
    pieces, played, starts, lines = its
    began, ended = word_us - BEFORE_US, word_us + BEHIND_US
    near = played[max(0, bisect.bisect(starts, began) - 100):bisect.bisect(starts, ended)]
    return dict(saying=saying(pieces, near, began, ended), noticed=any(a <= ended and (b is None or b >= began) for a, b in lines))


def keep(moments, out, left):
    with open(os.open(out, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as file:
        json.dump(moments, file)
    count = collections.Counter((one["kind"], bool(one["saying"]), one["noticed"]) for one in moments)
    print(f"{len(moments)} moments; by kind, its words known, somebody noticed: {dict(count)}; left out: {dict(left)}")


def judged(moment, reader, ask):
    """What `told_to_stop` says of one reading: "stop" or "wait", "own", "else", or "nothing" where nothing is asked."""
    import differs
    words, mine = moment["words"].get(reader) or "", moment["saying"]
    remark = differs.remark(mine, words)
    if not words or not remark:
        return "nothing"
    want = ask("stop_word", f'They said: "{remark}"\nWhat did they want of the lamp?')
    own = ask("own_word", f'You were saying: "{mine}"\nYour microphone heard: "{words}"\n{differs.told(mine, words)}\n'
              f'Your ears noticed {"somebody" if moment["noticed"] else "nobody"} speaking just then.\nIs all of it your own voice?')
    return "else" if want not in ("stop", "wait") else "own" if own == "yes" else want


def tell(rows):
    """`rows`: (kind, whether a reader wrote a stop or a wait, what was judged of the quick reading, and of the better one)."""
    ends = lambda row: any(one in ("stop", "wait") for one in row[2:])
    real, unread, own = ([row for row in rows if (row[0], row[1] or row[0] == "own") == key] for key in (("real", True), ("real", False), ("own", True)))
    print("| | moments | end its talk | by the quick reading | by the better one alone |\n|---|---:|---:|---:|---:|")
    for name, some in (("a real stop, written", real), ("a real stop, not written", unread), ("its own voice", own)):
        quick = sum(row[2] in ("stop", "wait") for row in some)
        print(f"| {name} | {len(some)} | {sum(map(ends, some))} | {quick} | {sum(map(ends, some)) - quick} |")
    print(f"\nits own, what was judged: {dict(collections.Counter(one for row in own for one in row[2:]))}; "
          f"real and written: {dict(collections.Counter(one for row in real for one in row[2:]))}")
    held = sum(map(ends, own)) <= 2 and sum(map(ends, real)) * 10 >= 9 * len(real)
    print(f"It came to: {'HELD' if held else 'MISSED'}")
    return held


def main(path):
    import urllib.error

    import stop_or_own as first
    text = {name: (first.MIND / f"{name}.md").read_text() for name in ("stop_word", "own_word")}
    rows, lates, began = [], 0, time.monotonic()
    moments, judged_all = json.load(open(path)), []
    print(f"{sum(not one['saying'] for one in moments)} of {len(moments)} left out: its voice was silent there, and that's the question of a line.")
    for moment in moments:
        if not moment["saying"]:
            continue
        try:
            by = [judged(moment, reader, lambda name, told: first.ask(text[name], told)) for reader in ("quick", "better")]
        except urllib.error.HTTPError as error:
            sys.exit(f"Ended: refused ({error.code}), {len(rows)} done, no result.")
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"left out": type(error).__name__}), flush=True)
            if lates == 2:
                sys.exit("Ended: two in a row had no answer, no result.")
            continue
        lates = 0
        judged_all.append(dict(moment, judged=by))
        rows.append((moment["kind"], any(WORD.search(words) for words in moment["words"].values()), *by))
    with open(os.open(f"{path}.judged", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as file:
        json.dump(judged_all, file)
    tell(rows)
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out, {time.monotonic() - began:.0f} s.")


def tried():
    pieces = [dict(of="a", at=0, words="About three hundred, ", **{"from": 0, "to": 2_100}), dict(of="a", at=21, words="on average. ", **{"from": 2_100})]
    played = [dict(of="a", start_us=0, end_us=100, to=1_000, **{"from": 0}), dict(of="a", start_us=100, end_us=300, to=3_000, **{"from": 1_000})]
    assert saying(pieces, played, 0, 100) == "About three", saying(pieces, played, 0, 100)
    assert saying(pieces, played, 100, 300) == "three hundred, on average."
    assert saying(pieces, played, 400, 500) == ""
    asked = []
    says = lambda want, own: lambda name, told: asked.append((name, told)) or {"stop_word": want, "own_word": own}[name]
    moment = dict(kind="own", saying="About three", noticed=False, words=dict(quick="About three", better="That will shop."))
    assert judged(moment, "quick", says("stop", "no")) == "nothing" and not asked
    assert [judged(moment, "better", says(*one)) for one in (("stop", "yes"), ("stop", "no"), ("wait", "no"), ("else", "no"))] == ["own", "stop", "wait", "else"]
    assert "nobody speaking just then" in asked[1][1] and 'They said: "That will shop."' in asked[0][1]
    own = [("own", False, "nothing", "own")] * 78
    real = [("real", True, "stop", "else")] * 9 + [("real", True, "else", "else")]
    assert tell(own + [("own", False, "else", "wait")] * 2 + real)
    assert not tell(own[1:] + [("own", False, "else", "wait")] * 3 + real)
    assert not tell(own + real[1:] + [("real", False, "stop", "stop")])
    print("ok")


if __name__ == "__main__":
    tried() if sys.argv[1:] == ["--try"] else put(*sys.argv[2:]) if sys.argv[1] == "--put" else lists(*sys.argv[2:]) if sys.argv[1] == "--lists" else main(sys.argv[1])
