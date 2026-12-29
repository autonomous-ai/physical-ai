#!/usr/bin/env python3
"""Somebody asks a second thing while the lamp is still answering, without its name. Line by line: what was read, what was asked of it, and which answer let it go?

    python3 -B -I second_lines.py --cases CASES --bus BUS --journal FILE... [--words]
    python3 -B -I second_lines.py --test

CASES: the played list's cases.json(l), each with `said`, a list of {"from", "to", "words"} in unix ms (`text`, `say` or `what` for `words` will do); BUS as changed.py, its folder;
FILE as finished.py, pai-mind's journal of it. The first of a case's parts calls the lamp and is left out; all behind it are the second thing, in one or more pieces.
Of each line that was heard while one of those was played it tells, in the order they came:
  the words at each pause and at the end, by which reader, and how many of the played words stand in them;
  whom it was said to, each time that was asked, and whether they had finished;
  whether the lamp's own voice sounded as the line began, and whether a talk was told as open;
  how often "whether it was answered" was asked meanwhile, the one question that takes such a line back from "a person" (`answers_it` in `for_me.rs`). The journal names no line there, so
  one of another line's at the same time counts as well.
Then a table: cut in two or not, read right or not, that question asked or not, and how many of each were taken. It decides no cause where two are there at once.
`--words` prints the words: for lists we played ourselves and nothing else. Without it, counts and moments alone."""
import argparse, collections, datetime, gzip, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/pause", "call/verdict", "world/state", "speaker/played", "voice/saying")
TO = re.compile(r"pai-call: line (\S+?):? (?:was said to: (\w+)|no answer \((.*?)\))")
ASKED = re.compile(r"pai-mind: an ask: ([^,;]+)[,;]")
BACK = "whether it was answered"
SOUNDS = 0.02       # of speaker/played's level: its own pauses are none of its voice (as own_words.py)
PAGE_MS = 3_000     # what the room's page says holds for so long


def cases_of(name):
    with (gzip.open(name, "rt") if name.endswith(".gz") else open(name)) as file:
        text = file.read()
    try:
        whole = json.loads(text)
        some = whole if isinstance(whole, list) else whole.get("cases", [whole])
    except ValueError:
        some = [json.loads(line) for line in text.splitlines() if line.strip()]
    return [parts_of(one) for one in some if one.get("said")]


def parts_of(case):
    """When each part was played, and its words: beside the times, or in the case's own `say`, one for each part, the words last."""
    say = case.get("say") if isinstance(case.get("say"), list) and len(case["say"]) == len(case["said"]) else [None] * len(case["said"])
    of = lambda part, own: next((part[key] for key in ("words", "text", "say", "what") if isinstance(part.get(key), str)), own[-1] if isinstance(own, list) and own else own)
    return [{"from": part["from"], "to": part["to"], "words": of(part, own)} for part, own in zip(case["said"], say)]


def plain(text):
    return re.findall(r"[^\W_]+", (text or "").lower().replace("'", "").replace("’", ""))


def stands_in(line, said):
    """How many words of `line` stand in `said`, in their order."""
    best = [0] * (len(said) + 1)
    for word in line:
        before = best[:]
        for n, other in enumerate(said):
            best[n + 1] = before[n] + 1 if word == other else max(before[n + 1], best[n])
    return best[-1]


def lay_out(cases, bus, journal):
    heard, played, saying, pages, asks = {}, [], [], [], []
    told, whom, done, verdict = (collections.defaultdict(list) for _ in range(4))
    lag = None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name:
            start = body.get("start_us", 0) / 1000
            lag = at - start if lag is None else min(lag, at - start)
            one = heard.setdefault(name, {"line": name, "start": start, "end": at, "pauses": [], "ends": []})
            one["end"] = max(one["end"], at) if not one["ends"] else one["end"]
            if body.get("final"):
                read = (body.get("words"), body.get("again"))
                if read not in one["ends"]:
                    one["ends"].append(read)
            elif body.get("until_us") and body.get("words") and (not one["pauses"] or one["pauses"][-1][1] != body["words"]):
                one["pauses"].append((at, body["words"]))
        elif topic == "call/pause" and name:
            said = body.get("finished"), body.get("to_others")
            if said[0] != "asked" and (not told[name] or told[name][-1] != said):
                told[name].append(said)
        elif topic == "call/verdict" and name and body.get("settled"):
            verdict[name].append((at, bool((body.get("called") or {}).get("open")), body.get("said_to"), (body.get("called") or {}).get("why")))
        elif topic == "world/state":
            pages.append((at, body.get("conversation_open")))
        elif topic == "speaker/played" and (body.get("level") or 0) > SOUNDS:
            played.append((body.get("start_us", 0) / 1000, body.get("end_us", 0) / 1000))
        elif topic == "voice/saying":
            saying.append((at, body.get("words") or ""))
    for at, text in journal:
        if found := TO.search(text):
            whom[found[1]].append(found[2] or f"no answer ({found[3]})")
        elif found := finished.SAID.search(text):
            done[found[1]].append(found[3])
        elif found := ASKED.search(text):
            asks.append((at, found[1]))
    out = []
    for parts in cases:
        rest = parts[1:]
        if not rest or lag is None:
            continue
        lines = []
        for name, one in sorted(heard.items(), key=lambda row: row[1]["start"]):
            start = one["start"] + lag
            its = [n for n, part in enumerate(rest) if start < part["to"] - 200 and one["end"] > part["from"] + 200]
            # The line that called it may run on into these: it's the first thing's, and is told as such.
            if not its:
                continue
            open_now = next((is_open for at, is_open in reversed(pages) if at <= one["end"] and one["end"] - at <= PAGE_MS), None)
            until = verdict[name][0][0] if verdict[name] else one["end"]
            words = [word for n in its for word in plain(rest[n]["words"])]
            read = next((said for said, _ in reversed(one["ends"]) if said), one["pauses"][-1][1] if one["pauses"] else None)
            lines.append({
                "at": start, "parts": its, "first_too": start < parts[0]["to"] - 200, "pauses": [said for _, said in one["pauses"]], "ends": one["ends"], "read": read,
                "right": stands_in(plain(read), words), "of": len(words), "more": len(plain(read)) - stands_in(plain(read), words),
                "over": any(begins <= one["start"] <= ends for begins, ends in played), "saying": next((said for at, said in reversed(saying) if at <= start), None),
                "open": open_now, "told": told[name], "whom": whom[name], "done": done[name], "back": sum(what == BACK and start <= at <= until + 100 for at, what in asks),
                "taken": any(is_open for _, is_open, _, _ in verdict[name]), "to": next((to for _, _, to, _ in reversed(verdict[name]) if to), None), "judged": bool(verdict[name]),
            })
        covers = [line for line in lines if len(line["parts"]) == len(rest)]
        out.append({"rest": rest, "lines": lines, "taken": any(line["taken"] and not line["first_too"] for line in lines), "one": bool(covers),
                    "right": bool(lines) and all(line["right"] == line["of"] and not line["more"] for line in lines), "back": sum(line["back"] for line in lines), "over": any(line["over"] for line in lines)})
    return out


def tell(some, words=False):
    yes = lambda one: {True: "yes", False: "no", None: "not told"}[one]
    out = [f"{len(some)} second sentences, {sum(one['taken'] for one in some)} of them taken in some part", "",
           "| heard as | read right | its own voice sounded as it began | asked \"does it go on with your talk\" | cases | taken |", "|---|---|---|---|---:|---:|"]
    rows = collections.Counter()
    taken = collections.Counter()
    for one in some:
        kind = ("nothing" if not one["lines"] else "one line" if one["one"] else "in pieces", yes(one["right"]), yes(one["over"]), yes(one["back"] > 0))
        rows[kind] += 1
        taken[kind] += one["taken"]
    out += [f"| {' | '.join(kind)} | {n} | {taken[kind]} |" for kind, n in sorted(rows.items(), key=lambda row: -row[1])]
    quote = lambda text: f'"{text}"' if text else "no word"
    for n, one in enumerate(some, 1):
        clock = datetime.datetime.fromtimestamp(one["rest"][0]["from"] / 1000, ZONE).strftime("%H:%M:%S")
        out += ["", f"{n:02}, {clock}, {'TAKEN' if one['taken'] else 'let go'}" + (": " + " … ".join(quote(part["words"]) for part in one["rest"]) if words else "")]
        for line in one["lines"]:
            clock = datetime.datetime.fromtimestamp(line["at"] / 1000, ZONE).strftime("%H:%M:%S")
            out.append(f"  {clock}, piece {'+'.join(str(part + 1) for part in line['parts'])}{', and what called it' if line['first_too'] else ''}: {line['right']} of {line['of']} words, {line['more']} others; a talk open: {yes(line['open'])}; "
                       f"over its voice: {yes(line['over'])}")
            if words:
                out += [f"    it was saying: {quote(line['saying'])}"] * bool(line["over"]) + [f"    at a pause: {quote(said)}" for said in line["pauses"]] + [f"    in the end{f', {again}' if again else ''}: {quote(said)}" for said, again in line["ends"]]
            told = ", ".join(f"{said}{'' if others is None else ' for others' if others else ' for the lamp'}" for said, others in line["told"])
            out.append(f"    said to: {', '.join(line['whom']) or 'never asked'}; finished: {', '.join(line['done']) or 'never asked'}; the ear was told: {told or 'nothing'}; goes on with its talk: asked {line['back']} times; "
                       + ("TAKEN" if line["taken"] else f"let go, {line['to'] or 'to whom not said'}" if line["judged"] else "never settled"))
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    part = lambda begins, ends, said: {"from": base + begins, "to": base + ends, "words": said}
    cases = [[part(0, 1000, "Hey Lamp, a story"), part(5000, 6000, "Then he"), part(8000, 9500, "asked me why")], [part(20_000, 21_000, "Hey Lamp"), part(25_000, 27_000, "What happens then?")]]
    on = lambda ms, topic, **body: (base + ms, topic, body)
    line = lambda ms, name, start, said, **more: on(ms, "hearing/line", line=name, start_us=start * 1000, words=said, **more)
    bus = [line(100, "z", 0, "Hey Lamp, a story"), line(1000, "z", 0, "Hey Lamp, a story", final=True)]
    bus += [on(ms, "world/state", conversation_open=True) for ms in range(4000, 30_000, 1000)] + [on(4500, "voice/saying", of="s", words="once a fox")]
    bus += [on(5000, "speaker/played", start_us=4_900_000, end_us=5_200_000, level=0.4), on(25_000, "speaker/played", start_us=24_000_000, end_us=25_200_000, level=0.001)]
    bus += [line(6300, "a", 5000, "Then he", until_us=6_000_000), on(6800, "call/pause", line="a", finished="not_known", to_others=True), line(7000, "a", 5000, "Then he", final=True),
            on(7100, "call/verdict", line="a", settled=True, called={"open": False}, said_to="person"), line(9900, "b", 8000, "asked May why", final=True), on(10_400, "call/verdict", line="b", settled=True, called={"open": False}, said_to="person")]
    bus += [line(27_200, "c", 25_000, "What happens then?", final=True, again="coming"), line(27_900, "c", 25_000, "What happens then?", final=True, again="better"), on(28_000, "call/verdict", line="c", settled=True, called={"open": True, "why": "for_me"})]
    bare = {"said": [{"from": 1, "to": 2}, {"from": 3, "to": 4}], "say": [["Karen", "Hey Lamp"], ["Karen", "Then he"]]}
    assert [part["words"] for part in parts_of(bare)] == ["Hey Lamp", "Then he"]
    says = lambda ms, text: (base + ms, "x " + text)
    journal = [says(6790, "pai-call: line a was said to: Person (asked, 300 ms)"), says(6795, "pai-call: line a, quiet for 300 ms, finished: No (asked, 300 ms)"), says(10_300, "pai-call: line b: no answer (deadline) after 780 ms"),
               says(27_700, "pai-mind: an ask: whether it was answered, told 9 bytes, functions 0, lines 3; 4 tokens; headers at 100 ms, begun at 90 ms"), says(27_800, "pai-call: line c was said to: Lamp (asked, 400 ms)")]
    some = lay_out(cases, bus, journal)
    assert [(one["taken"], one["one"], one["right"], one["back"], one["over"], len(one["lines"])) for one in some] == [(False, False, False, 0, True, 2), (True, True, True, 1, False, 1)], some
    a, b = some[0]["lines"]
    assert (a["whom"], a["done"], a["told"], a["right"], a["of"], a["to"], a["saying"]) == (["Person"], ["No"], [("not_known", True)], 2, 2, "person", "once a fox"), a
    assert (b["whom"], b["right"], b["of"], b["more"], b["over"]) == (["no answer (deadline)"], 2, 3, 1, False), b
    text = tell(some)
    assert "| in pieces | no | yes | no | 1 | 0 |" in text and "| one line | yes | no | yes | 1 | 1 |" in text and not any(word in text for word in ("Then he", "why", "fox", "happens")), text
    assert 'in the end: "asked May why"' in tell(some, True) and 'it was saying: "once a fox"' in tell(some, True), tell(some, True)
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--cases")
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--journal", nargs="+", default=[])
    asks.add_argument("--words", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    if not (args.cases and args.bus and args.journal):
        asks.error("the cases, the bus and the journal of the same list")
    changed.WANTED = TOPICS
    bus = [row for run in args.bus for row in changed.rows(run)]
    seen = collections.Counter(topic for _, topic, _ in bus)
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in TOPICS))
    some = lay_out(cases_of(args.cases), bus, sorted(finished.rows(args.journal), key=lambda row: row[0]))
    lines = [line for one in some for line in one["lines"]]
    if any(part["words"] is None for one in some for part in one["rest"]):
        sys.exit("**NO RESULT:** the cases don't say what was played")
    if not some or not lines or not any(line["whom"] for line in lines) or not seen["speaker/played"]:
        sys.exit("**NO RESULT:** the cases, the bus and the journal don't fit each other, or its own voice isn't in the record")
    print(tell(some, args.words))


if __name__ == "__main__":
    main()
