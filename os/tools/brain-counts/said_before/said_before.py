#!/usr/bin/env python3
"""How often does the lamp say the very same words again, and what would it win to have their sound at once?

    python3 -B -I said_before.py RUN... [--kept 20,50,100] [--words]

A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "b": body}. Only counts and times come
out; --words shows the commonest themselves, and of those only what was said in five runs or more.

The voice cuts an answer into pieces (`voice/saying`). While the first is made somebody waits; each later one is made while
the one before it sounds. So the first piece alone is counted for the time. What is "kept" is chosen from the first half of
the talks and tried on the second: chosen and tried on the same ones, it would look better than it is.
"""
import collections, gzip, json, os, re, sys

TOPIC = re.compile(r'\{"t": ?"(voice/saying|speak/say/goal/done|voice/line)"')
FIRST_BYTES = 300                  # the first piece of a talk carries its claim, the later ones don't
AT_ONCE_MS = 40                    # a sound that is here already is heard after so long (the lamp, 27 Dec: 35 ms)
LATE_MS = 1050


def rows(run):
    path = os.path.join(run, "bus.jsonl")
    with (open(path, errors="replace") if os.path.exists(path) else gzip.open(path + ".gz", "rt", errors="replace")) as lines:
        for line in lines:
            if TOPIC.match(line):
                try:
                    row = json.loads(line)
                    yield row["at"], row["t"], row["b"]
                except (ValueError, KeyError):
                    continue


def plain(words):
    return " ".join(words.split())


def talks(run):
    """Each talk of a run: when its words were asked (None where that wasn't recorded), its pieces and when the first sounded."""
    asked, found = [], {}
    for at, topic, body in sorted(rows(run), key=lambda row: row[0]):
        if topic == "speak/say/goal/done":
            if body.get("status") == "ok" and body.get("request_bytes", 0) > FIRST_BYTES:
                asked.append(at)
        elif topic == "voice/saying" and plain(body.get("words", "")):
            talk = found.setdefault(body["of"], {"at": at, "pieces": {}, "run": os.path.basename(run.rstrip("/"))})
            talk["pieces"].setdefault(body["at"], plain(body["words"]))
    for talk in sorted(found.values(), key=lambda talk: talk["at"]):
        before = [at for at in asked if at <= talk["at"] and talk["at"] - at < 9_000]
        talk["waited"] = talk["at"] - before[-1] if before else None
        if before:
            asked.remove(before[-1])
        yield talk


def share(some, all_):
    return f"{some} of {all_}" + (f" ({100 * some / all_:.0f} %)" if all_ else "")


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def count(all_talks, kept=(20, 50, 100)):
    """The numbers, by name."""
    all_talks = sorted(all_talks, key=lambda talk: talk["at"])
    first = [talk["pieces"][min(talk["pieces"])] for talk in all_talks]
    pieces = [words for talk in all_talks for _, words in sorted(talk["pieces"].items())]

    def again(said):
        seen, more = set(), 0
        for words in said:
            more += words in seen
            seen.add(words)
        return more

    half = len(all_talks) // 2
    common = collections.Counter(first[:half]).most_common()
    later = list(zip(all_talks[half:], first[half:]))
    told = {
        "talks": len(all_talks), "pieces": len(pieces), "pieces said before": again(pieces), "first pieces said before": again(first),
        "different first pieces": len(set(first)), "tried on": len(later), "kept": {},
    }
    for most in kept:
        chosen = {words for words, _ in common[:most]}
        hits = [talk for talk, words in later if words in chosen]
        waits = [talk["waited"] for talk in hits if talk["waited"] is not None]
        told["kept"][most] = {
            "hits": len(hits), "timed": len(waits), "waited, middle": middle(waits), "late": sum(wait >= LATE_MS for wait in waits),
            "won a hit, middle": max(0, middle(waits) - AT_ONCE_MS) if waits else None,
            "won over all talks": round(sum(max(0, wait - AT_ONCE_MS) for wait in waits) / max(1, sum(talk["waited"] is not None for talk, _ in later))),
        }
    others = [talk["waited"] for talk, _ in later if talk["waited"] is not None]
    told["waited in all, middle"], told["late in all"], told["timed in all"] = middle(others), sum(wait >= LATE_MS for wait in others), len(others)
    return told


def main(args):
    words = "--words" in args
    kept = (20, 50, 100)
    if "--kept" in args:
        at = args.index("--kept")
        kept = tuple(int(n) for n in args[at + 1].split(","))
        del args[at:at + 2]
    runs = [arg for arg in args if not arg.startswith("--")]
    found = []
    for run in runs:
        try:
            found += talks(run)
        except OSError as why:
            print(f"left out: {os.path.basename(run.rstrip('/'))} ({why.strerror})", file=sys.stderr)
    if not found:
        sys.exit("no talk in any of them")
    told = count(found, kept)
    n = told["talks"]
    print(f"{len(runs)} runs, {n} talks, {told['pieces']} pieces")
    print(f"pieces said word for word before: {share(told['pieces said before'], told['pieces'])}")
    print(f"first pieces said before:         {share(told['first pieces said before'], n)}, {told['different first pieces']} different ones")
    print(f"chosen from the first half, tried on the {told['tried on']} talks of the second (from the words asked to the first sound: "
          f"middle {told['waited in all, middle']} ms, late {share(told['late in all'], told['timed in all'])}):")
    for most, one in told["kept"].items():
        print(f"  the {most:3} commonest: {share(one['hits'], told['tried on'])} begin with one; those waited {one['waited, middle']} ms in the middle, "
              f"late {share(one['late'], one['timed'])}; won {one['won a hit, middle']} ms for each, {one['won over all talks']} ms over all talks")
    if words:
        runs_of = collections.defaultdict(set)
        for talk in found:
            runs_of[talk["pieces"][min(talk["pieces"])]].add(talk["run"])
        common = collections.Counter(talk["pieces"][min(talk["pieces"])] for talk in found)
        for said, times in common.most_common(max(kept)):
            if len(runs_of[said]) >= 5:
                print(f"  {times:4} times in {len(runs_of[said]):3} runs  {said}")


if __name__ == "__main__":
    main(sys.argv[1:])
