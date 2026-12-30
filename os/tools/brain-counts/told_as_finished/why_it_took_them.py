#!/usr/bin/env python3
"""Nobody is there, another voice in the room goes on, and the lamp answers it: by which way did each of those lines come in (Builder 4, #13165, 8203911251)?

    python3 -B -I why_it_took_them.py [--from HH:MM:SS] [--to HH:MM:SS] BUS      BUS as changed.py. No model, no word printed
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
Set by Builder 4 before the run: one way in for 21 or more of 41 is where a design begins. With another number of lines: more than half."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("mind/decision", "call/verdict", "hearing/line", "voice/line", "world/state")
WAYS = ("its timer", "by name", "after a timer", "its question", "open talk", "no talk open", "not in the record")


def asks(text):
    return (text or "").rstrip().rstrip("\"'”’)").endswith("?")


def lay_out(bus):
    lines, verdicts, decisions, spoken, world = {}, {}, {}, [], []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("start_us"):
            one = lines.setdefault(name, {"start_us": body["start_us"], "typed": False, "sure": None})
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
    out = []
    for one in sorted(decisions.values(), key=lambda one: one["at"]):
        if not (one["said"] or one["acts"]):
            continue
        line, verdict = lines.get(one["line"]), verdicts.get(one["line"]) or {}
        called = verdict.get("called") or {}
        if called.get("why") == "typed" or line and line["typed"]:
            out.append({"way": "typed", "at": one["at"]})
            continue
        near = [then for then in world if then["at"] <= one["at"]]
        lag = near[-1]["lag"] if near else None
        began = line["start_us"] / 1000 + lag if line and lag is not None else one["at"] if one["line"].startswith("own-") else None
        then = next((then for then in reversed(near) if began is not None and then["at"] <= began), None)
        last = next((said for at, said in reversed(spoken) if began is not None and at <= began), None)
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
        answers = [said for at, said in spoken if said.get("answers") == one["line"]]
        now = near[-1] if near else {}
        out.append({"way": way, "at": one["at"], "faces": now.get("faces"), "unseen": one["at"] - now["lag"] - now["unseen_us"] / 1000 if now.get("unseen_us") else None, "sure": (line or {}).get("sure"),
                    "asks": bool(answers) and asks(answers[-1].get("text")), "said": one["said"], "acts": one["acts"], "last_asked": bool(last) and asks(last.get("text")),
                    "over": any(began is not None and began < at < one["at"] and said.get("answers") != one["line"] for at, said in spoken)})
    return out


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
    out("| at | way in | faces | nobody seen for | sure of a person | over its voice | its answer | did |")
    out("|---|---|---:|---:|---:|---|---|---|")
    for one in some:
        unseen = "" if one["unseen"] is None else f"{one['unseen'] / 1000:.0f} s"
        out(f"| {datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S} | {one['way']} | {'?' if one['faces'] is None else one['faces']} | {unseen} | "
            f"{'' if one['sure'] is None else one['sure']} | {'yes' if one['over'] else ''} | {'a question' if one['asks'] else 'said' if one['said'] else 'silent'} | {', '.join(one['acts'])} |")
    out("")
    out(f"{len(some)} decisions on what nobody typed, beside {len(every) - len(some)} typed ones")
    out("")
    out("| way in | decisions | answered with a question | set a timer or reminder | nobody in view |")
    out("|---|---:|---:|---:|---:|")
    for way in WAYS:
        group = [one for one in some if one["way"] == way]
        if group:
            out(f"| {way} | {len(group)} | {sum(one['asks'] for one in group)} | {sum(any(act.startswith(('set_', 'repeat_')) for act in one['acts']) for one in group)} | {sum(one['faces'] == 0 for one in group)} |")
    ways = collections.Counter(one["way"] for one in some)
    way, most = ways.most_common(1)[0]
    talk = [one for one in some if one["way"] in ("its question", "open talk", "after a timer")]
    out("")
    out(f"in an open talk {len(talk)}: the lamp's last words had been a question in {sum(one['last_asked'] for one in talk)}, whoever had begun them")
    out(f"answered at all {sum(one['said'] for one in some)}, with a question {sum(one['asks'] for one in some)}")
    out(f"the most: {way}, {most} of {len(some)}: " + ("ONE WAY IN, more than half" if most * 2 > len(some) else "no one way in"))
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
    heard("l-2", 6_000, "for_me")                                       # behind its question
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
    text = "\n".join(lines)
    assert "beside 1 typed" in text and "no one way in" in text and "SECRET" not in text and "wanted" not in text, text
    assert "last words had been a question in 2" in text, text
    short = [row for row in bus if row[1] != "world/state"]
    assert report(short, lines.append) == [] and lines[-1].endswith("world/state")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--from", dest="since", default="00:00:00")
    given.add_argument("--to", default="24:00:00")
    given.add_argument("bus")
    given = given.parse_args()
    changed.WANTED = TOPICS
    whole = lambda text: (text + ":00" if text.count(":") == 1 else text)
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S}"
    report(row for row in changed.rows(given.bus) if whole(given.since) <= clock(row[0]) < whole(given.to))


if __name__ == "__main__":
    main()
