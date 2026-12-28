#!/usr/bin/env python3
"""What the lamp says when its voice's service gives no sound: every ask that failed for it, what was asked next, and whether somebody ever heard why.

    python3 -B -I no_voice_came.py [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--each] [--journal FILE]... RUN...   |   no_voice_came.py --try

RUN: a folder with a file a topic, bus.jsonl[.gz] or day.*.jsonl[.gz], or such a file; {"t", "at", "b"} a line, or `pai-bus record`'s own. It wants act/progress and
voice/saying, and takes speaker/played, voice/now, hearing/line. FILE: a journal with `-o short-unix` or `short-iso-precise`, of pai-speak and pai-mind; of its lines only
those are printed that hold no word anybody said. No model, no sound. Ids are printed as their kind alone ("d", "found", "say"), numbered as they come.

A lamp keeps the sound of a few lines of its own for just this (`speak/src/keep.rs`): once an answer couldn't be made into sound, `pai-mind` says one of them
(`say_what_is_kept`). What each answer means, written before any run:
  - the failed ask is followed within 2 s by one that sounds within 1 s: the kept line came, and the wait before it is all there is to mend
  - followed by asks that fail likewise: whoever asks there doesn't know that the voice is gone. The fact to pass on is that, at the first of them
  - followed by nothing: that kind of ask has no kept line behind it at all"""
import argparse, base64, collections, datetime, glob, gzip, json, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("act/progress", "voice/saying", "speaker/played", "voice/now", "hearing/line")
SAFE = re.compile(r"(pai-speak: (?:\d+ letters from .*|\S+ can't say it .*|\S+: a part of it has no sound .*|.*nearer.*)|pai-mind: \S+: (?:it couldn't be said.*|the voice had no moment.*))$")


def files(name):
    if os.path.isdir(name):
        return sorted(glob.glob(os.path.join(name, "**", "*.jsonl*"), recursive=True))
    return [name]


def rows(names):
    for name in (one for given in names for one in files(given)):
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            for text in file:
                if not any(topic in text[:600] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic in TOPICS:
                        body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                        if isinstance(body, dict):
                            yield at, topic, body
                except (ValueError, KeyError, TypeError):
                    continue


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S.%f")[:-4]


def asks_of(all_rows):
    asks = {}
    for at, topic, body in sorted(all_rows, key=lambda row: row[0]):
        of = body.get("id") if topic == "act/progress" and body.get("kind") == "speech" else body.get("of") if topic in ("voice/saying", "speaker/played") else None
        if not of:
            continue
        one = asks.setdefault(str(of), {"first": at, "sound": None, "played": None, "letters": 0, "end": None, "why": None, "told": []})
        if topic == "voice/saying":
            one["sound"] = one["sound"] or at
            one["letters"] = max(one["letters"], body.get("at", 0) + len(body.get("words") or ""))
        elif topic == "speaker/played":
            one["played"] = one["played"] or at
        else:
            status = body.get("status")
            one["told"].append((at, status))
            if status in ("done", "failed", "stopped"):
                one["end"], one["how"], one["why"] = at, status, body.get("why")
    return dict(sorted(asks.items(), key=lambda item: item[1]["first"]))


def kind(of):
    return re.match(r"[a-z]+", of)[0] if re.match(r"[a-z]+", of) else "id"


def count(all_rows, each=False, say=print):
    asks = list(asks_of(all_rows).items())
    if not asks:
        say("no ask of the voice in it"); return None
    silent = [n for n, (_, one) in enumerate(asks) if one.get("how") == "failed" and one["sound"] is None or one.get("how") == "failed" and one["why"] == "unavailable"]
    say(f"{len(asks)} asks of the voice, {len(silent)} failed for want of a sound")
    out = collections.Counter()
    for n in silent:
        end = asks[n][1]["end"]
        after = [one for _, one in asks[n + 1:] if -200 <= one["first"] - end <= 2000]
        came = any(one["sound"] and one["sound"] - one["first"] <= 1000 for one in after)
        what = "a line that sounded at once" if came else "asks that didn't sound at once" if after else "nothing within 2 s"
        out[kind(asks[n][0]), what] += 1
    for (of, what), n in sorted(out.items()):
        say(f"- a silent ask of the kind \"{of}\", behind it {what}: {n}")
    shown = range(len(asks)) if each else sorted({m for n in silent for m in range(max(0, n - 2), min(len(asks), n + 3))})
    say("\n| asked | what | first sound after | heard after | end after | how | letters |\n|---|---|---:|---:|---:|---|---:|")
    for n in shown:
        of, one = asks[n]
        gone = lambda key: f"{(one[key] - one['first']) / 1000:.2f}" if one[key] else "–"
        say(f"| {clock(one['first'])} | {kind(of)} {n} | {gone('sound')} | {gone('played')} | {gone('end')} | {one.get('how') or 'not told'} {one['why'] or ''} | {one['letters']} |")
    return dict(out)


def journal(names, since, until, say=print):
    for name in names:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            lines = file.readlines()
        kept = []
        for line in lines:
            if (found := SAFE.search(line.rstrip())) and (when := re.match(r"(\d{9,}\.\d+)|(\d{4}-\d\d-\d\dT[\d:.,]+)([+-]\d\d:?\d\d)?", line)):
                at = float(when[1]) if when[1] else datetime.datetime.fromisoformat((when[2].replace(",", ".") + (when[3] or "+07:00"))).timestamp()
                now = clock(at * 1000)
                if (not since or now >= since) and (not until or now < until):
                    kept.append(f"  {now}  {found[1]}")
        say(f"\njournal: {len(lines)} lines, {len(kept)} of them here")
        for line in kept:
            say(line)


def trying():
    t0 = 1_798_300_000_000
    end = lambda at, of, how, why=None: (t0 + at, "act/progress", {"id": of, "kind": "speech", "status": how, "why": why})
    said = lambda at, of: (t0 + at, "voice/saying", {"of": of, "at": 0, "words": "Hi."})
    quiet = lambda *_: None
    day = [end(0, "d-1-s1", "waits"), end(8000, "d-1-s1", "failed", "unavailable"), end(8100, "d-2-s1", "waits"), said(8150, "d-2-s1"), end(9000, "d-2-s1", "done"),
           end(20_000, "found-1", "waits"), end(28_000, "found-1", "failed", "unavailable"), end(28_100, "found-2", "waits"), end(36_000, "found-2", "failed", "unavailable")]
    assert count(day, say=quiet) == {("d", "a line that sounded at once"): 1, ("found", "asks that didn't sound at once"): 1, ("found", "nothing within 2 s"): 1}
    assert SAFE.search("1798.5 lamp pai-mind[1]: pai-mind: d-1: it couldn't be said: a line that is kept is")
    assert not SAFE.search("1798.5 lamp pai-mind[1]: pai-mind: line l-1: somebody's words")
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="*"); ask.add_argument("--from", dest="since"); ask.add_argument("--to", dest="until"); ask.add_argument("--each", action="store_true")
    ask.add_argument("--journal", action="append", default=[]); ask.add_argument("--try", dest="trying", action="store_true")
    given = ask.parse_args()
    if given.trying:
        trying(); sys.exit()
    inside = lambda at: (not given.since or clock(at) >= given.since) and (not given.until or clock(at) < given.until)
    count((row for row in rows(given.runs) if inside(row[0])), given.each)
    journal(given.journal, given.since, given.until)
