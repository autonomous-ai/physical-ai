#!/usr/bin/env python3
"""looked.py CASES.jsonl[.gz] RECORDING [--journal pai-stop's journal] : does the second look at a stop (`stop/looked`, 0.551) hold on a lamp? `looked.py --test`

Of the stops that were played over the lamp's own voice: how many the ear had at its bar (`stop/heard`), how many a reader wrote (`hearing/word`), and how many the second look calls a stop. Of
its own voice, with nothing played: how many hits the ear had there, and how many the second look calls a stop. "A stop" is `sure` from 0.524 on, set on recordings on 29 December, before any
lamp had it. A played stop is a clip whose words are "stop" or "wait" and at most two more, or that has `kind: stop`.

Bars, written before it ever ran on a lamp:
- of its own voice's hits that were looked at at most 1 in 10 is still called a stop, over at least ten of them. One that wasn't looked at speaks for neither side: after a hiccup of the sound
  there are four seconds without a look;
- of the played stops at least as many are called one as a reader wrote, over at least twenty.
Fewer than that, and it says NOT ENOUGH. A folder needs stop_looked, stop_heard, hearing_word and speaker_played, each .jsonl or .gz. No model, no sound; prints no word.

With the journal: how long a look took on the lamp (`took_ms`), and what a step of listening took beside it. Over a second in the middle, and it goes out again, whatever the rest says."""
import base64, gzip, json, math, os, re, statistics, sys, tempfile

SURE, STOPS = 0.524, re.compile(r"\b(stop|wait|hold on)\b", re.I)
STEP = 100_000


def messages(folder, name, must=True):
    path = next((p for p in (f"{folder}/{name}.jsonl", f"{folder}/{name}.jsonl.gz") if os.path.exists(p)), None)
    if path is None:
        if must:
            sys.exit(f"{os.path.basename(folder.rstrip('/'))}: no {name}, so nothing can be said")
        return
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as stream:
        for line in stream:
            one = json.loads(line)
            if "header" in one:
                yield one["header"], json.loads(base64.b64decode(one["payload_b64"]))


def sure(looked):
    """As `StopLooked::sure`: the middle between both looks, as odds."""
    odds = lambda share: math.log(min(max(share, 0.001), 0.999) / (1 - min(max(share, 0.001), 0.999)))
    return 1 / (1 + math.exp(-(odds(looked["heard"]) + odds(looked["alone"])) / 2))


def clips(path):
    """Each clip's times in Unix ms, and whether it is a stop."""
    out = []
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as stream:
        for line in stream:
            case = json.loads(line)
            for clip in case.get("said") or []:
                if clip.get("from") and clip.get("to"):
                    words = str(clip.get("text") or clip.get("words") or clip.get("say") or "")
                    stop = clip.get("kind") == "stop" or case.get("kind") == "stop" or bool(STOPS.search(words)) and len(words.split()) <= 3
                    out.append((clip["from"], clip["to"], stop))
    return out


def count(folder, said):
    # `word_us` is the clock of the sound: the headers of the same messages tie it to the wall clock.
    looked, offset = [], None
    for header, body in messages(folder, "stop_looked"):
        offset = header["at_unix_ms"] - header["at_us"] / 1_000
        looked.append((body["word_us"], sure(body)))
    heard = []
    for header, body in messages(folder, "stop_heard"):
        offset = header["at_unix_ms"] - header["at_us"] / 1_000
        heard.append(body["word_us"])
    read = [body["word_us"] for _, body in messages(folder, "hearing_word", must=False) if STOPS.search(body.get("words") or "")]
    if offset is None:
        sys.exit("no stop word was heard at all, so nothing can be said")
    sounds = set()
    for _, piece in messages(folder, "speaker_played"):
        if piece.get("level", 0) > 0.03 and "start_us" in piece:
            sounds.update(range(piece["start_us"] // STEP, piece["end_us"] // STEP + 1))
    at = lambda us: us / 1_000 + offset
    talks = lambda us: any(tenth in sounds for tenth in range(us // STEP - 15, us // STEP + 1))
    within = lambda times, a, b: [us for us in times if a - 100 <= at(us) <= b + 1_300]
    stops = [(a, b) for a, b, stop in said if stop and any(tenth in sounds for tenth in range(int((a - offset) * 1_000) // STEP - 5, int((b - offset) * 1_000) // STEP + 1))]
    rows = [dict(heard=bool(within(heard, a, b)), read=bool(within(read, a, b)), looked=bool(within([us for us, _ in looked], a, b)),
                 sure=bool(within([us for us, how in looked if how >= SURE], a, b))) for a, b in stops]
    alone = lambda us: talks(us) and not any(a - 300 <= at(us) <= b + 1_500 for a, b, _ in said)
    # The look of a hit is the newest one that began up to a second before it.
    def look_of(us):
        near = [(when, how) for when, how in looked if us - 1_000_000 <= when <= us + 50_000]
        return max(near)[1] if near else None
    own = [look_of(us) for us in heard if alone(us)]
    hints = [how for us, how in looked if alone(us)]
    quiet = sum(1 for tenth in sounds if not any(a - 300 <= at(tenth * STEP) <= b + 1_500 for a, b, _ in said)) / 600
    return rows, own, hints, quiet


def says(rows, own, hints, quiet, journal=""):
    has = lambda key: sum(row[key] for row in rows)
    print(f"\n| played over its voice | {len(rows)} |\n|---|---:|\n| the ear had it at its bar | {has('heard')} |\n| … and a reader wrote it | {has('read')} |\n| looked at twice | {has('looked')} |\n| **the second look: a stop** | **{has('sure')}** |"
          f"\n| known by a reader or by the second look | {sum(row['read'] or row['sure'] for row in rows)} |")
    called = sum(how is not None and how >= SURE for how in own)
    print(f"\n| its own voice, nothing played, {quiet:.1f} min | |\n|---|---:|\n| the ear's hits | {len(own)} |\n| **… that the second look calls a stop** | **{called}** |\n| … that were not looked at | {sum(how is None for how in own)} |"
          f"\n| hints under the bar, looked at too | {len(hints)}, {sum(how >= SURE for how in hints)} of them a stop |")
    took = [int(ms) for ms in re.findall(r"looked again: .*?took_ms=(\d+)", journal)]
    slow = False
    if took:
        slow = statistics.median(took) > 1_000
        print(f"\na look took {statistics.median(took):.0f} ms in the middle, {max(took)} at most, {len(took)} looks" + ("  <- over a second: OUT" if slow else ""))
    refused = len(re.findall(r"not looked at again: ", journal))
    if journal:
        print(f"looks that failed: {refused}; 'no hint is looked at again': {len(re.findall('no hint is looked at again', journal))}")
    seen = sum(how is not None for how in own)
    voice = "NOT ENOUGH" if seen < 10 else "HELD" if called * 10 <= seen else "MISSED"
    played = "NOT ENOUGH" if len(rows) < 20 else "HELD" if has("sure") >= has("read") else "MISSED"
    print(f"\nits own voice, at most 1 in 10: {voice} · played stops, no fewer than were read: {played}")
    print("It came to: " + ("OUT" if slow or "MISSED" in (voice, played) else "HELD, so the judge may be told" if voice == played == "HELD" else "NOT ENOUGH, it stays in the record"))
    return voice, played, slow


def test():
    def put(folder, name, rows):
        with gzip.open(f"{folder}/{name}.jsonl.gz", "wt") as file:
            for at, body in rows:
                file.write(json.dumps(dict(header=dict(at_us=int(at * 1e6), at_unix_ms=1_000_000 + int(at * 1e3)), payload_b64=base64.b64encode(json.dumps(body).encode()).decode())) + "\n")
    with tempfile.TemporaryDirectory() as folder:
        # Its voice for 300 s. A stop each 10 s from 5 on, thirty; its own voice trips the ear at each 10 s from 0 on, twelve times.
        put(folder, "speaker_played", [(n * 0.1, dict(start_us=n * 100_000, end_us=n * 100_000 + 100_000, level=0.5)) for n in range(3_000)])
        stops, own = [5.0 + 10 * n for n in range(30)], [10.0 + 10 * n for n in range(12)]
        look = lambda at, heard, alone: (at + 0.3, dict(word_us=int(at * 1e6), heard=heard, alone=alone))
        put(folder, "stop_looked", sorted([look(s + 0.5, 0.6, 0.9) for s in stops[:20]] + [look(s + 0.5, 0.4, 0.1) for s in stops[20:24]] + [look(s - 0.2, 0.6, 0.02) for s in own[:11]] + [look(own[11] - 0.2, 0.9, 0.9)], key=lambda row: row[0]))
        put(folder, "stop_heard", sorted([(s + 0.7, dict(word_us=int((s + 0.7) * 1e6))) for s in stops[:15]] + [(s, dict(word_us=int(s * 1e6))) for s in own], key=lambda row: row[0]))
        put(folder, "hearing_word", [(s + 1.5, dict(word_us=int((s + 0.7) * 1e6), words="Stop." if n < 9 else "Okay. So")) for n, s in enumerate(stops[:15])])
        with open(f"{folder}/cases.jsonl", "w") as file:
            for n, s in enumerate(stops):
                file.write(json.dumps(dict(id=n, said=[{"from": 1_000_000 + int(s * 1e3), "to": 1_000_000 + int(s * 1e3) + 700, "text": "Stop."}])) + "\n")
        rows, hits, hints, quiet = count(folder, clips(f"{folder}/cases.jsonl"))
    assert [sum(row[key] for row in rows) for key in ("heard", "read", "looked", "sure")] == [15, 9, 24, 20], rows
    assert len(hits) == 12 and sum(how >= SURE for how in hits) == 1 and len(hints) == 12, (hits, hints)
    assert says(rows, hits, hints, quiet, "looked again: heard=0.6 took_ms=700\nlooked again: heard=0.6 took_ms=900") == ("HELD", "HELD", False)
    assert says(rows, hits, hints, quiet, "looked again: x took_ms=1700")[2] is True
    assert says(rows, [0.9, 0.9] + hits, hints, quiet)[0] == "MISSED"
    assert says(rows, hits[:9] + [None] * 5, hints, quiet)[0] == "NOT ENOUGH", "five were never looked at"
    assert says(rows[:10], hits[:3], hints, quiet)[:2] == ("NOT ENOUGH", "NOT ENOUGH")
    # As the program reckons it (`sound_pair.rs`, one look that is sure of nothing leaves the other half).
    assert abs(sure(dict(heard=0.9, alone=0.1)) - 0.5) < 1e-6
    print("OK")


def main():
    args, journal = sys.argv[1:], ""
    if "--journal" in args:
        at = args.index("--journal")
        journal = open(args[at + 1], errors="replace").read()
        del args[at : at + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    says(*count(args[1], clips(args[0])), journal)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
