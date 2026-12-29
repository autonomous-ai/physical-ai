#!/usr/bin/env python3
"""wrote_first.py --journal MIND.journal... BUS... : how often does the talk ask its model a second time for one line, and for what? `wrote_first.py --test`

A model that writes a function in its words, "[light to off] Okay.", has called nothing: `pai-mind` tells it so and asks it once more (`written_note`), and whoever waits, waits for that too.
On our Qwen that was half of the lines of `stop_that_and`; the talk on a lamp has another model. The journal says no word of a written function. So here is what bounds it: an answer that
asked twice or more, by what its decision says was done. **Nothing done at all, and no look and no status in the journal: a function only written, or a call that was refused.** That is
the most it can be. Beside it: which model answered, how long the second round took to its first word, and what was done only at the look back.

MIND.journal: `pai-mind`'s, as `journalctl` prints it, packed or not. BUS: a line {"t", "at", "b"} each, or a file of `pai-bus record`; it needs mind/decision. No model is asked.
Prints counts, times and the names of functions; no word, no line's id. Acts that a word's mark began, a nod with "Yeah", stand in the decision as any other act: they are in the row "with an act"."""
import argparse, base64, collections, gzip, json, re, sys, tempfile

SAID = re.compile(r"pai-mind: line (\S+): (\w+); first words (?:(\d+) ms|none), the end (\d+) ms after it came; (\d+) acts(.*)")
ROUND = re.compile(r"; model \d+: asked at (\d+) ms, (?:begun at (\d+) ms|not begun), (?:done at (\d+) ms|not done)")
READS = re.compile(r"pai-mind: line (\S+): (see|status of \w+)")
BACK = re.compile(r"pai-mind: line (\S+): the look back: (.*)")


def opened(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    return (gzip.open if packed else open)(name, "rt", errors="replace")


def read(journals, buses):
    lines, looks, back, decided = {}, set(), {}, {}
    for name in journals:
        with opened(name) as file:
            for text in file:
                if found := SAID.search(text):
                    line, ended, first, _, acts, rest = found.groups()
                    rounds = [tuple(int(one) if one else None for one in each) for each in ROUND.findall(rest)]
                    lines[line] = dict(ended=ended, first=int(first) if first else None, acts=int(acts), rounds=rounds)
                elif found := READS.search(text):
                    looks.add(found[1])
                elif found := BACK.search(text):
                    back.setdefault(found[1], found[2].strip())
    for name in buses:
        with opened(name) as file:
            for text in file:
                if "mind/decision" not in text[:600] and "mind/decision" not in text[-300:]:
                    continue
                try:
                    one = json.loads(text)
                    topic = one["header"]["topic"] if "header" in one else one["t"]
                    if topic != "mind/decision":
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if "header" in one else one["b"]
                    if body["cause"] == "line":
                        # Told again as it is over: the last has all of it.
                        decided[body["cause_id"]] = body
                except (ValueError, KeyError, TypeError):
                    continue
    return lines, looks, back, decided


def median(all_):
    return "-" if not all_ else f"{sorted(all_)[len(all_) // 2] / 1000:.1f} s"


def table(lines, looks, back, decided):
    asked = {name: line for name, line in lines.items() if line["rounds"]}
    models = collections.Counter(model for name in asked for model in (decided.get(name) or {}).get("models") or ["not told"])
    print(f"{len(lines)} answers in the journal, {len(asked)} of them asked a model, {sum(name in decided for name in asked)} with their decision on the bus; models: {', '.join(f'{name} {n}' for name, n in models.most_common()) or 'none'}")
    rows = collections.defaultdict(list)
    for name, line in asked.items():
        kind = "once" if len(line["rounds"]) == 1 else "acts" if line["acts"] else "looks" if name in looks else "nothing"
        rows[kind].append((name, line))
    wait = lambda line: line["rounds"][1][1] - line["rounds"][0][2] if len(line["rounds"]) > 1 and None not in (line["rounds"][1][1], line["rounds"][0][2]) else None
    print("\n| asked its model | answers | of 100 | first words, in the middle | from the end of the first round to the second's first word |\n|---|---:|---:|---:|---:|")
    for kind, name in (("once", "once"), ("acts", "twice or more, with an act"), ("looks", "twice or more, a look or a status and no act"), ("nothing", "**twice or more, and nothing done: a function only written, at most**")):
        of = rows[kind]
        print(f"| {name} | {len(of)} | {100 * len(of) / max(1, len(asked)):.0f} | {median([line['first'] for _, line in of if line['first'] is not None])} | {median([gap for _, line in of if (gap := wait(line)) is not None])} |")
    done = collections.Counter(f"{act['actor']}.{act['verb']}" for name, _ in rows["acts"] for act in (decided.get(name) or {}).get("acts") or [])
    late = collections.Counter(f"{act['actor']}.{act['verb']}" for name in asked for act in (decided.get(name) or {}).get("acts") or [] if act.get("looked_back"))
    print(f"\nWith an act, what: {', '.join(f'{name} {n}' for name, n in done.most_common(12)) or 'none'}")
    print(f"Done only at the look back: {', '.join(f'{name} {n}' for name, n in late.most_common(12)) or 'none'}")
    print(f"How the answers ended: {', '.join(f'{name} {n}' for name, n in collections.Counter(line['ended'] for line in asked.values()).most_common())}")
    named = re.compile(r"called [\w, ()-]+")
    print(f"The look back: {', '.join(f'{name} {n}' for name, n in collections.Counter(how if named.fullmatch(how) or how == 'nothing left to do' else 'none or no answer' for name, how in back.items() if name in asked).most_common(8)) or 'none'}")
    return {kind: len(of) for kind, of in rows.items()}


def test():
    say = lambda line, acts, *rounds: f"1798500000.1 lamp pai-mind[7]: pai-mind: line {line}: whole; first words {rounds[0][1]} ms, the end {rounds[-1][2] + 5} ms after it came; {acts} acts" + "".join(f"; model {n}: asked at {a} ms, begun at {b} ms, done at {c} ms" for n, (a, b, c) in enumerate(rounds, 1))
    journal = [say("a", 0, (5, 700, 1200)), say("b", 1, (5, 800, 1300), (1310, 2000, 2500)), say("c", 0, (5, 900, 1000), (1010, 2500, 2700)), say("d", 0, (5, 900, 1000), (1010, 2500, 2700)),
               "1798500000.2 lamp pai-mind[7]: pai-mind: line d: see: taken (5 bytes)", "1798500000.2 lamp pai-mind[7]: pai-mind: line a: the look back: called light",
               "1798500000.3 lamp pai-mind[7]: pai-mind: line e: no_words; first words none, the end 3 ms after it came; 0 acts"]
    bodies = [dict(cause="line", cause_id=line, models=["m-1"], acts=acts) for line, acts in (("a", [dict(actor="light", verb="set", looked_back=True)]), ("b", [dict(actor="light", verb="set")]), ("c", []), ("d", []))] + [dict(cause="moment", cause_id="x")]
    for headers in (False, True):
        with tempfile.TemporaryDirectory() as folder:
            with gzip.open(f"{folder}/j.gz", "wt") as file:
                file.write("\n".join(journal) + "\n")
            with open(f"{folder}/bus.jsonl", "w") as file:
                for body in bodies:
                    file.write(json.dumps(dict(header=dict(topic="mind/decision", at_unix_ms=1), payload_b64=base64.b64encode(json.dumps(body).encode()).decode()) if headers else dict(t="mind/decision", at=1, b=body)) + "\n")
            read_ = read([f"{folder}/j.gz"], [f"{folder}/bus.jsonl"])
        assert table(*read_) == dict(once=1, acts=1, looks=1, nothing=1) and len(read_[0]) == 5 and len(read_[3]) == 4
        assert read_[0]["c"]["rounds"] == [(5, 900, 1000), (1010, 2500, 2700)]
    print("OK")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
        asks.add_argument("--journal", action="append", required=True)
        asks.add_argument("bus", nargs="+")
        args = asks.parse_args()
        table(*read(args.journal, args.bus))
