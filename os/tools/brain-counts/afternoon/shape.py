#!/usr/bin/env python3
"""What an hour among people is like for the lamp, in numbers alone: from these the scene `made-afternoon` is drawn.

    python3 -B -I shape.py [--from HH:MM] [--to HH:MM] RUN...
    python3 -B -I shape.py --test

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}. It reads hearing/turn, hearing/line, call/verdict, call/pause, name/heard,
act/progress and humans/faces/tracked. It prints counts, seconds and shares: no word, no name, no id, no place and no time of day.

**lines**: how many a minute, how long, of how many words, the quiet between two; how many had the lamp's name surely (0.9), were for the lamp, held another's
words too, and were answered; how long a line with the name stayed open.
**faces**: how tall each ever was, also those from across the room; how many near ones at once (a tenth of the picture tall); how long one number lasts; and each new number: did it come where another had gone less than
3 s before (within one face's width: the same face again, most likely), or anywhere else."""
import argparse, collections, datetime, gzip, json, os, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/turn", "hearing/line", "call/verdict", "call/pause", "name/heard", "act/progress", "humans/faces/tracked")
TOPIC = re.compile(r'"t"\s*:\s*"([^"]+)"')
SURE, NEAR, AGAIN_S, HOLE_S = 0.9, 0.1, 3, 10


def rows(run, first, last):
    name = next(path for path in (os.path.join(run, one) for one in ("bus.jsonl", "bus.jsonl.gz")) if os.path.exists(path))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            found = TOPIC.search(text[:400])
            if found and found[1] not in TOPICS:
                continue
            try:
                one = json.loads(text)
                topic, at, body = one["t"], one["at"], one["b"]
            except (ValueError, KeyError, TypeError):
                continue
            time = datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
            if topic in TOPICS and isinstance(body, dict) and first <= time < last:
                yield at / 1000, topic, body


class Hour:
    def __init__(self):
        self.lines, self.names, self.answered, self.spoken = {}, {}, set(), 0
        self.faces, self.gone, self.kept, self.new, self.looks = {}, [], [], collections.Counter(), collections.Counter()
        self.last_look, self.watched, self.first, self.last = None, 0.0, None, None
        self.all = {}

    def take(self, at, topic, body):
        self.first, self.last = self.first or at, at
        if topic == "humans/faces/tracked":
            return self.look(at, body.get("faces") or [])
        if topic == "act/progress":
            if body.get("kind") == "speech" and body.get("status") == "started":
                self.spoken += 1
            return None
        if topic == "name/heard":
            if (body.get("score") or 0) >= SURE and body.get("hearing"):
                # The numbers begin anew with the program, so a minute goes with each.
                self.names.setdefault((body["hearing"], at // 60), at)
            return None
        name = body.get("line")
        if not name:
            return None
        line = self.lines.setdefault(name, {"from": at, "to": None, "for": None, "words": 0, "lamp": False, "others": False, "over": None})
        if topic == "hearing/line":
            line["words"] = len((body.get("words") or "").split()) or line["words"]
            line["for"] = (body.get("sound") or {}).get("for_ms", line["for"])
            line["others"] |= bool(body.get("another_voice"))
            if body.get("final") and not body.get("since_name"):
                line["over"] = line["over"] or at
        elif topic == "call/pause":
            line["others"] |= bool(body.get("theirs") or body.get("others_follow"))
        elif topic == "call/verdict" and body.get("settled"):
            line["lamp"] = bool((body.get("called") or {}).get("open"))
        return None

    def look(self, at, faces):
        # Every face the eyes tell of, also from across the room: by its number, how tall it ever was, and for how long it was told.
        for one in faces:
            tall, began, _ = self.all.get(one["id"], (0, at, at))
            self.all[one["id"]] = (max(tall, one["ymax"] - one["ymin"]), began, at)
        near = {one["id"]: ((one["xmin"] + one["xmax"]) / 2, one["ymax"] - one["ymin"]) for one in faces if one["ymax"] - one["ymin"] >= NEAR}
        if self.last_look is not None and at - self.last_look > HOLE_S:
            # A hole in the recording ends every number without saying anything of it.
            self.faces, self.gone = {}, []
        elif self.last_look is not None:
            self.looks[len(near)] += at - self.last_look
            self.watched += at - self.last_look
        self.last_look = at
        for name in [name for name in self.faces if name not in near]:
            began, last, place = self.faces[name]
            if at - last > 1:
                self.kept.append(last - began)
                self.gone.append((last, place))
                del self.faces[name]
        # Waiting a second for one that flickers, a new number may stand there before the old one is let go.
        leaving = [(last, place) for name, (_, last, place) in self.faces.items() if name not in near]
        for name, place in near.items():
            if name in self.faces:
                self.faces[name] = (self.faces[name][0], at, place)
                continue
            same = any(at - last < AGAIN_S and abs(place[0] - was[0]) <= max(place[1], was[1]) for last, was in self.gone + leaving)
            self.new["where one had just gone" if same else "elsewhere"] += 1
            self.faces[name] = (at, at, place)
        self.gone = [one for one in self.gone if at - one[0] < AGAIN_S]

    def tell(self):
        said = sorted((line for line in self.lines.values() if line["words"]), key=lambda line: line["from"])
        minutes = max((self.last or 0) - (self.first or 0), 1) / 60
        sure = sorted(self.names.values())
        named = [line for line in said if any(line["from"] - 1.5 <= at <= (line["over"] or line["from"] + 5) for at in sure)]
        gaps = [max(after["from"] - (before["over"] or before["from"]), 0) for before, after in zip(said, said[1:])]
        print(f"## {minutes:.0f} min\n\n| lines | |\n|---|---:|")
        print(f"| with words, a minute | {len(said) / minutes:.1f} |\n| with none, a minute | {(len(self.lines) - len(said)) / minutes:.1f} |")
        print(f"| the name surely in it | {len(named)} |\n| for the lamp | {sum(line['lamp'] for line in said)} |\n| the name, and others' words too | {sum(line['others'] for line in named)} |")
        print(f"| times the lamp spoke | {self.spoken} |")
        print("\n| seconds or words | a tenth | a quarter | middle | three quarters | nine tenths |\n|---|---:|---:|---:|---:|---:|")
        spread("a line's length, s", [line["for"] / 1000 for line in said if line["for"]])
        spread("its words", [line["words"] for line in said])
        spread("quiet until the next, s", gaps)
        spread("open with the name in it, s", [line["over"] - line["from"] for line in named if line["over"]])
        spread("open without, s", [line["over"] - line["from"] for line in said if line["over"] and line not in named])
        spread("one face number lasts, s", self.kept)
        spread("every face, how tall at most, hundredths of the picture", [100 * tall for tall, _, _ in self.all.values()])
        spread("every face, told for, s", [until - since for _, since, until in self.all.values()])
        for bar in (10, 15, 20, 25, 30):
            some = [until - since for tall, since, until in self.all.values() if 100 * tall >= bar]
            print(f"| at least {bar} tall once: {len(some)} of {len(self.all)}, {len(some) / minutes:.1f} a minute | | | | | |")
        print("\n| near faces at once | share of the time |\n|---|---:|")
        for many, seconds in sorted(self.looks.items()):
            print(f"| {many} | {100 * seconds / max(self.watched, 1):.0f} of 100 |")
        print(f"\nnew face numbers: {sum(self.new.values())}, {', '.join(f'{how} {n}' for how, n in self.new.most_common()) or 'none'}\n")


def spread(what, values):
    values = sorted(values)
    at = lambda share: f"{values[min(int(len(values) * share), len(values) - 1)]:.1f}" if values else "-"
    print(f"| {what} ({len(values)}) | {' | '.join(at(share) for share in (0.1, 0.25, 0.5, 0.75, 0.9))} |")


def test():
    import contextlib, io  # noqa: E401
    at, told = 1_798_000_000_000, []
    say = lambda s, topic, body: told.append({"t": topic, "at": at + int(s * 1000), "b": body})
    face = lambda name, x: {"id": name, "xmin": x, "xmax": x + 0.2, "ymin": 0.2, "ymax": 0.5}
    for n in range(60):
        # One face whose number changes at 5 s in its place, and one that comes at 8 s at the other side.
        say(n / 5, "humans/faces/tracked", {"faces": [face("secret-a" if n < 25 else "secret-b", 0.1)] + ([face("secret-c", 0.7)] if n >= 40 else [])})
    say(2, "hearing/turn", {"line": "l-1", "state": "began"})
    say(2.5, "name/heard", {"hearing": "h", "score": 0.99})
    say(6, "call/pause", {"line": "l-1", "theirs": [1, 2]})
    say(7, "hearing/line", {"line": "l-1", "final": True, "words": "Zanzibar is secret", "sound": {"for_ms": 4000}})
    say(7.1, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True}})
    say(9, "hearing/line", {"line": "l-2", "final": True, "words": "Zanzibar"})
    told.sort(key=lambda one: one["at"])
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.writelines(json.dumps(one) + "\n" for one in told)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            main(["--from", "00:00", folder])
    text = out.getvalue()
    for want in ("new face numbers: 3, elsewhere 2, where one had just gone 1", "| the name surely in it | 1 |", "| for the lamp | 1 |", "| the name, and others' words too | 1 |",
                 "| a line's length, s (1) | 4.0 |", "| its words (2) | 1.0 |", "| open with the name in it, s (1) | 5.0 |"):
        assert want in text, f"{want}\n{text}"
    assert not re.search(r"secret|zanzibar|l-1", text, re.I), text
    print("ok")


def main(given):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="first", default="00:00")
    p.add_argument("--to", dest="last", default="24:00")
    p.add_argument("--test", action="store_true")
    p.add_argument("runs", nargs="*", metavar="RUN")
    args = p.parse_args(given)
    if args.test:
        return test()
    hour = Hour()
    for run in args.runs or p.error("no RUN"):
        for row in rows(run, args.first, args.last):
            hour.take(*row)
    return hour.tell()


if __name__ == "__main__":
    main(sys.argv[1:])
