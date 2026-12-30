#!/usr/bin/env python3
"""its_numbers.py FILE... [--day 2026-12-30 --from 06:05 --to 07:05] : the other lamp, one voice, had several numbers (print 3763), and went back to old ones (3767). Whose are they, and which of its lines got them?

A number once let go is never given again (`lately.rs`), so one that comes back was held all the while: two numbers for one voice, side by side. For each number that it had, its commonest first, called A, B, C:
  its lines, and how many of everybody else's have that number too
  of its own: how long, how loud over the room, how sure the ear was, and which of its sentences it was (slow thoughts, no answer, no internet, else)
FILE as `the_other_lamp.py` reads it, hearing/line alone; lines of 1.2 s and more with words, as last put right.

What it may say, set before any run, of the numbers other than the commonest, all together, from ten such lines on:
  SOMEBODY ELSE'S   at least as many lines of others have them as lines of its: its lines were laid to other people
  ITS OWN, PARTED   others have at most one for each four of its: one voice fell into several
  else, or fewer    NOT TO BE SAID
The rest of the table is to look at, and names no cause: long, loud and which sentence may go together. No model; prints counts alone, no word, no number of a voice."""
import argparse, base64, collections, datetime, gzip, json, re, statistics, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import the_other_lamp as echo

SENTENCES = (("slow thoughts", {"slow", "thoughts"}), ("no answer", {"answer"}), ("no internet", {"internet"}))


def sentence(words):
    have = set(re.findall(r"[a-z']+", words.lower()))
    return next((name for name, key in SENTENCES if have & key), "else")


def lines(names, since=0, until=1 << 60):
    out, right = {}, {}
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as file:
            for text in file:
                if echo.LINE not in text:
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic != echo.LINE or not since <= at <= until:
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
                right.update({other["of"]: other.get("voice") for other in body.get("voices") or []})
                sound = body.get("sound") or {}
                if body.get("final") and body.get("words") and sound.get("for_ms"):
                    line = out.setdefault(body["line"], {"voice": None})
                    line.update(ms=sound["for_ms"], loud=sound.get("over_room_db"), sure=sound.get("sure"), whose=echo.whose(body["words"]), said=sentence(body["words"]))
                    if sound.get("voice") is not None:
                        line["voice"] = sound["voice"]
    for name, voice in right.items():
        if name in out:
            out[name]["voice"] = voice
    return [line for line in out.values() if line["ms"] >= echo.LONG_MS and line["voice"] is not None]


def show(all_):
    its = [line for line in all_ if line["whose"] == "its"]
    others = collections.Counter(line["voice"] for line in all_ if line["whose"] == "others")
    middle = lambda of, key: f"{statistics.median(have):.{1 if key == 'ms' else 0}f}" if (have := [line[key] / (1_000 if key == "ms" else 1) for line in of if line[key] is not None]) else "–"
    kinds = [name for name, _ in SENTENCES] + ["else"]
    print("| number | its lines | everybody else's | s, middle | dB over the room | sure, of 100 | " + " | ".join(kinds) + " |\n|---|---:|---:|---:|---:|---:|" + "---:|" * len(kinds))
    numbers = [voice for voice, _ in collections.Counter(line["voice"] for line in its).most_common()]
    for n, voice in enumerate(numbers):
        of = [line for line in its if line["voice"] == voice]
        said = collections.Counter(line["said"] for line in of)
        print(f"| {chr(65 + n) if n < 26 else 'more'} | {len(of)} | {others[voice]} | {middle(of, 'ms')} | {middle(of, 'loud')} | {middle(of, 'sure')} | " + " | ".join(str(said[kind]) for kind in kinds) + " |")
    print(f"others with none of these: {sum(others.values()) - sum(others[voice] for voice in numbers)}; perhaps a scrap of it, in no count: {sum(line['whose'] == 'perhaps' for line in all_)}")
    lesser = sum(line["voice"] != numbers[0] for line in its) if numbers else 0
    shared = sum(others[voice] for voice in numbers[1:])
    says = "NOT TO BE SAID: too few" if lesser < 10 else "SOMEBODY ELSE'S" if shared >= lesser else "ITS OWN, PARTED" if shared * 4 <= lesser else "NOT TO BE SAID: between"
    print(f"the numbers behind the commonest: {lesser} lines of its, {shared} of others: {says}")
    return says


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("files", nargs="+")
    asks.add_argument("--day"), asks.add_argument("--from", dest="since", default="00:00"), asks.add_argument("--to", dest="until", default="23:59")
    args = asks.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=echo.ZONE).timestamp() * 1_000)
    show(lines(args.files, ms(args.since), ms(args.until)) if args.day else lines(args.files))


if __name__ == "__main__":
    main()
