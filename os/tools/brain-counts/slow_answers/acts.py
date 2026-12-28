#!/usr/bin/env python3
"""Where the lamp acted before it said a word: which acts were it, what did that cost, and would the word have had to wait?
And what is read before the model is asked: which read is the slow one?

    python3 -B -I acts.py --journal FILE... [--from HH:MM] [--to HH:MM] RUN...        beside slow.py; RUN and FILE as there

It prints counts, times, line ids and the lamp's own names of its acts (`light glow`, `tasks run`): no word anybody said, no name of a person.

An answer whose model wrote words with its first calls says them while they are done. One that wrote calls alone is asked again once they are done,
told what came of them, and only then has words. That costs three things: `writes` the calls to their end, `does` them, `thinks again`.
`thinks again` is three things in one, and they are told apart too: whole rounds more, the wait for the last one's first piece, and the time from that piece to
words that can be said (its first pieces are marks: how it feels, a nod)."""
import argparse, collections, gzip, importlib.util, os, re

spec = importlib.util.spec_from_file_location("slow", os.path.join(os.path.dirname(os.path.abspath(__file__)), "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
LINE = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (?:(\d+) ms|none), the end (\d+) ms after it came; (\d+) acts(.*)")
ROUND = re.compile(r"; model \d+: asked at (\d+) ms, (?:begun at (\d+) ms|not begun), (?:done at (\d+) ms|not done)")
READS = re.compile(r"pai-mind: reads for (\S+): (.*)")
WAITS = re.compile(r"pai-mind: waits for (\S+): (.*)")
READ = re.compile(r"([a-z ]+) (\d+) ms")


def told(names):
    """Of each line the mind answered: ms to its first words, its rounds with the model (asked, begun, done), and what it read before."""
    lines, reads = {}, {}
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                found = LINE.search(text)
                if found:
                    rounds = [tuple(int(one) if one else None for one in each) for each in ROUND.findall(found[5])]
                    lines.setdefault(found[1], (int(found[2]) if found[2] else None, rounds))
                found = READS.search(text)
                if found:
                    reads.setdefault(found[1], {name.strip(" ,"): int(ms) for name, ms in READ.findall(found[2])})
    return lines, reads


def waited(names):
    """By line, how long each wait for an answer took before the first question (since the build of 29 Dec; none in an older journal)."""
    found = {}
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if one := WAITS.search(text):
                    found.setdefault(one[1], {name.strip(" ,"): int(ms) for name, ms in READ.findall(one[2])})
    return found


SAYS = (("begun beside the question", re.compile(r"its talk was begun beside the question, (\d+) ms ago")), ("thrown away", re.compile(r"(?:thrown away|let go)\b\W*(\w+)")),
        ("of the rests kept from before", re.compile(r"of (\d+) rests kept from before they want: (\w+)")), ("whether they want the rest isn't known", re.compile(r"whether they want the rest isn't known")),
        ("not to be heard", re.compile(r"not to be heard, known before")), ("its yes waits", re.compile(r"its yes waits")), ("the model isn't there", re.compile(r"the model's|didn't answer|no answer")))


def meanwhile(names, late):
    """For each late answer, told by its line's end in the journal: what kinds of line `pai-mind` wrote between its beginning and its first question. Kinds and times, never a text."""
    out = []
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            told_ = [(float(one[1]) * 1000, one[2]) for one in (re.match(r"(\d+\.\d+) .*?pai-mind\[\d+\]: (.*)", text) for text in file) if one]
        for at, text in told_:
            one = LINE.search(text)
            if not one or one[1] not in late:
                continue
            began, asked = at - int(one[3]), int(ROUND.findall(one[5])[0][0])
            kinds = [(when - began, kind, "".join(part[:12] + " " for part in got.groups() if part)) for when, said in told_ if began - 50 <= when <= began + asked + 80 for kind, how in SAYS if (got := how.search(said))]
            out.append((asked, one[1], kinds))
    return out


def acted(rows):
    """The acts of each line's answer, by its last decision, without those a look back asked for later."""
    acts = {}
    for _, topic, body in sorted(rows, key=lambda one: one[0]):
        if topic == "mind/decision" and body.get("cause") == "line":
            acts[body["cause_id"]] = [f"{act['actor']} {act['verb']}" for act in body.get("acts", []) if not act.get("looked_back")]
    return acts


def parts(first, rounds):
    """What acting before the first word cost: (the calls written to their end, done, thought again), or none if words came with them."""
    if first is None or len(rounds) < 2 or None in rounds[0] or rounds[0][2] > first:
        return None
    if rounds[1][0] is None or rounds[1][0] > first:
        return None  # Its words were those of the first round, only said after its calls: nothing was thought again for them.
    _, begun, done = rounds[0]
    again = rounds[1][0]
    return done - begun, max(again - done, 0), max(first - again, 0)


def again(first, rounds):
    """What thinking again is made of: (whole rounds between, the last question to its first piece, from there to words that can be said)."""
    had = [one for one in rounds[1:] if one[0] <= first]
    asked, begun, _ = had[-1]
    if begun is None or begun > first:
        return None
    return asked - had[0][0], begun - asked, first - begun


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    rows = [row for run in args.runs for row in S.rows(run) if (args.begins or "00:00") <= S.clock(row[0])[:5] < (args.ends or "24:00")]
    lines, reads = told(args.journal)
    acts = acted(rows)
    every = [one for one in S.answers(rows, *S.journal(args.journal)) if one["line"] in lines]
    print(f"{len(every)} answers said aloud with their journal")
    if not every:
        return
    middle = lambda values, of=0.5: f"{S.middle(values, of):.0f}"
    first = {one["line"]: parts(*lines[one["line"]]) for one in every}
    did = [one for one in every if first[one["line"]]]
    slow = [one for one in every if one["all"] > S.SLOW_MS]
    print(f"acted before its first word: {len(did)}, of them over 4 s {sum(one in slow for one in did)}; words with its first calls, or no call: {len(every) - len(did)}, over 4 s {sum(one in slow for one in every) - sum(one in slow for one in did)}\n")
    if did:
        print("| acted first, ms | writes the calls | does them | thinks again |\n|---|---:|---:|---:|")
        for name, of in (("the middle", 0.5), ("nine in ten", 0.9)):
            print(f"| {name} | " + " | ".join(middle([first[one["line"]][n] for one in did], of) for n in range(3)) + " |")
        parted = [part for one in did if (part := again(*lines[one["line"]]))]
        if parted:
            print(f"\n| thinks again, ms ({len(parted)}) | rounds between | to its first piece | from there to words |\n|---|---:|---:|---:|")
            for name, of in (("the middle", 0.5), ("nine in ten", 0.9)):
                print(f"| {name} | " + " | ".join(middle([part[n] for part in parted], of) for n in range(3)) + " |")
        without = [one["all"] - sum(first[one["line"]]) for one in did]
        print(f"\nhad the words come with the first calls: the middle {S.middle([one['all'] for one in did]) / 1000:.1f} -> {S.middle(without) / 1000:.1f} s, over 4 s {sum(one in slow for one in did)} -> {sum(ms > S.SLOW_MS for ms in without)}\n")
        print("| the acts of such an answer | before the first word | over 4 s | does them, middle | nine in ten | the same acts, with words first |\n|---|---:|---:|---:|---:|---:|")
        kinds = collections.defaultdict(list)
        for one in did:
            kinds[" + ".join(sorted(set(acts.get(one["line"], [])))) or "none told"].append(one)
        beside = collections.Counter(" + ".join(sorted(set(acts.get(one["line"], [])))) or "none told" for one in every if not first[one["line"]])
        for kind, some in sorted(kinds.items(), key=lambda one: -len(one[1])):
            takes = [first[one["line"]][1] for one in some]
            print(f"| {kind} | {len(some)} | {sum(one in slow for one in some)} | {middle(takes)} | {middle(takes, 0.9)} | {beside[kind]} |")
        print("\nrounds with the model before the first word: " + ", ".join(f"{n}: {count}" for n, count in sorted(collections.Counter(sum(at <= lines[one["line"]][0] for at, _, _ in lines[one["line"]][1]) for one in did).items())))
    have = [one for one in every if one["line"] in reads and lines[one["line"]][1]]
    if have:
        names = list(dict.fromkeys(name for one in have for name in reads[one["line"]]))
        asked = lambda one: lines[one["line"]][1][0][0]
        late = [one for one in have if asked(one) >= 500]
        print(f"\n## before the model is asked: {len(have)} answers, the middle {middle([asked(one) for one in have])} ms, nine in ten {middle([asked(one) for one in have], 0.9)} ms; half a second and more: {len(late)}\n")
        print("| read | middle, ms | nine in ten | the slowest one, of the late |\n|---|---:|---:|---:|")
        worst = collections.Counter()
        for one in late:
            name = max(reads[one["line"]], key=reads[one["line"]].get)
            worst[name if reads[one["line"]][name] >= asked(one) / 2 else "something else"] += 1
        waits = waited(args.journal)
        for name in names:
            took = [reads[one["line"]].get(name, 0) for one in have]
            print(f"| {name} | {middle(took)} | {middle(took, 0.9)} | {worst[name]} |")
        print(f"| *none of them: less than half of the wait* | | | {worst['something else']} |")
        for one in sorted(late, key=asked)[-12:]:
            print(f"  {S.clock(one['at'])}  asked at {asked(one)} ms: " + (", ".join(f"{name} {ms}" for name, ms in waits.get(one["line"], {}).items() if ms >= 20) + " | " if waits else "") + ", ".join(f"{name} {ms}" for name, ms in reads[one["line"]].items() if ms >= 20) + f"   {one['line'][-22:]}")
        if waits:
            some = [waits[one["line"]] for one in have if one["line"] in waits]
            print("\n| waits for an answer | in how many over 0.2 s | mean of those, ms | the longest |\n|---|---:|---:|---:|")
            for name in some[0]:
                took = [one[name] for one in some if one.get(name, 0) > 200]
                print(f"| {name} | {len(took)} of {len(some)} | {sum(took) / max(len(took), 1):.0f} | {max(took, default=0)} |")
        elif late:
            print("\nwhat `pai-mind` wrote while it waited, by kind, ms after it began:")
            for ms, line, kinds in sorted(meanwhile(args.journal, {one["line"] for one in late})):
                print(f"  {ms} ms  {line[-22:]}: " + ("; ".join(f"+{when:.0f} {kind} {what}".rstrip() for when, kind, what in kinds) or "nothing of these kinds"))


if __name__ == "__main__":
    main()
