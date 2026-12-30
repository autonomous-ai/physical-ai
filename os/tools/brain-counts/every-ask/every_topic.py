"""Of every topic in a real lamp's record: is each message there, in order and in time, by its writer's own numbers and its own declaration (the PM, 30 December 2026, #13165)?
usage: python3 -B every_topic.py RECORD... [--from WHEN] [--to WHEN] [--without WHEN-WHEN ...] [--thinned TOPIC ...] [--only TOPIC ...] [--build BUILD]
RECORD, WHEN, --without and --thinned as in delivered.py; one lamp a call. --build: print a ROW and a SCORE line for each topic as well.

- **missing**: a writer numbers what it sends from its start on; a number that isn't here never reached the recorder, one reader of the topic more. Whether the topic's own readers
  got it isn't in a record: `pai-bus drops` tells that. One the bus refused leaves no hole (see delivered.py), nor does what came before the first or behind the last.
- **late**: only for a topic that is declared to come at least so often. The bus itself calls it late when none has come for twice as long, and so does this. A program may be silent on
  purpose, as eyes that are shut: so late ones are told beside the score and aren't in it.
- **stops, begins**: a topic that is said steadily and is over long before the record is, or begins long after it. The recorder's file was full, or the program was down.
  One that promises no time shows it only by its last message, which stands in each row: behind that nothing can be missing by the numbers.
  **read to**: a packed file that was taken before its end; what the topic did behind that isn't known.
- By what went on: as in delivered.py. A topic with fewer than ten occasions of a kind has 0 there; one that comes only as something happens may be whole and have a low score.

It prints topics, programs, counts and times, never a word. Bars, set before the first run: none missing, none out of order."""
import collections, json, multiprocessing, os, sys, zlib

import delivered
from every_ask import clock, code, moment, opened, when

WORKERS = 4
LATE = 2  # `Declaration::period_ms`: "a subscriber calls the topic late when none has come for more than twice as long".
HOLES_SHOWN = 4
GOING = ("hearing/turn", "act/progress")
LONG = "eight hours on end"
TWICE = "Twice at the same time: "
KINDS = (*delivered.KINDS, LONG)


def paths_of(names):
    for name in names:
        if not os.path.isdir(name):
            yield name
            continue
        for folder, _, files in sorted(os.walk(name)):
            yield from (os.path.join(folder, one) for one in sorted(files) if one.endswith((".jsonl", ".jsonl.gz")))


def lines_of(path, notes):
    with opened(path) as file:
        try:
            yield from file
        except (EOFError, zlib.error):
            notes.append(f"**{os.path.basename(path)} ends in the middle of its packing:** it is read up to there")


def begins_with(path):
    """The one topic of a file of `pai-bus record`; None for a file with several. One that goes on from another may begin in the middle of a line."""
    for line in lines_of(path, []):
        try:
            one = json.loads(line)
        except ValueError:
            continue
        return one.get("topic") if "declaration" in one else (one.get("header") or {}).get("topic") if "n" not in one else None
    return None


def jobs_of(names):
    """[[path, ...]]: a topic that lies in two files is read in one go."""
    by = collections.defaultdict(list)
    for path in dict.fromkeys(paths_of(names)):
        by[begins_with(path) or path].append(path)
    return sorted(by.values(), key=lambda paths: -sum(map(os.path.getsize, paths)))


def going_of(jobs, begins, ends):
    going = delivered.Going()
    for path in (path for paths in jobs for path in paths):
        if begins_with(path) not in (*GOING, None):
            continue
        for line in lines_of(path, []):
            head, at = delivered.head_of(line)
            if head is None or head.get("topic") not in GOING or not begins <= head["at_unix_ms"] / 1000 < ends:
                continue
            body = delivered.body_of(line, at)
            if isinstance(body, dict):
                going.hears(head["topic"], body, head["at_unix_ms"] / 1000)
    going.readers = None  # Not asked here, and it can't be handed to a worker.
    return going.settled()


def first_of(jobs):
    out = []
    for path in (path for paths in jobs for path in paths):
        for line in lines_of(path, []):
            head, _ = delivered.head_of(line)
            if head is not None:
                out.append(head["at_unix_ms"] / 1000)
                break
    return min(out, default=None)


def told(job):
    """({topic: what is to be told of it}, notes) of the files of one job."""
    paths, begins, ends, without, thinned, only, going = job
    periods, declared, notes, bare = {}, set(), [], 0
    # {topic: {(source, boot): {number: when}}}: copies of one record may overlap, and what stands in two of them is one message.
    came, back = collections.defaultdict(lambda: collections.defaultdict(dict)), collections.Counter()
    for path in paths:
        last = {}
        for line in lines_of(path, notes):
            head, _ = delivered.head_of(line)
            if head is None:
                if '"declaration"' in line[:200]:
                    try:
                        one = json.loads(line)
                        declared.add(one["topic"])
                        periods[one["topic"]] = (one["declaration"] or {}).get("period_ms")
                    except (ValueError, KeyError, TypeError):
                        bare += 1
                elif '"recording"' not in line[:20] and '"notice"' not in line[:300] and '"payload_skipped"' not in line:
                    bare += 1
                elif '"payload_skipped"' in line:
                    # Sound and pictures are left out by `record-all`, and their header stands there.
                    at = line.find('"header"')
                    try:
                        head = delivered.HEAD.raw_decode(line, line.index("{", at))[0]
                    except ValueError:
                        bare += 1
            if head is None:
                continue
            name, seen = head["topic"], head["at_unix_ms"] / 1000
            if (only and name not in only) or not begins <= seen < ends:
                continue
            key, number = (head["source"], head["boot"]), head["seq"]
            back[name] += number <= last.get((name, key), 0)
            last[name, key] = number
            came[name][key].setdefault(number, seen)
    # Up to here `notes` has a line for each file that was cut short: a topic that says nothing up to there may have spoken behind it.
    cut = bool(notes)
    if bare:
        notes.append(f"**{', '.join(map(os.path.basename, paths))}: {bare} lines without a writer's number,** so nothing can be told of them")
    out = {name: {"cut": cut} for name in declared if name not in came and (not only or name in only)}
    for name, writers in came.items():
        topic = delivered.Topic()
        for (source, boot), its in writers.items():
            topic.numbers["", source, boot] = sorted(its)
            topic.when["", source, boot] = [its[number] for number in sorted(its)]
        notes += [f"{TWICE}{source}, on `{name}`: opened twice, or two lamps in one count" for source in delivered.twice_at_once(topic)]
        sent, recorded, missing, _, who = delivered.numbers_of(topic)
        times = sorted({at for its in topic.when.values() for at in its})
        period = periods.get(name)
        gaps = [(b - a, a) for a, b in zip(times, times[1:]) if not any(a < y and b > x for x, y in without)]
        out[name] = {
            "cut": cut, "who": who, "starts": len({key[1:] for key in topic.numbers}), "sent": sent, "recorded": recorded, "missing": missing, "back": back[name],
            "period": period, "late": sum(gap * 1000 > LATE * period for gap, _ in gaps) if period else None, "longest": max(gaps, default=None),
            "first": times[0], "last": times[-1], "holes": holes_of(topic) if name not in thinned else [], "thinned": name in thinned,
            "kinds": {kind: tuple(its) for kind, its in delivered.by_kind(topic, going, []).items()}, "hours": delivered.hours_of(topic, begins),
            "anew": anew_of(topic)}
    return out, notes


def anew_of(topic):
    """[(who, when its first message after the last of the one before came, how long after)] of each writer begun anew."""
    by = collections.defaultdict(list)
    for (_, source, _), whens in topic.when.items():
        by[source].append((min(whens), max(whens)))
    return [(source, first, first - last) for source, spans in sorted(by.items()) for (_, last), (first, _) in zip(sorted(spans), sorted(spans)[1:])]


def holes_of(topic):
    """[(how many, when the one before was said)], the largest first."""
    out = []
    for key, numbers in topic.numbers.items():
        out += [(b - a - 1, at) for a, b, at in zip(numbers, numbers[1:], topic.when[key]) if b > a + 1]
    return sorted(out, key=lambda one: (-one[0], one[1]))


def main(args):
    names, begins, ends, without, thinned, only, build, into = [], None, None, [], set(), set(), None, None
    while args:
        arg = args.pop(0)
        if arg == "--from":
            begins = args.pop(0)
        elif arg == "--to":
            ends = args.pop(0)
        elif arg == "--without":
            without.append(args.pop(0).split("-"))
        elif arg == "--build":
            build = args.pop(0)
        elif arg in ("--thinned", "--only"):
            into = thinned if arg == "--thinned" else only
            into.add(args.pop(0))
        else:
            names.append(arg)
    if not names:
        sys.exit(__doc__)
    jobs = jobs_of(names)
    first = first_of(jobs)
    if first is None:
        sys.exit("no message with its writer's number in this record")
    begins, ends = when(begins, first) if begins else first, when(ends, first) + 60 if ends else float("inf")
    without = [(when(a, first), when(b, first) + 60) for a, b in without]
    going = going_of(jobs, begins, ends)
    with multiprocessing.Pool(min(WORKERS, len(jobs))) as pool:
        def ask(jobs):
            return list(zip(jobs, pool.map(told, [(paths, begins, ends, without, thinned, only, going) for paths in jobs], 1)))
        done = ask(jobs)
        # Does a topic come out of two jobs, as from its own file and one with many, none may take the other's place: they are read again as one.
        while (shared := shared_by(done)):
            done = [one for one in done if one[0] not in shared] + ask([[path for paths in shared for path in paths]])
    topics, notes = {}, []
    for _, (its, said) in done:
        topics.update(its)
        notes += said
    delivered.refuse_two({note[len(TWICE):].split(",")[0] for note in notes if note.startswith(TWICE)})
    here = {name: one for name, one in sorted(topics.items()) if "who" in one}
    if not here:
        sys.exit("nothing in this stretch")
    began, over = min(one["first"] for one in here.values()), max(one["last"] for one in here.values())
    full = range(int((over - begins) // delivered.HOUR_S))
    for one in here.values():
        one["kinds"][LONG] = tuple(delivered.on_end(*one["hours"], full))
    show(here, {cut: sorted(name for name, one in topics.items() if "who" not in one and one["cut"] == cut) for cut in (False, True)}, notes, began, over, build)


def shared_by(done):
    """The first jobs found that have a topic in common."""
    by = collections.defaultdict(list)
    for paths, (its, _) in done:
        for name in its:
            by[name].append(paths)
    return next((jobs for jobs in by.values() if len(jobs) > 1), None)


def show(here, silent, notes, began, over, build):
    print(f"{moment(began):%Y-%m-%d}, {clock(began)} to {clock(over)}, from the lamp's own record: {len(here)} topics")
    print("".join(f"\n{note}" for note in sorted(notes)))
    if not any(name in here for name in GOING):
        print("\n**Neither `hearing/turn` nor `act/progress` is in this record,** so all counts as quiet")
    else:
        # What went on is told by these two: behind the last of them all would count as quiet.
        print("What went on goes by " + " and ".join(f"`{name}`, to {clock(here[name]['last'])}" for name in GOING if name in here) + f"; the record goes to {clock(over)}.\n")
    bad = [name for name, one in here.items() if not one["thinned"] and (one["missing"] or one["back"])]
    print(f"**{sum(not one['thinned'] for one in here.values()) - len(bad)} whole and in order, {len(bad)} not.**\n")
    print("| topic | said by | sent, by its writer's numbers | in the record | **missing** | **out of order** | promised every | late, by the bus's own rule | longest without one | first, last | begins, stops |\n|---|---|---:|---:|---:|---:|---:|---:|---|---|---|")
    for name, one in here.items():
        sent, missing, back = ("thinned", "-", "-") if one["thinned"] else (one["sent"], one["missing"], one["back"])
        edge = max(60, LATE * (one["period"] or 0) / 1000)
        ends = [word for word, far in ((f"begins {clock(one['first'])}", one["first"] - began > edge), (f"read to {clock(one['last'])}" if one["cut"] else f"**stops {clock(one['last'])}**", over - one["last"] > edge)) if one["period"] and far]
        longest = f"{one['longest'][0]:.1f} s, {clock(one['longest'][1])}" if one["longest"] else "-"
        print(f"| `{name}` | {', '.join(map(code, one['who']))}, {one['starts']} starts | {sent} | {one['recorded']} | {missing} | {back} | {str(one['period']) + ' ms' if one['period'] else '-'} | "
              f"{'-' if one['late'] is None else one['late']} | {longest} | {clock(one['first'])}, {clock(one['last'])} | {', '.join(ends) or '-'} |")
    if bad:
        print("\n## Where they are missing: the largest holes\n")
        for name in bad:
            holes = here[name]["holes"]
            print(f"- `{name}`: {here[name]['missing']} in {len(holes)} holes" + (": " + ", ".join(f"{n} behind {clock(at)}" for n, at in holes[:HOLES_SHOWN]) if holes else ""))
    anew = collections.defaultdict(list)
    for name, one in here.items():
        for source, first, after in one["anew"]:
            anew[source].append((first, after, name))
    if anew:
        # Said by each program once, by the topic that shows it first: the record can't tell a fall from a hand.
        print("\n## Begun anew, by a new number from 1: by a hand, a switch or a fall; the record can't say which\n")
        for source, its in sorted(anew.items()):
            times = []
            for first, after, name in sorted(its):
                if not times or first - times[-1][0] > delivered.APART_S:
                    times.append((first, after, name))
            print(f"- {code(source)}: " + ", ".join(f"{clock(first)}, {after:.1f} s behind its last on `{name}`" for first, after, name in times))
    print("\n## By what went on: there of all, and on how many occasions; fewer than ten count 0\n\n| topic | " + " | ".join(KINDS) + " | sum of the shares through six, times ten |\n|---|" + "---:|" * (len(KINDS) + 1))
    scores = {}
    for name, one in here.items():
        if one["thinned"]:
            continue
        cells, total = [], 0
        for kind in KINDS:
            right, cases, occasions = one["kinds"].get(kind, (0, 0, 0))
            if kind == "reader begun anew":
                cells.append("not in a record")
                continue
            total += right / cases if occasions >= delivered.ENOUGH else 0
            cells.append(f"{right} of {cases}, {occasions}")
        scores[name] = 10 * total / 6
        print(f"| `{name}` | " + " | ".join(cells) + f" | {scores[name]:.2f} |")
    print(f"\nEight hours on end: this record is {(over - began) / 3600:.1f} h from end to end. Of a run of eight full hours and more each hour is an occasion, and a wrong one if anything is missing in it.")
    for cut, words in ((False, "Listened to, and nobody said anything"), (True, "Not known, as the packed file was taken before its end and has nothing of this stretch")):
        if silent[cut]:
            print(f"\n**{words}:** " + ", ".join(f"`{name}`" for name in silent[cut]))
    if build:
        print()
        for name, score in scores.items():
            one = here[name]
            kinds = ", ".join(f"{kind} {right}/{cases} on {occasions}" for kind, (right, cases, occasions) in one["kinds"].items() if cases) or "none"
            print(f"`ROW | {name} | {one['recorded']} of {one['sent']} reached the recorder, {one['back']} out of order | test lamp, virtual 0, lamp, {moment(began):%d %b} {clock(began)[:5]} to {clock(over)[:5]} | kinds: {kinds} | build {build} | tested by Bus`")
            print(f"`SCORE | {name} | {int(score)} | {score:.2f} of 10`")


if __name__ == "__main__":
    main(sys.argv[1:])
