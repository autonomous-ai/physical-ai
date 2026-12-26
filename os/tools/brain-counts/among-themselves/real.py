"""What did the judge know of each line of a real run that nobody called the lamp in, and what did it lack? Runs where the recording is; no word anybody said is printed.

    python3 real.py RUNDIR|FILE.jsonl … [--journal FILE]                    the facts, the lines it took beside those it left alone
    python3 real.py RUNDIR … --url … --key-file … [--meant] [--ways today] [--wording FILE]    the same lines asked again, with each missing fact beside them

A row is {"at": ms, "t": topic, "b": body}, or the recorder's {"header": {"topic", …}, "payload": …}. Needed: call/verdict, hearing/line, world/state.
In a list of people among themselves every line taken is wrong; with --meant every line was for the lamp, and one left alone is lost.
--journal: pai-mind's, for the judge's own word of each line ("was said to: Person"). It keeps that word for the lamp's remarks, and doesn't get it back itself.
Asked again, `today` has to give about what the lamp gave, else what is told here isn't what the lamp told. Lines that sounded like its name or like "stop" are left out there."""
import collections, concurrent.futures, json, os, re

import loop

WANT = {"call/verdict", "hearing/line", "world/state"}
WHOM = {"Person": "to another person", "Phone": "on the phone", "Themselves": "to themselves", "Pet": "to a pet", "Radio": "from a radio or a television"}
WAYS = ("today", "why", "to", "why_to")


def rows_of(path):
    path = os.path.join(path, "bus.jsonl") if os.path.isdir(path) else path
    with open(path, encoding="utf-8") as rows:
        for row in rows:
            try:
                row = json.loads(row)
            except ValueError:
                continue
            header = row.get("header") or {}
            topic, body = row.get("t") or header.get("topic"), row.get("b") if "t" in row else row.get("payload")
            if topic in WANT and isinstance(body, dict):
                yield row.get("at") or (row.get("recv_us") or header.get("at_us") or 0) / 1000, topic, body


def lines_of(rows):
    """Each line settled with no name and no hand: (its verdict, the line as it was over, the room as it was then)."""
    heard, room, seen, found = {}, None, set(), []
    for _, topic, body in sorted(rows, key=lambda row: row[0]):
        if topic == "world/state":
            room = body
        elif topic == "hearing/line":
            if body.get("final"):
                heard[body.get("line")] = body
        elif body.get("settled") and body.get("line") and body["line"] not in seen:
            seen.add(body["line"])
            called = body.get("called") or {}
            line = heard.get(body["line"])
            if (called.get("open") and called.get("why") != "for_me") or not (line and line.get("words") and room):
                continue
            found.append((body, line, room))
    return found


def before(verdict, line, room):
    """What was said before it, oldest first, as `Heard::of` reads it, with what it leaves out: `why` of the lamp's words, `to` of theirs."""
    entries = [one for one in ((room.get("happened") or {}).get("entries") or []) if one.get("at_us", 0) <= verdict["at_us"]]
    judged = {one.get("ref"): one["judged"] for one in entries if one.get("judged")}
    judged.update({one.get("ref"): one["heard"]["called"] for one in entries if (one.get("heard") or {}).get("called") and one.get("ref") not in judged})
    faces = {}
    for one in entries:
        said = one.get("heard") or {}
        if said.get("face") and (said.get("sound") or {}).get("voice") is not None:
            faces[said["sound"]["voice"]] = said["face"]

    def who(said):
        voice = (said.get("sound") or {}).get("voice")
        return said.get("face") or faces.get(voice) or (f"voice {voice}" if voice is not None else None)

    told = []
    for one in entries:
        if one.get("heard") and one.get("ref") != line["line"] and one["heard"].get("words"):
            called = judged.get(one.get("ref"))
            to = None if called is None else called.get("why") or "called" if called.get("open") else "left"
            told.append({"who": who(one["heard"]), "words": one["heard"]["words"], "ago": (verdict["at_us"] - one["at_us"]) // 1_000_000, "to": to, "ref": one.get("ref")})
        elif one.get("said") and one["said"].get("answers") != line["line"]:
            answers = one["said"].get("answers")
            called = judged.get(answers) or {}
            why = "own" if not answers else "not known" if not called else "guess" if called.get("why") == "for_me" else "name"
            told.append({"who": "you", "words": one["said"].get("text") or "(your words aren't told here)", "ago": (verdict["at_us"] - one["at_us"]) // 1_000_000, "why": why})
    return told, who(line)


def view(room):
    signals = room.get("signals") or {}
    if signals.get("camera") is False:
        return "shut"
    look = signals.get("faces")
    while isinstance(look, dict):
        look = look["faces"] if "faces" in look else look.get("it")
    return len(look) if isinstance(look, list) else "not known"


def facts(verdict, line, room, words_of):
    """The facts of one line, as codes: first those the judge is told, then, with a star, those it isn't."""
    told, who = before(verdict, line, room)
    theirs, own = [one for one in told if one["who"] != "you"], [one for one in told if one["who"] == "you"]
    last, sure = theirs[-1] if theirs else None, line.get("person_sure")
    some = lambda n, *steps: next((f"up to {step}" for step in steps if n <= step), f"over {steps[-1]}")
    to_it = {one["who"] for one in theirs if one["to"] in ("name", "touch", "called")}
    guessed = {one["who"] for one in theirs if one["to"] == "for_me"}
    left = {one["who"] for one in theirs if one["to"] == "left"}
    yield "whose voice it is", "somebody" if who is None else "told apart"
    yield "words in it", some(len(line["words"].split()), 3, 7)
    yield "in view", str(view(room))
    yield "sure that a person spoke", "not told" if sure is None else some(sure, 50, 90)
    yield "it had last spoken, seconds before", some(own[-1]["ago"], 10, 30) if own else "never"
    yield "the line before, seconds before", some(last["ago"], 5, 15) if last else "none"
    yield "* it had last spoken for", own[-1]["why"] if own else "–"
    yield "* the line before was", "none" if not last else {"left": "left alone", "for_me": "taken by a guess", None: "not settled yet"}.get(last["to"], "a call")
    if words_of:
        yield "* its own word of the line before", words_of.get(last["ref"], "none kept") if last else "none"
    yield "* this voice, till then", "can't be told" if who is None else "called it" if who in to_it else "taken for it by a guess" if who in guessed else "only spoke to others" if who in left else "never heard"
    yield "* calls in what it is told", some(sum(one["to"] in ("name", "touch", "called") for one in theirs), 0, 1)


def told_text(way, verdict, line, room, words_of):
    told, who = before(verdict, line, room)
    letters, seen = {}, view(room)

    def name(whose):
        return "you" if whose == "you" else "somebody" if whose is None else f"voice {letters.setdefault(whose, chr(65 + len(letters) % 26))}"

    text = {"shut": "Your camera is shut, so you can't see who is here.\n", "not known": "", 0: "In view: nobody.\n", 1: "In view: one person.\n", 2: "In view: two people.\n"}.get(seen, f"In view: {seen} people.\n")
    text += "Said before, oldest first:\n"
    for one in told:
        note = ""
        if way in ("why", "why_to") and one["who"] == "you":
            note = {"name": " (You had been called by your name.)", "guess": " (Nobody had called you by your name. You took the words before it to be for you.)", "own": " (Nobody had asked you anything.)"}.get(one["why"], "")
        elif way in ("to", "why_to") and one.get("to") == "left":
            whom = WHOM.get(words_of.get(one["ref"]))
            note = f" (You took that to be said {whom}.)" if whom else " (You took that to be for somebody else.)"
        words = " ".join(one["words"].split()).replace('"', "'")
        text += f'- {one["ago"]} s ago, {name(one["who"])} said: "{words}"{note}\n'
    words = " ".join(line["words"].split()).replace('"', "'")
    text += ("" if told else "- nothing\n") + f'Just now, {name(who)} said: "{words}"'
    sure = line.get("person_sure")
    if sure is None:
        return text
    if sure < 50:
        return text + f"\nBy the sound alone you are {100 - sure} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
    return text + f"\nBy the sound alone you are {sure} of 100 sure that a person spoke just now."


def words_in(path):
    found = {}
    if path:
        with open(path, encoding="utf-8", errors="replace") as rows:
            for row in rows:
                one = re.search(r"pai-call: line (\S+) was said to: (\w+)", row)
                if one:
                    found[one[1]] = one[2]
    return found


def main():
    p = loop.options(__doc__)
    p.add_argument("runs", nargs="+"); p.add_argument("--journal"); p.add_argument("--meant", action="store_true"); p.add_argument("--ways", default=",".join(WAYS))
    a = p.parse_args()
    words_of, lines = words_in(a.journal), [one for run in a.runs for one in lines_of(rows_of(run))]
    took = lambda verdict: bool(verdict["called"].get("open"))
    if not (a.url or a.judge):
        table = collections.defaultdict(collections.Counter)
        for verdict, line, room in lines:
            for fact, is_so in facts(verdict, line, room, words_of):
                table[fact][is_so, took(verdict)] += 1
        n = collections.Counter(took(verdict) for verdict, *_ in lines)
        print(f"{len(lines)} lines nobody called it in: {n[True]} taken for the lamp, {n[False]} left alone. A star: the judge isn't told.\n\n| fact | | taken | left alone |\n|---|---|---:|---:|")
        for fact, cells in table.items():
            for is_so in sorted({key[0] for key in cells}):
                print(f"| {fact} | {is_so} | {cells[is_so, True]} | {cells[is_so, False]} |")
        return
    judge = loop.judge_of(p, a)
    asked = [one for one in lines if one[0].get("score") is None and not one[0].get("stop_sound")]
    ways = a.ways.split(",")
    jobs = [(way, one) for way in ways for one in asked]
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        said_to = list(pool.map(lambda job: judge(told_text(job[0], *job[1], words_of)), jobs))
    print(f"{len(asked)} of {len(lines)} lines; the lamp itself took {sum(took(one[0]) for one in asked)}.\n\n| way | {'left alone, so lost' if a.meant else 'taken for the lamp, wrongly'} | no answer |\n|---|---:|---:|")
    for way in ways:
        words = [word for (its, _), word in zip(jobs, said_to) if its == way]
        known = [word for word in words if word != "no answer"]
        print(f"| `{way}` | {sum((word == 'lamp') != a.meant for word in known)} of {len(known)} | {len(words) - len(known)} |")


if __name__ == "__main__":
    main()
