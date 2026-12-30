#!/usr/bin/env python3
"""Where the two readings of a line differ, which was right? Does the better reader spoil a line more often than it helps (PM, #13270, 8227059480, 3)?

    python3 -B -I which_was_right.py RUN ...      played lists, each a folder with cases.jsonl and the bus; no model
    python3 -B -I which_was_right.py --test

Topic: hearing/line. It prints ids, words that *we played*, and numbers; nothing of what was heard.
A pair is what stood in the line and the `again: better` that took its place, of the same stretch of sound:
  out of the room   the final line of the quick reader (`again: coming`), and the better reader's of the whole line
  within a talk     the better reader's own pieces up to a pause, and its one piece up to the same pause (the same `until_us`)
Only pairs that differ, by words_of of what_mattered.py: "27" and "twenty-seven" don't. Of each, against what we played while the line sounded:
  nearer, further off   how many words are wrong, put in, left out or changed. Where others' words stand in the line too: how many of the played ones are missing
  matters               words that matter gained and lost by it
  either                what whoever picked the right one each time would have: the most that a choice between the two could bring
Bars, set on 30 December before any run, for each of the two kinds by itself, with 20 pairs that aren't as near: nearer three times as often as further off, it stays as it is. Further off as often as nearer, or more, it does harm, and that goes to the
laptop team. Between them: whoever answers should have both readings, and that's a count of its own. Fewer than 20: no verdict."""
import argparse, collections, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "told_as_finished")]
import changed, read_twice, second_lines, what_mattered, why_it_took_them

TOPICS = ("hearing/line",)
ROOM, TALK = "out of the room", "within a talk"
FEW = 20


def pairs_of(bus):
    """(line, kind, first, second, from, to), each pair once; the times are the record's."""
    lines = {}
    for at, topic, body in bus:
        if topic != "hearing/line" or not body.get("line"):
            continue
        line = lines.setdefault(body["line"], {"start": (body.get("start_us") or 0) / 1000, "opened": at, "until": at, "coming": None, "pause": {}, "pairs": {}})
        words, again, pause = what_mattered.words_of(body.get("words")), body.get("again"), body.get("until_us")
        if body.get("final"):
            if again == "coming" and line["coming"] is None:
                line["coming"] = words
            elif again == "better" and line["coming"] is not None:
                line["pairs"].setdefault(ROOM, (line["coming"], words, line["until"]))
            line["until"] = at if line["coming"] is None else line["until"]
            continue
        line["until"] = at
        if pause is None:
            continue
        if again == "better":
            if pause in line["pause"]:
                line["pairs"].setdefault((TALK, pause), (line["pause"][pause], words, at))
        else:
            line["pause"].setdefault(pause, words)
    lag = min((line["opened"] - line["start"] for line in lines.values() if line["start"]), default=0)
    return [(name, key if key == ROOM else TALK, first, second, line["start"] + lag, until) for name, line in lines.items() for key, (first, second, until) in line["pairs"].items()]


def judge(cases, bus):
    parts = sorted((dict(part, id=number) for number, case in cases for part in case if part.get("words")), key=lambda part: part["from"])
    out = []
    for _, kind, first, second, since, until in pairs_of(bus):
        its = [part for part in parts if since < part["to"] - 200 and until > part["from"] + 200]
        if not its or not first or first == second:
            continue
        said = [word for part in its for word in what_mattered.words_of(part["words"])]
        stands = lambda read: second_lines.stands_in(read, said)
        alone = max(len(first), len(second)) - max(stands(first), stands(second)) <= max(2, len(said) // 4)
        wrong = (lambda read: read_twice.wrong(read, said)) if alone else (lambda read: len(said) - stands(read))
        matter = [word for word in dict.fromkeys(said) if word not in what_mattered.SMALL]
        out.append({"id": its[0]["id"], "kind": kind, "alone": alone, "of": len(said), "first": wrong(first), "second": wrong(second), "gained": [word for word in matter if word in second and word not in first], "lost": [word for word in matter if word in first and word not in second]})
    return out


def report(found, out=print):
    verdicts = {}
    out("| | pairs that differ | nearer | as near | **further off** | words wrong, first · second · either, of | words that matter: gained · lost |\n|---|---:|---:|---:|---:|---|---:|")
    for kind in (ROOM, TALK):
        for alone in (True, False):
            its = [one for one in found if one["kind"] == kind and one["alone"] == alone]
            if its:
                total = lambda key: sum(one[key] for one in its)
                out(f"| {kind}, {'nothing but our words' if alone else 'others in it too'} | {len(its)} | {sum(one['second'] < one['first'] for one in its)} | {sum(one['second'] == one['first'] for one in its)} | {sum(one['second'] > one['first'] for one in its)} | "
                    f"{total('first')} · {total('second')} · {sum(min(one['first'], one['second']) for one in its)}, of {total('of')} | {sum(len(one['gained']) for one in its)} · {sum(len(one['lost']) for one in its)} |")
        nearer, further = (sum(one["second"] < one["first"] for one in found if one["kind"] == kind), sum(one["second"] > one["first"] for one in found if one["kind"] == kind))
        verdicts[kind] = "no verdict, fewer than 20" if nearer + further < FEW else "it stays as it is" if nearer >= 3 * further else "it does harm" if further >= nearer else "whoever answers should have both"
        verdicts[kind] += f" ({nearer} nearer, {further} further off)"
    spoilt = [one for one in found if one["lost"]]
    if spoilt:
        out("\nwords that matter, had in the first reading and gone in the second\n| request | | words we played |\n|---|---|---|")
        for one in spoilt:
            out(f"| {one['id']} | {one['kind']} | {', '.join(one['lost'])} |")
    for kind, word in verdicts.items():
        out(f"\n**{kind}: {word}**")


def test():
    say = lambda at, line, start, words, final=False, again=None, until=None: (at, "hearing/line", {"line": line, "start_us": start * 1000, "words": words, "final": final, "again": again, "until_us": until})
    case = lambda number, at, words: (number, [{"from": at, "to": at + 2_000, "words": words}])
    cases = [case("room", 1_000, "Hey Lamp, a bit dimmer, please."), case("talk", 21_000, "And who is leading the Bundesliga?"), case("same", 41_000, "What is half of ninety?"), case("last", 61_000, "Tell me a joke.")]
    bus = [say(1_300, "a", 1_000, None), say(3_200, "a", 1_000, "Hey Lamp, a bit deliver", True, "coming"), say(3_900, "a", 1_000, "Hey Lamp, a bit dimmer, please.", True, "better"), say(4_000, "a", 1_000, "Hey Lamp, a bit dimmer, please.", True, "better"),
           say(21_300, "b", 21_000, None), say(23_100, "b", 21_000, "And who is leading the Bundesliga?", until=9), say(23_300, "b", 21_000, "And the fundus lead secret?", again="better", until=9), say(24_000, "b", 21_000, "And the fundus lead secret?", True),
           say(41_300, "c", 41_000, None), say(43_200, "c", 41_000, "What is half of ninety?", True, "coming"), say(43_900, "c", 41_000, "What is half of 90?", True, "better"),
           say(61_300, "d", 61_000, None), say(63_100, "d", 61_000, "Tell me a joke", until=11), say(63_200, "d", 61_000, "Tell me a choke", again="better", until=12)]
    found = judge(cases, bus)
    assert [(one["id"], one["kind"]) for one in found] == [("room", ROOM), ("talk", TALK)], found
    assert found[0]["second"] == 0 < found[0]["first"] and found[0]["gained"] == ["dimmer"] and not found[0]["lost"]
    assert found[1]["second"] > found[1]["first"] == 0 and found[1]["lost"] == ["leading", "bundesliga"], found[1]
    said = []
    report(found, said.append)
    text = "\n".join(said)
    assert not any(word in text for word in ("secret", "deliver", "fundus")) and "| talk | within a talk | leading, bundesliga |" in text and text.count("no verdict") == 2, text
    end = lambda nearer, further: (lambda lines: (report([{**found[0]}] * nearer + [{**found[1], "kind": ROOM}] * further, lines.append), lines)[1])([])
    assert "stays as it is" in end(30, 10)[-2] and "does harm" in end(12, 12)[-2] and "should have both" in end(20, 10)[-2] and "no verdict" in end(15, 4)[-2]
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", nargs="*"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.run:
        asks.error("which plays?")
    changed.WANTED, every = TOPICS, []
    for run in given.run:
        found = judge(what_mattered.numbered(run), sorted(why_it_took_them.rows([run]), key=lambda row: row[0]))
        name = os.path.basename(run.rstrip("/"))
        print(f"{name}: {len(found)} pairs that differ, {sum(one['second'] < one['first'] for one in found)} nearer, {sum(one['second'] > one['first'] for one in found)} further off")
        every += [dict(one, id=f"{name} {one['id']}") for one in found]
    print("\n## all together")
    report(every)


if __name__ == "__main__":
    main()
