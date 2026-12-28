#!/usr/bin/env python3
"""How long does the thinking carry one thing on in its own notes, and what ends it? From the lamp's own record; no model is asked, and no word of it is printed.

    python3 -B -I notes.py [--since HH:MM] [--until HH:MM] DAY...     # memory's Record/day.*.jsonl, packed or not
    python3 -B -I notes.py --test                                      # on made-up steps, reads nothing

Each step writes "my notes", and the next is given them. Given "still curious how their knee is, ask when it is quiet", the subject stood in its thought or its next note in 29 of 32
moments, 19 times word for word (same_day.py noted, 28 Dec, #13038 8143408165). Is it so on the lamp, and for how long?

What is one thing: a word that stands in the notes from step to step, two steps without it at the most, for ten steps or more. Every step belongs to the longest such run over it, and words that
go together are one run. Which words count is a list of this script's (COMMON leaves out what every note has); it finds too many things rather than too few, so the long runs are the ones to look at.
For each: how long · in how many of its steps it is told of the thing elsewhere too (its time so far, the moment), and where not, it had it from its own note alone, or from its picture ·
how often it wished to say it · how it ended: as it was said, as something new came, or by itself.

Read, 28 Dec 15:42, 7,609 steps of our lamp: the note was word for word the one before 4,850 times, and yet nothing lasted ten minutes, eight at the most. So bar 3: nothing is built.
But "told elsewhere" had its own echo in it: what it wished and couldn't say stands in its time so far ("your act: talk ... (not said: they are talking)"), and what it said. So what comes from
outside, what is its own doing there and what is its own note are told apart now, and `wishes` puts Brain Loop's question (8144372236, 3): a thing it wished to say again and again, where did it have
it from each time? Written before that run: of the wishes that came five times or more, *in its note* in nine of ten and from outside in fewer than half: the note drives it. From outside in
half or more: it is told of it, and the note is no cause. Neither: its own unsaid wish, as it stands in the time so far, is what is left.

Written before any run (Brain Loop builds nothing on the notes before this, 8143557296, 4):
  1  it is a fault of its own if, of the runs of ten minutes or more, half or more are told of nowhere else in most of their steps. Then what is in a note needs an end that isn't "until said"
  2  "it comes back to the same" goes with it if in those runs it wished to say the thing three times or more in one of three
  3  if hardly any run lasts ten minutes, the count of 28 December was of the first minute alone, and nothing is built"""
import collections, datetime, gzip, json, pathlib, re, sys, zlib

COMMON = set("""about after again alone already also always answer answered asked asking aware back because been before being came come coming could curious didn does doing done down else even
every face feel feeling first from gone good have haven hello here hers herself himself into just keep keeping kept know knows last later left light like little long look looked looking maybe
mine moment more most much myself nobody notes nothing noticed once only other over people perhaps person quiet quietly remember right room said same saying says seem seems seen settled should
since some somebody someone something soon speak speaking spoke stay still talk talking tell than that their them then there these they thing think thinking this those time told turn turned
until very wait waiting want wanted wants watch watching were what when where whether which while will with wonder wondering would write yet your desk lamp ones minute minutes hour hours now
today morning afternoon evening night nice calm awake busy around away next near the and for are but not you she him her his its was has had can may did who how why out off one two any all
too let see saw got get say ask way day sit own our new put yes went here off isn don doesn hasn wasn won didn they've she's he's it's i'm i'll""".split())
SAYS = re.compile(r"^- (?:talk|when they turn to me|say)[^:]*:\s*(.+)$", re.M | re.I)
NOTES = re.compile(r"^(?:my )?notes:[ \t]*(.*)$", re.M | re.I)
OWN = re.compile(r'\n?Your notes from your last step: "([^\n]*)"')
# A line of what happened that is the lamp's own doing: its acts, its words, its wishes that came to nothing.
ITS_OWN = re.compile(r"^\s*- (?:[^,\n]{1,24} ago, )?your? .*$", re.M)
LEAST, GAP, LONG_S = 10, 2, 600


def words(text):
    found = (word for word in re.findall(r"[a-zà-ỹ]{3,}", text.lower()) if word not in COMMON)
    return {word[:-1] if word.endswith("s") and len(word) > 3 else word for word in found} - COMMON


def lines(path):
    """The rows of a day, the packed ones too; what is cut at its end is left."""
    with open(path, "rb") as file:
        packed = file.read(2) == b"\x1f\x8b"
    try:
        with (gzip.open if packed else open)(path, "rb") as file:
            for line in file:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue
    except (EOFError, OSError, zlib.error):
        return


def text_of(content, parts):
    if isinstance(content, dict):
        return parts.get(content.get("part"), content.get("text") if isinstance(content.get("text"), str) else "")
    if isinstance(content, list):
        return "\n".join(text_of(one, parts) for one in content)
    return content if isinstance(content, str) else ""


def told_words(messages, parts, known={}):
    """The words of what a step was told: from outside, of its own doing, and by its own note. A long part comes in hundreds of steps: read once."""
    found = [set(), set(), set()]
    for text in (text_of(one.get("content"), parts) for one in messages):
        key = hash(text)
        if key not in known:
            rest = OWN.sub("", text)
            split = (ITS_OWN.sub("", rest), "\n".join(ITS_OWN.findall(rest)), "\n".join(OWN.findall(text)))
            known[key] = [frozenset(map(sys.intern, words(one))) for one in split]
        for whole, some in zip(found, known[key]):
            whole |= some
    return found


def steps(paths):
    """(when in s, its notes, what it wished to say, what it was told beside its own notes, whether news began it, whether it had a picture)"""
    parts, asked, found = {}, {}, []
    for path in paths:
        for row in lines(path):
            if row.get("by") != "stream":
                continue
            if row.get("what") == "part":
                parts[row["is"]] = row["text"]
            elif row.get("what") == "asked":
                for part in row.get("parts") or []:
                    parts[part["is"]] = part["text"]
                facts = row.get("facts") or {}
                messages = (row.get("words") or {}).get("messages") or []
                # Not the opening: what it is taught stands there for every step.
                asked[row["id"]] = (told_words(messages[1:], parts), facts.get("cause") not in (None, "clock"), bool(facts.get("pictures")))
            elif row.get("what") == "answered":
                answer = (row.get("words") or {}).get("text")
                if row["id"] not in asked or not isinstance(answer, str) or "actions" not in answer:
                    continue
                told, news, picture = asked.pop(row["id"])
                note = NOTES.search(answer)
                outside, own, noted = told
                found.append((row["at_ms"] / 1000, note[1].strip() if note else "", " ".join(SAYS.findall(answer)), outside, news, picture, own, noted))
    return sorted(found, key=lambda step: step[0])


def runs(all_steps):
    """Each thing carried on: (first step, last step, its words)."""
    where = collections.defaultdict(list)
    for at, step in enumerate(all_steps):
        for word in words(step[1]):
            where[word].append(at)
    some = []
    for word, ats in where.items():
        first = last = ats[0]
        count = 1
        for at in ats[1:] + [None]:
            # A lamp that slept or was off carries nothing on.
            if at is not None and at - last <= GAP + 1 and all_steps[at][0] - all_steps[last][0] < 120:
                last, count = at, count + 1
                continue
            if count >= LEAST:
                some.append((count, first, last, word))
            if at is not None:
                first, last, count = at, at, 1
    some.sort(key=lambda run: (-(run[2] - run[1]), run[1]))
    whose, kept = [None] * len(all_steps), []
    for _, first, last, word in some:
        free = [at for at in range(first, last + 1) if whose[at] is None]
        if len(free) * 2 > last - first + 1:
            for at in free:
                whose[at] = len(kept)
            kept.append([first, last, {word}])
        else:
            # Beside a longer one for most of its time: the same thing in another word.
            other = collections.Counter(whose[at] for at in range(first, last + 1) if whose[at] is not None).most_common(1)[0][0]
            kept[other][2].add(word)
    return sorted(kept)


def told_of(run, all_steps):
    first, last, its = run
    span = all_steps[first:last + 1]
    has = [step for step in span if its & words(step[1])]
    elsewhere = sum(bool(its & step[3]) for step in has)
    alone_with_picture = sum(not its & step[3] and step[5] for step in has)
    wished = [at for at in range(first, last + 1) if its & words(all_steps[at][2])]
    new = last + 1 < len(all_steps) and any(step[4] for step in all_steps[last + 1:last + 3])
    end = "said" if wished and last - wished[-1] <= GAP else "news" if new else "by itself"
    return {"seconds": span[-1][0] - span[0][0], "steps": len(has), "elsewhere": elsewhere, "picture": alone_with_picture, "wished": len(wished), "end": end, "at": span[0][0]}


def wishes(all_steps):
    """What it wished to say again and again, and where it had it from each time."""
    things = []
    for at, step in enumerate(all_steps):
        its = words(step[2])
        if not its:
            continue
        for thing in reversed(things):
            last = thing[-1]
            both = its & words(all_steps[last][2])
            if step[0] - all_steps[last][0] < 1800 and len(both) * 2 >= min(len(its), len(words(all_steps[last][2]))):
                thing.append(at)
                break
        else:
            things.append([at])
    print(f"\n## Wishes\n\n{sum(map(len, things))} wishes to say something, of {len(things)} things\n")
    print("| wished | in min | in the note it was given | told from outside | its own doing in the time so far | from the note alone | none of the three, with a picture | none, without |\n|---:|---:|---:|---:|---:|---:|---:|---:|")
    total = collections.Counter()
    for thing in sorted(things, key=len, reverse=True):
        if len(thing) < 5:
            break
        row = collections.Counter()
        for at in thing:
            its, step = words(all_steps[at][2]), all_steps[at]
            # The most telling half of it: one word alone is there by chance.
            has = [len(its & where) * 2 >= len(its) for where in (step[7], step[3], step[6])]
            row.update({"note": has[0], "outside": has[1], "own": has[2], "note alone": has == [True, False, False], "picture": not any(has) and step[5], "none": not any(has) and not step[5]})
        total.update(row)
        total["all"] += len(thing)
        print(f"| {len(thing)} | {(all_steps[thing[-1]][0] - all_steps[thing[0]][0]) / 60:.0f} | {row['note']} | {row['outside']} | {row['own']} | {row['note alone']} | {row['picture']} | {row['none']} |")
    print(f"\nOf the {total['all']} wishes that came five times or more: in its note {total['note']}, from outside {total['outside']}, its own doing {total['own']}, from the note alone {total['note alone']}")
    return total


def report(all_steps):
    if len(all_steps) < 2:
        print("no steps in it")
        return []
    noted = [step for step in all_steps if step[1] and step[1].lower().strip(" .") not in ("nothing", "none")]
    same = sum(a[1] == b[1] != "" for a, b in zip(all_steps, all_steps[1:]))
    found = [told_of(run, all_steps) for run in runs(all_steps)]
    print(f"{len(all_steps)} steps, {len(noted)} with a note; word for word the one before: {same}")
    print(f"{len(found)} things carried on for {LEAST} steps or more, in {sum(one['steps'] for one in found)} steps\n")
    print("| it lasts | things | not told of from outside in most steps | of those, with a picture | wished to say it 3 times or more | ended: said | news | by itself |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for name, low, high in (("under 1 min", 0, 60), ("1 to 10 min", 60, LONG_S), ("10 to 60 min", LONG_S, 3600), ("an hour or more", 3600, 1e12)):
        some = [one for one in found if low <= one["seconds"] < high]
        alone = [one for one in some if one["elsewhere"] * 2 < one["steps"]]
        ends = collections.Counter(one["end"] for one in some)
        print(f"| {name} | {len(some)} | {len(alone)} | {sum(one['picture'] * 2 > one['steps'] - one['elsewhere'] for one in alone)} | {sum(one['wished'] >= 3 for one in some)} "
              f"| {ends['said']} | {ends['news']} | {ends['by itself']} |")
    print("\nThe fifteen longest:\n\n| from | min | steps | told of from outside | with a picture alone | wished to say it | ended |\n|---|---:|---:|---:|---:|---:|---|")
    for one in sorted(found, key=lambda one: -one["seconds"])[:15]:
        print(f"| {datetime.datetime.fromtimestamp(one['at']):%H:%M} | {one['seconds'] / 60:.0f} | {one['steps']} | {one['elsewhere']} | {one['picture']} | {one['wished']} | {one['end']} |")
    long = [one for one in found if one["seconds"] >= LONG_S]
    alone = sum(one["elsewhere"] * 2 < one["steps"] for one in long)
    print(f"\nBar 1: of {len(long)} of ten minutes or more, {alone} are not told of from outside in most of their steps (half or more: a fault of its own)")
    print(f"Bar 2: in {sum(one['wished'] >= 3 for one in long)} of {len(long)} it wished to say it three times or more (one in three)")
    return found


def test():
    made = []
    # A knee it was never told of again, said three times; a cup that stands in the moment; then something new.
    for n in range(400):
        say = "ask about the knee" if n in (100, 200, 300, 310, 320) else ""
        made.append((n * 2.0, "still curious about their knee" if n < 398 else "nothing", say, words("It is quiet."), False, False, words("ask knee") if n > 100 else set(), words("still curious about their knee")))
    for n in range(400, 460):
        made.append((n * 2.0, f"the red cup, {n}", "", words("They said: \"my cup\""), False, True, set(), set()))
    made += [(920.0, "nothing", "", set(), True, False, set(), set()), (922.0, "nothing", "", set(), False, False, set(), set())]
    found = sorted(report(made), key=lambda one: one["at"])
    assert [(one["steps"], one["elsewhere"], one["wished"], one["end"]) for one in found] == [(398, 0, 5, "by itself"), (60, 60, 0, "news")], found
    assert found[0]["seconds"] == 794
    assert OWN.sub("", 'a\nYour notes from your last step: "the knee"\nb') == "a\nb"
    total = wishes(made)
    assert (total["all"], total["note"], total["outside"], total["own"], total["note alone"]) == (5, 5, 0, 4, 1), total
    split = told_words([{"content": "- they said: \"the cup\"\n  - your act: talk ask the knee (not said: they are talking)\n  - 3 s ago, you said: \"hum\"\nYour notes from your last step: \"the dog\""}], {})
    assert [sorted(one) for one in split] == [["cup"], ["act", "ago", "hum", "knee"], ["dog"]], split
    print("\nthe test: as it should be")


def main(argv):
    if argv == ["--test"]:
        return test()
    bounds = {"--since": "00:00", "--until": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    if not argv:
        sys.exit(__doc__)
    # A folder stands for the days in it.
    some = steps([str(day) for one in argv for day in (sorted(pathlib.Path(one).glob("day.*.jsonl")) if pathlib.Path(one).is_dir() else [one])])
    some = [step for step in some if bounds["--since"] <= f"{datetime.datetime.fromtimestamp(step[0]):%H:%M}" < bounds["--until"]]
    report(some)
    wishes(some)


if __name__ == "__main__":
    main(sys.argv[1:])
