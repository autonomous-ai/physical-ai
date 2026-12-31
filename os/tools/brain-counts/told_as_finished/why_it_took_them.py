#!/usr/bin/env python3
"""Nobody is there, another voice in the room goes on, and the lamp answers it: by which way did each of those lines come in (Builder 4, #13165, 8203911251)?

    python3 -B -I why_it_took_them.py [--from HH:MM:SS] [--to HH:MM:SS] BUS...      BUS as changed.py, or a day's folder with a file for each topic (`mind_decision.jsonl`, packed or not, also one still being written). No model, no word printed
    python3 -B -I why_it_took_them.py --test

Wanted of the bus: mind/decision, call/verdict, hearing/line, voice/line, world/state. One missing altogether, and it says NOT COUNTED.
Every decision about a line that wasn't typed, and that said something or did something. For each the way in, the first that holds:
  its timer      nobody said a line: a timer the talk had set for itself came due (`own-...` as the decision's cause)
  by name        its name was heard or read in the line (`call/verdict`, `why: name` or `name_confirmed`)
  after a timer  a talk was open, and the lamp's last words before the line came of such a timer, or were a reminder
  its question   a talk was open, and the lamp's last words before the line ended with a question mark
  open talk      a talk was open, and they didn't
  no talk open   the judge took it as said to the lamp all the same
"A talk open" is `conversation_open` of the last world/state before the line began: what the judge goes by too. Beside each: how many faces the eyes had, how long nobody had been seen, how sure the ear
was of a person, whether the lamp's answer ended with a question, and what it did. A line over which the lamp was still speaking is marked: its last words are then those before.
**Who had begun that talk,** the last column but one: a line in an open talk has the beginning of the decision before it, back to the first of them:
  its name       somebody had called it by name
  typed          one of our typed lines
  the judge      a line without the name, with no talk open, taken as said to the lamp
  its timer      a timer the talk had set for itself · its reminder, its own remark: words of the lamp's that answered no line
And apart, as Builder 4 asks (8205370004): how many lines came right behind such words of its own, the timer's, the reminder's or the remark's. "Did you take your pills?", "Yes, just now." has no name in it, and is meant for
it as much as a line can be: whatever is told of who began a talk must not lose these.
So "the judge" and "its timer" are talks that nobody ever called it for. A talk begun before the record does so says "before the record".
**Whose they were,** first of all: `its` is hear-m2's rule of `their_lines.py` (`8bbb8ad3d8`, 8204799019), word for word: a line is the other lamp's if three in four of its words come from our own trouble
sentences. The table of the ways stands three times: all, the other lamp's, and the rest. The rest may hold scraps of it too. For counts alone, never for the lamp.
Set by Builder 4 before the run: one way in for 21 or more of 41 is where a design begins. With another number of lines: more than half. If nearly all are the other lamp's, that says something about two lamps and nothing about a home with a television (8204882842)."""
import argparse, bisect, collections, datetime, lzma, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("mind/decision", "call/verdict", "hearing/line", "voice/line", "world/state")
WAYS = ("its timer", "by name", "after a timer", "its question", "open talk", "no talk open", "not in the record")

OTHERS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
KEYS = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def its(words):
    words = re.findall(r"[a-z']+", (words or "").lower())
    return bool(words) and sum(word in OTHERS for word in words) / len(words) >= .75 and bool(KEYS & set(words))


def rows(names):
    """All of WANTED in them. A day of the lamp's own recorder is a folder with one file for each topic; its last line, or its last packed block, may be half written."""
    for name in names:
        files = [name]
        if os.path.isdir(name) and not any(os.path.exists(os.path.join(name, one)) for one in ("bus.jsonl", "bus.jsonl.gz", "bus.jsonl.xz", "rec.jsonl")):
            files = []
            for topic in changed.WANTED:
                plain, gz, xz = (os.path.join(name, topic.replace("/", "_") + end) for end in (".jsonl", ".jsonl.gz", ".jsonl.xz"))
                # The lamp packs a closed file anew: the same hours lie in both, and count once.
                its = [path for path in (plain, gz if os.path.exists(gz) else xz) if os.path.exists(path)]
                files += its
                if not its:
                    print(f"{os.path.basename(name)}: no {topic} in this record", file=sys.stderr)
        for file in files:
            try:
                yield from changed.rows(file)
            except (EOFError, lzma.LZMAError):
                print(f"{os.path.basename(file)}: its end is missing, counted up to there", file=sys.stderr)


def asks(text):
    return (text or "").rstrip().rstrip("\"'”’)").endswith("?")


def lay_out(bus):
    lines, verdicts, decisions, spoken, world = {}, {}, {}, [], []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("start_us"):
            one = lines.setdefault(name, {"start_us": body["start_us"], "typed": False, "sure": None, "words": ""})
            one["words"] = (body.get("words") or "").strip() or one["words"]
            one["typed"] |= (body.get("called") or {}).get("why") == "typed"
            if body.get("person_sure") is not None:
                one["sure"] = body["person_sure"]
        elif topic == "call/verdict" and name and body.get("settled"):
            verdicts[name] = body
        elif topic == "voice/line":
            spoken.append((at, body))
        elif topic == "world/state" and body.get("at_ms") is not None:
            here, state = body.get("here") or {}, body.get("state") or body
            world.append({"at": at, "lag": at - state["at_ms"] if "at_ms" in state else at - body["at_ms"], "open": bool(state.get("conversation_open")), "faces": state.get("people_in_view"),
                          "unseen_us": here.get("unseen_since_us"), "someone": here.get("someone")})
        elif topic == "mind/decision" and body.get("cause") == "line" and body.get("id"):
            # Told again once its words are over: the first time counts, what it did is the last's.
            one = decisions.setdefault(body["id"], {"at": at, "line": body.get("cause_id") or "", "said": False, "acts": []})
            one["said"] |= bool(body.get("said"))
            one["acts"] = [act.get("verb") or "?" for act in body.get("acts") or [] if isinstance(act, dict)] or one["acts"]
    out, times, said_at = [], [then["at"] for then in world], [at for at, _ in spoken]
    before = lambda some, when, at: some[bisect.bisect_right(when, at) - 1] if bisect.bisect_right(when, at) else None
    replies = collections.defaultdict(list)
    for _, said in spoken:
        replies[said.get("answers")].append(said)
    for one in sorted(decisions.values(), key=lambda one: one["at"]):
        if not (one["said"] or one["acts"]):
            continue
        line, verdict = lines.get(one["line"]), verdicts.get(one["line"]) or {}
        called = verdict.get("called") or {}
        if called.get("why") == "typed" or line and line["typed"]:
            out.append({"way": "typed", "at": one["at"], "line": one["line"], "begun": "typed"})
            continue
        now = before(world, times, one["at"]) or {}
        lag = now.get("lag")
        began = line["start_us"] / 1000 + lag if line and lag is not None else one["at"] if one["line"].startswith("own-") else None
        then = before(world, times, began) if began is not None else None
        last = (before(spoken, said_at, began) or (0, None))[1] if began is not None else None
        after_timer = bool(last) and (last.get("own") == "reminder" or any((last.get(key) or "").startswith("own-") for key in ("answers", "ask")))
        if one["line"].startswith("own-"):
            way = "its timer"
        elif called.get("why") == "name" or verdict.get("name_confirmed"):
            way = "by name"
        elif then is None:
            way = "not in the record"
        elif not then["open"]:
            way = "no talk open"
        else:
            way = "after a timer" if after_timer else "its question" if last and asks(last.get("text")) else "open talk"
        if way in ("its timer", "by name"):
            begun = {"by name": "its name"}.get(way, way)
        elif way == "no talk open":
            begun = "the judge"
        elif last and not last.get("answers"):
            begun = "its reminder" if last.get("own") == "reminder" else "its own remark"
        else:
            begun = out[-1]["begun"] if out else "before the record"
        answers = replies[one["line"]]
        out.append({"way": way, "line": one["line"], "why": called.get("why"), "score": verdict.get("score"), "at": one["at"], "begun": begun, "answers_it": way in ("after a timer", "its question", "open talk") and bool(last) and (after_timer or not last.get("answers")), "whose": "nobody's" if way == "its timer" else "the other lamp's" if line and its(line["words"]) else "the rest", "faces": now.get("faces"), "unseen": one["at"] - now["lag"] - now["unseen_us"] / 1000 if now.get("unseen_us") else None, "sure": (line or {}).get("sure"),
                    "asks": bool(answers) and asks(answers[-1].get("text")), "said": one["said"], "acts": one["acts"], "last_asked": bool(last) and asks(last.get("text")),
                    "over": began is not None and any(said.get("answers") != one["line"] for _, said in spoken[bisect.bisect_right(said_at, began):bisect.bisect_left(said_at, one["at"])])})
    return out


def ways(name, some, out):
    out("")
    out(f"**{name}: {len(some)}**")
    if not some:
        return
    out("")
    out("| way in | decisions | answered with a question | set a timer or reminder | nobody in view |")
    out("|---|---:|---:|---:|---:|")
    for way in WAYS:
        group = [one for one in some if one["way"] == way]
        if group:
            out(f"| {way} | {len(group)} | {sum(one['asks'] for one in group)} | {sum(any(act.startswith(('set_', 'repeat_')) for act in one['acts']) for one in group)} | {sum(one['faces'] == 0 for one in group)} |")
    out("")
    out("the talk had been begun by: " + ", ".join(f"{who} {n}" for who, n in collections.Counter(one["begun"] for one in some).most_common()))
    out(f"right behind words the lamp itself had begun with: {sum(one['answers_it'] for one in some)}")
    way, most = collections.Counter(one["way"] for one in some).most_common(1)[0]
    talk = [one for one in some if one["way"] in ("its question", "open talk", "after a timer")]
    out("")
    out(f"in an open talk {len(talk)}: the lamp's last words had been a question in {sum(one['last_asked'] for one in talk)}, whoever had begun them")
    out(f"answered at all {sum(one['said'] for one in some)}, with a question {sum(one['asks'] for one in some)}")
    out(f"the most: {way}, {most} of {len(some)}: " + ("ONE WAY IN, more than half" if most * 2 > len(some) else "no one way in"))


def report(bus, out=print):
    bus = list(bus)
    missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
    if missing:
        out("NOT COUNTED: nothing in it of " + ", ".join(missing))
        return []
    every = lay_out(bus)
    some = [one for one in every if one["way"] != "typed"]
    if not some:
        out("NOT COUNTED: no decision about a line that wasn't typed")
        return []
    out("| at | whose | way in | talk begun by | faces | nobody seen for | sure of a person | over its voice | its answer | did |")
    out("|---|---|---|---|---:|---:|---:|---|---|---|")
    for one in some:
        unseen = "" if one["unseen"] is None else f"{one['unseen'] / 1000:.0f} s"
        out(f"| {datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S} | {one['whose']} | {one['way']} | {one['begun']} | {'?' if one['faces'] is None else one['faces']} | {unseen} | "
            f"{'' if one['sure'] is None else one['sure']} | {'yes' if one['over'] else ''} | {'a question' if one['asks'] else 'said' if one['said'] else 'silent'} | {', '.join(one['acts'])} |")
    out("")
    out(f"{len(some)} decisions on what nobody typed, beside {len(every) - len(some)} typed ones")
    for whose in (None, "the other lamp's", "the rest"):
        ways(whose or "all, its own timers too", [one for one in some if whose in (None, one["whose"])], out)
    return some


def test():
    boot, bus = 1_798_580_000_000, []
    say = lambda at, topic, body: bus.append((boot + at, topic, body))
    state = lambda at, is_open, faces=0: say(at, "world/state", {"at_ms": at, "conversation_open": is_open, "people_in_view": faces, "here": {"someone": False, "unseen_since_us": 1_000_000}})

    def heard(name, start, why, settled=True, **more):
        say(start + 900, "hearing/line", {"line": name, "final": True, "start_us": start * 1000, "words": "SECRET", "called": {"open": False}, "person_sure": 97, **more})
        say(start + 1000, "call/verdict", {"line": name, "settled": settled, "called": {"open": True, "why": why}})

    def decided(name, at, text=None, acts=(), ask=None):
        body = {"id": f"d-{name}", "cause": "line", "cause_id": name, "said": text is not None, "acts": [{"actor": "schedule", "verb": act} for act in acts]}
        say(at, "mind/decision", body)
        if text is not None:
            say(at + 800, "voice/line", {"text": text, "by": "lamp", "source": "reply", "answers": name})
            say(at + 801, "mind/decision", {**body, "over": {}})

    state(2_000, False)
    heard("l-1", 3_000, "for_me")                                       # no talk open
    decided("l-1", 4_100, "What was it you wanted me to ask?")
    state(5_000, True)
    heard("l-2", 6_000, "for_me", words="Sorry, my thoughts are slow just now. Ask me again in a moment.")                                    # behind its question
    decided("l-2", 7_100, "I'll ask you again. When?", ["set_timer"])
    state(8_000, True)
    heard("l-3", 8_500, "window")                                       # behind its question
    decided("l-3", 9_600, "All right.")
    state(11_000, True)
    heard("l-4", 12_000, "for_me")                                      # an open talk, no question
    decided("l-4", 13_100, None, ["keep_watch"])
    decided("own-0a1b2c3d-4-1-", 60_000, "You wanted me to ask again.")  # its timer
    state(61_500, True)
    heard("l-5", 62_000, "for_me")                                      # after a timer
    decided("l-5", 63_100, "What is it?")
    heard("l-6", 70_000, "name")
    decided("l-6", 71_100, "Yes?")
    heard("l-7", 80_000, "typed")
    decided("l-7", 81_100, "Your timer is set.", ["set_timer"])
    heard("l-8", 85_000, "for_me")                                      # neither said nor done
    decided("l-8", 86_100)
    lines = []
    some = report(bus, lines.append)
    assert [one["way"] for one in some] == ["no talk open", "its question", "its question", "open talk", "its timer", "after a timer", "by name"], [one["way"] for one in some]
    assert [one["asks"] for one in some] == [True, True, False, False, False, True, True]
    assert abs(some[0]["unseen"] - 3_100) < 1 and some[0]["sure"] == 97 and some[0]["faces"] == 0
    assert [one["begun"] for one in some] == ["the judge", "the judge", "the judge", "the judge", "its timer", "its timer", "its name"], [one["begun"] for one in some]
    # A typed line opens a talk too, and the lamp's own remark; what goes on behind them has their beginning.
    more = list(bus)
    bus.clear()
    state(2_000, False)
    heard("t-1", 3_000, "typed")
    decided("t-1", 4_000, "It is ten.")
    state(5_000, True)
    heard("t-2", 6_000, "for_me")
    decided("t-2", 7_000, "Yes.")
    say(40_000, "voice/line", {"text": "Look, the sun.", "by": "lamp", "source": "exact"})
    state(41_000, True)
    heard("t-3", 42_000, "for_me")
    decided("t-3", 43_000, "Quite.")
    state(44_500, True)
    heard("t-4", 45_000, "for_me")
    decided("t-4", 46_000, "Hm.")
    assert [one["begun"] for one in report(bus, lambda text: None)] == ["typed", "its own remark", "its own remark"]
    say(80_000, "voice/line", {"text": "Did you take your pills?", "by": "lamp", "source": "exact", "own": "reminder"})
    state(81_000, True)
    heard("t-5", 82_000, "for_me")
    decided("t-5", 83_000, "Good.")
    assert [(one["begun"], one["answers_it"]) for one in report(bus, lambda text: None)] == [("typed", False), ("its own remark", True), ("its own remark", False), ("its reminder", True)]
    bus[:] = more
    assert [one["whose"] for one in some] == ["the rest", "the other lamp's", "the rest", "the rest", "nobody's", "the rest", "the rest"]
    assert its("ask me again in a moment") and its("Sorry, I couldn't answer that.") and not its("Can you ask Anna to call me?") and not its("What time is it?") and not its("")
    text = "\n".join(lines)
    assert "**the other lamp's: 1**" in text and "**the rest: 5**" in text and "thoughts" not in text, text
    assert "beside 1 typed" in text and "no one way in" in text and "SECRET" not in text and "wanted" not in text, text
    assert "last words had been a question in 2" in text, text
    short = [row for row in bus if row[1] != "world/state"]
    assert report(short, lines.append) == [] and lines[-1].endswith("world/state")
    folder(bus, some)
    print("ok")


def folder(bus, some):
    """The same record as the lamp's recorder keeps a day: a file for each topic, one packed and broken off."""
    import base64, gzip, json, tempfile
    changed.WANTED = TOPICS
    with tempfile.TemporaryDirectory() as name:
        for topic in TOPICS:
            text = "".join(json.dumps({"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n" for at, one, body in bus if one == topic)
            path = os.path.join(name, topic.replace("/", "_") + ".jsonl")
            if topic == "world/state":
                whole = gzip.compress(text.encode())
                more = gzip.compress(b'{"header": {"topic": "world/state"' + os.urandom(4_000))
                open(path + ".gz", "wb").write(whole + more[:2_000])
            else:
                open(path, "w").write(text + '{"header": {"topic": "' + topic)
        read = [row for row in rows([name])]
    assert len(read) == len(bus), (len(read), len(bus))
    assert [(one["at"], one["way"], one["begun"]) for one in report(read, lambda text: None)] == [(one["at"], one["way"], one["begun"]) for one in some]


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--from", dest="since", default="00:00:00")
    given.add_argument("--to", default="24:00:00")
    given.add_argument("bus", nargs="+")
    given = given.parse_args()
    changed.WANTED = TOPICS
    whole = lambda text: (text + ":00" if text.count(":") == 1 else text)
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}"
    report(row for row in rows(given.bus) if whole(given.since) <= clock(row[0]) < whole(given.to))


if __name__ == "__main__":
    main()
