#!/usr/bin/env python3
"""Whether one of its skills fits is asked "when something has changed, never by a clock" (`thought/src/fits.rs`). In a busy room it was asked every 1.5 s, 2,882 times in 141 minutes
(28 Dec). What was different each time? From the lamp's own record: the world as it was stands beside each question. No model is asked, no words are printed.

    what_asks.py [--from 10:00] [--at 13:55] [--to 16:16] DAY...
    what_asks.py --test

Two questions behind each other are compared by what `Stream::changed` and `each_news` go by, as far as the world tells it: codes, ids and times, no words. *Alone* is a question for which that
was the only difference. *Nothing of these* is one whose cause the world doesn't show: something the thinking keeps for itself.

**What I'd take for shown, before any run:** a cause is worth mending if it stands alone behind 2 in 10 questions or more, and no skill's moment comes by it (no pick within the hour that
only it can explain, as `picks` says)."""
import argparse, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from said_by_itself import lines, of, seconds  # noqa: E402

# What the lamp did or said itself is no news to this question.
ITS_OWN = {"said", "did", "act", "light", "moved", "outcome"}


def facts(world, kinds):
    """What a question is compared by, each thing under its own name."""
    get = lambda *path: of(world, path)
    pick = lambda value, *names: tuple(value.get(name) for name in names) if isinstance(value, dict) else None
    people = [one for one in get("people") or [] if isinstance(one, dict)]
    light = get("self", "light")
    desk = dict(get("signals", "desk") or {})
    desk.pop("for_s", None), desk.pop("sitting_s", None), desk.pop("posture", None)
    for part in ("last_seen", "seen_more"):
        if isinstance(desk.get(part), dict):
            desk[part] = {name: value for name, value in desk[part].items() if name not in ("watched_s", "work")}
    out = {
        "a face with another track": sorted(str(one.get("track")) for one in people),
        "who a face is": sorted(str(one.get("person")) for one in people if one.get("person")),
        "somebody here or not, or since when": pick(get("here"), "someone", "since_us", "nobody_since_us", "unwatched"),
        "at the desk": json.dumps(desk, sort_keys=True),
        "just stood up": bool(get("signals", "stood_up")),
        "the air": pick(get("air"), "feel", "dust", "since_us", "stuffy_since_us"),
        "dark or light before its eyes": get("seen", "light", "dark"),
        "the person's own light": pick(light, "on", "colour", "level") if isinstance(light, dict) and light.get("whose") == "person" else None,
        "the room busy or quiet": get("room"),
        "muted, private or quiet hours": (get("muted"), get("privacy"), get("quiet_hours")),
        "a part of it unwell": sorted(f"{one.get('part')} {one.get('level')}" for one in get("unwell") or [] if isinstance(one, dict)),
        "a hand on it": get("self", "hand", "pushed"),
        "another minute": (get("at_ms") or 0) // 60_000,
    }
    news = collections.defaultdict(set)
    for entry in get("happened", "entries") or []:
        part = entry.get("part") if isinstance(entry, dict) else None
        kind = kinds.get(part) or (entry.get("kind") if isinstance(entry, dict) else None) or "not told"
        if kind not in ITS_OWN:
            news[{"heard": "a line heard", "judged": "for whom a line was"}.get(kind, f"it happened: {kind}")].add(part or json.dumps(entry, sort_keys=True))
    return out, news


# Counts and ages that move by themselves, and what stands under a name of its own above.
MOVES = re.compile(r"(_ms_ago|_s|at_ms|seq|at_us|for_s|here_s|window_left_ms|share|height|mood|breath|motors|happened|news|picture|watched|level|last_us|until_us|room|people|air|\.n)(\.|$)")


def paths(value, path=""):
    """Every field of the world by its path, with what it holds: only the path is ever printed. A key that is no name of a field (an id) is a star."""
    if isinstance(value, dict):
        for name, inside in value.items():
            yield from paths(inside, f"{path}.{name if re.fullmatch(r'[a-z][a-z_]*', name) else '*'}".lstrip("."))
    elif isinstance(value, list):
        yield path + "[]", json.dumps(value, sort_keys=True)
    else:
        yield path, json.dumps(value)


def unseen(before, after):
    """The fields that differ and that `facts` doesn't look at."""
    was, now = ({path: held for path, held in paths(world) if not MOVES.search(path)} for world in (before, after))
    return {path for path in was.keys() | now.keys() if was.get(path) != now.get(path)}


def differs(before, after):
    (was, old), (now, new) = before, after
    changed = {name for name in now if was[name] != now[name]}
    # Only what came counts: an entry goes out of the list by its age.
    return changed | {name for name in new if new[name] - old.get(name, set())}


class Asked:
    def __init__(self):
        self.kinds, self.all, self.picks, self.ended, self.end_of, self.beside = {}, [], set(), collections.Counter(), {}, {}

    def take(self, row):
        what, name, facts_ = row.get("what"), row.get("id") or "", row.get("facts") or {}
        if what == "part":
            text = row.get("text") or ""
            if text.startswith("{") and '"kind"' in text and len(text) < 20_000:
                try:
                    self.kinds[row["is"]] = str(json.loads(text).get("kind"))
                except ValueError:
                    pass
        elif name.endswith("-fits") and what == "facts":
            world = (row.get("words") or {}).get("world")
            if isinstance(world, dict):
                self.all.append((row["at_ms"], name, facts(world, self.kinds), bool(world.get("people_in_view")), [one.get("track") for one in world.get("people") or []], world))
                # The whole world of the last two is enough for what `facts` doesn't look at.
                if len(self.all) > 1:
                    *kept, last = self.all[-2]
                    if not differs(kept[2], self.all[-1][2]):
                        self.beside[name] = unseen(last, world) | ({"people, in another order"} if kept[4] != self.all[-1][4] else set())
                    self.all[-2] = (*kept, None)
        elif name.endswith("-fits") and what == "answered":
            self.ended[row["at_ms"], facts_.get("ended")] += 1
            self.end_of[name] = str(facts_.get("ended"))
        elif what == "turn" and facts_.get("kind") == "skill":
            self.picks.add(facts_.get("cause"))


def show(name, asked, since, until):
    mine = [one for one in asked.all if since <= one[0] < until]
    print(f"\n## {name}\n\nAsked {len(mine)} times. Apart: {seconds([b[0] - a[0] for a, b in zip(mine, mine[1:])])}. With a face in view {sum(one[3] for one in mine)}.")
    ends = collections.Counter()
    for (at, end), count in asked.ended.items():
        ends[end] += count * (since <= at < until)
    print("How they ended: " + " · ".join(f"{end} {count}" for end, count in ends.most_common() if count))
    every, alone, picked = collections.Counter(), collections.Counter(), collections.Counter()
    for before, after in zip(mine, mine[1:]):
        found = differs(before[2], after[2]) or {"nothing of these"}
        every.update(found)
        if len(found) == 1:
            alone.update(found)
        if after[1] in asked.picks:
            picked.update({" and ".join(sorted(found)) if len(found) < 3 else "three or more"})
    pairs = max(len(mine) - 1, 1)
    print("\n| what was different from the question before | in | alone | alone, in 100 |\n|---|---:|---:|---:|")
    for cause, count in every.most_common():
        print(f"| {cause} | {count} | {alone[cause]} | {100 * alone[cause] / pairs:.0f} |")
    # A question let go is asked anew at once, so what is different in the next one is what ended it.
    died = [(before, after) for before, after in zip(mine, mine[1:]) if asked.end_of.get(before[1], "").startswith(("moment_over", "over_"))]
    of_what = collections.Counter()
    for before, after in died:
        found = differs(before[2], after[2])
        lines_ = {name for name in found if name in ("a line heard", "for whom a line was")}
        faces = {name for name in found if name.startswith(("a face", "who a face", "it happened: fac", "it happened: near", "it happened: moved"))}
        rest = found - lines_ - faces
        of_what["nothing of these" if not found else "a sentence alone" if found == lines_ else "a face alone" if found == faces else "a sentence and a face" if not rest and faces and lines_
                else "one other thing: " + min(rest) if len(rest) == 1 and not lines_ | faces else "several"] += 1
    print(f"\n**What ended the {len(died)} that were let go,** by what was different in the next, after {seconds([after[0] - before[0] for before, after in died])}: "
          + (" · ".join(f"{cause} {count}" for cause, count in of_what.most_common()) or "none"))
    ids = {before[1]: after[1] for before, after in died}
    for name_, those in (("nothing of these", [one[1] for one in mine if one[1] in asked.beside]), ("nothing of these, and it had ended the one before", [after for after in ids.values() if after in asked.beside])):
        every_ = collections.Counter(path for one in those for path in asked.beside[one])
        alone_ = collections.Counter(path for one in those if len(asked.beside[one]) == 1 for path in asked.beside[one])
        print(f"\n**{name_}, {len(those)} times: which other field of the world differed** (in, alone): "
              + (" · ".join(f"`{path}` {count}, {alone_[path]}" for path, count in every_.most_common(24)) or "none") + f" · no field at all {sum(not asked.beside[one] for one in those)}")
    print("\n`picks`, any skill, by what was different: " + (" · ".join(f"{cause} {count}" for cause, count in picked.most_common()) or "none"))


def test():
    asked, t = Asked(), 1_798_435_020_000
    asked.take({"what": "part", "is": "p1", "text": json.dumps({"kind": "heard", "heard": {"words": "x"}})})
    asked.take({"what": "part", "is": "p2", "text": json.dumps({"kind": "said"})})
    world = lambda track, entries, at, **more: {"people": [{"track": track}], "people_in_view": 1, "at_ms": at, "here": {"someone": True, "since_us": 5}, "happened": {"entries": entries}, **more}
    said = lambda sign: {"self": {"sign": sign, "said": {"x9-1": 1}}}
    given = [world("a", [], 1000), world("b", [], 2000), world("b", [{"part": "p1"}], 3000), world("b", [{"part": "p1"}, {"part": "p2"}], 4000, **said("heard")), world("b", [{"part": "p2"}], 61_000, room="busy")]
    for n, one in enumerate(given):
        asked.take({"what": "facts", "id": f"r-{n}-fits", "at_ms": t + n * 1500, "words": {"world": one}})
        asked.take({"what": "answered", "id": f"r-{n}-fits", "at_ms": t + n * 1500 + 700, "facts": {"ended": "whole" if n else "moment_over"}})
    asked.take({"what": "turn", "id": "x", "facts": {"kind": "skill", "cause": "r-2-fits"}})
    found = [differs(a[2], b[2]) for a, b in zip(asked.all, asked.all[1:])]
    assert found == [{"a face with another track"}, {"a line heard"}, set(), {"another minute", "the room busy or quiet"}], found
    assert asked.end_of["r-0-fits"] == "moment_over" and asked.beside == {"r-3-fits": {"self.sign", "self.said.*"}}, asked.beside
    show("a test", asked, 0, t * 2)
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--test", action="store_true")
    p.add_argument("days", nargs="*", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    asked, last = Asked(), 0
    for file in [file for path in args.days for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]:
        for row in lines(file):
            last = max(last, row.get("at_ms") or 0)
            asked.take(row)
    if not last:
        sys.exit("no rows in there")
    day = datetime.datetime.fromtimestamp(last / 1000)
    clock = lambda told: int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000)
    edges = [clock(args.since), *sorted(map(clock, args.at)), clock(args.to)]
    for since, until in zip(edges, edges[1:]):
        show(f"{datetime.datetime.fromtimestamp(since / 1000):%H:%M} to {datetime.datetime.fromtimestamp(min(until, last) / 1000):%H:%M}", asked, since, until)
    return None


if __name__ == "__main__":
    main()
