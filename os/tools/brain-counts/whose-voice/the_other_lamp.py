#!/usr/bin/env python3
"""the_other_lamp.py FILE... [--day 2026-12-30 --from 08:02 --to 19:20] : how many lines of a day have a voice's number, and does one speaker who is known keep theirs?

Over a day nobody writes down who spoke. But a second lamp stands in the room on 30 December, and its trouble sentences are known by their words (`their_lines.py`, hear-m2): one speaker, for certain, through the real
air, a hundred times and more. So for once it can be asked without a face: has it one number, and does anybody else get it? It's one voice, and a machine's: a yes says little of people, a no says much.

FILE as `by_face.py` reads it: {"t", "at", "b"} a line, or files of `pai-bus record`; hearing/line alone. A line put right later (`voices`) counts as put right. Of the rest, a line in which half the words are of those
sentences may be a scrap of it and stands apart, in no count. Lines of a second and more with words, as in `by_face.py`; the bars go by those of 1.2 s and more.

Bars, written before it saw the day:
  the other lamp has its commonest number in at least 9 of 10 of its numbered lines
  of everybody else's numbered lines at most 1 in 10 has that number. Each of those is two speakers under one number, or a line of its that its words didn't show: so it can only look too bad
Under 20 lines of its: TOO FEW. No model; prints counts alone: no word, no number, no time but the hour."""
import argparse, base64, collections, datetime, gzip, importlib.util, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
AFTER = HERE.parent / "hear" / "after"
sys.path.insert(0, str(AFTER))
spec = importlib.util.spec_from_file_location("their_lines", AFTER / "their_lines.py")
T = importlib.util.module_from_spec(spec)
spec.loader.exec_module(T)
ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE, LONG_MS = "hearing/line", 1_200


def whose(words):
    all_ = re.findall(r"[a-z']+", words.lower())
    return "its" if T.its(words) else "perhaps" if all_ and sum(one in T.Z for one in all_) / len(all_) >= 0.5 else "others"


def lines(names, since=0, until=1 << 60):
    out = {}
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as file:
            for text in file:
                if LINE not in text:
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic != LINE or not since <= at <= until:
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
                sound = body.get("sound") or {}
                if body.get("final") and body.get("words") and sound.get("for_ms"):
                    line = out.setdefault(body["line"], {"voice": None})
                    line.update(at=at, ms=sound["for_ms"], whose=whose(body["words"]))
                    if sound.get("voice") is not None and not line.get("righted"):
                        line["voice"] = sound["voice"]
                for other in body.get("voices") or []:
                    out.setdefault(other["of"], {}).update(voice=other.get("voice"), righted=True)
    return [line for line in out.values() if line.get("ms", 0) >= 1_000]


def show(all_):
    print("| the line was | the other lamp's | has a number | everybody else's | has a number |\n|---|---:|---:|---:|---:|")
    for low, high, name in ((1_000, 1_200, "1 to 1.2 s"), (1_200, 2_000, "to 2 s"), (2_000, 3_000, "to 3 s"), (3_000, 5_000, "to 5 s"), (5_000, 1 << 40, "longer")):
        row = [name]
        for who in ("its", "others"):
            of = [line for line in all_ if line["whose"] == who and low <= line["ms"] < high]
            row += [len(of), sum(line["voice"] is not None for line in of)]
        print("| " + " | ".join(map(str, row)) + " |")
    print(f"perhaps a scrap of it, in no count: {sum(line['whose'] == 'perhaps' for line in all_)}")
    numbered = {who: [line for line in all_ if line["whose"] == who and line["ms"] >= LONG_MS and line["voice"] is not None] for who in ("its", "others")}
    its, others = numbered["its"], numbered["others"]
    if len(its) < 20:
        print(f"\n{len(its)} numbered lines of the other lamp: TOO FEW")
        return "TOO FEW", "TOO FEW"
    numbers = collections.Counter(line["voice"] for line in its)
    (common, kept), = numbers.most_common(1)
    same = sum(line["voice"] == common for line in others)
    first = "HELD" if kept * 10 >= len(its) * 9 else "MISSED"
    second = "TOO FEW" if len(others) < 20 else "HELD" if same * 10 <= len(others) else "MISSED"
    print(f"\nthe other lamp: its commonest number in {kept} of {len(its)} ({first}), {len(numbers)} numbers in all\neverybody else: that number in {same} of {len(others)} ({second})")
    # Did the numbers begin anew in between? Then each hour has one, and the day has several.
    print("\n| hour | its numbered lines | with that hour's commonest | the day's |\n|---|---:|---:|---:|")
    hours = collections.defaultdict(list)
    for line in its:
        hours[datetime.datetime.fromtimestamp(line["at"] / 1_000, ZONE).strftime("%H")].append(line["voice"])
    for hour, of in sorted(hours.items()):
        print(f"| {hour} | {len(of)} | {collections.Counter(of).most_common(1)[0][1]} | {of.count(common)} |")
    return first, second


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("files", nargs="+")
    asks.add_argument("--day"), asks.add_argument("--from", dest="since", default="00:00"), asks.add_argument("--to", dest="until", default="23:59")
    args = asks.parse_args()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day} {clock}").replace(tzinfo=ZONE).timestamp() * 1_000)
    show(lines(args.files, ms(args.since), ms(args.until)) if args.day else lines(args.files))


if __name__ == "__main__":
    main()
