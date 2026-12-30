#!/usr/bin/env python3
"""Somebody asks it for an act. What did the mind ask the body to do, how often, and was it done? The mind's half of "asking for an act" (PM and Builder 4, #13196, 8212190848, 8212257874).

    python3 -B -I did_it_do_it.py RUN        a played asks-12, dance10 or gate-dance12: a folder with cases.jsonl and the bus (one file, or one for each topic)
    python3 -B -I did_it_do_it.py --test

It reads mind/decision, act/progress, body/posture and world/state, and prints ids, names of acts, degrees, levels and seconds. No word that anybody said, and none of the lamp's.

Of each request, from its first word to the next request (in gate-dance12 to the "stop"):
  the mind    each act of its answers to a line, by name; "back" behind one that a look back asked for once its words were out
  the acts    what act/progress tells of them: begun, and how it ended. An act marked inside its own words (its ask ends in m and a number) stands apart: it's the lamp's own way of talking
  the thing   what is asked for, seen from outside: where the head points and how far up it stands (body/posture), and the light it shows at rest (world/state)
Right is all of these, Builder 4's bar for asks-12 with "once" said in full:
  done        an act was begun for it, and the thing itself is so afterwards; a nod, a shake and a dance: the act came to its end. In gate-dance12, whose dances are stopped on purpose, that it began
  once        no act that does it was begun twice. What a skill or an act asks as one of its own steps, its cause that run and not the line, is part of it
  no other    no act begun that wasn't asked for, but for those marked in its words
  in time     it began within 2 s behind the answer's first word, or before it
"?" if the thing was so already as it was asked, or its end isn't told: no yes.
How the thing is told: left is a turn of 5 degrees and more to its left at some time, up and down the same with the head, straight is within 10 degrees of the middle and nearer than before, taller is 5 of 100 and more. Below 5 degrees nobody across a desk is sure of it.
Whether what it *said* about it is true isn't judged here: that takes its words, and Builder 4 reads those. An act that wasn't done, with words said, is marked "said something"."""
import argparse, collections, gzip, json, math, os, re, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "told_as_finished"))
import changed, why_it_took_them

TOPICS = ("mind/decision", "act/progress", "body/posture", "world/state")
TURN, MIDDLE, TALLER, LATE = 5, 10, 5, 2_000
WARM = ("warm", "yellow", "orange", "red", "candlelight", "sunset")
PARTS = ("body", "light", "skills")
MARKED = re.compile(r"-[mf]\d+$")


def cases_of(run):
    path = next(os.path.join(run, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.exists(os.path.join(run, one)))
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as file:
        return [json.loads(row) for row in file if row.strip()]


def asked_for(name):
    """What the request wants, by its id: the lists' own `want` is a sentence."""
    if name.startswith("asks-"):
        return ("taller", "left", "warmer", "nod", "up", "dimmer", "shake", "blue", "down", "off", "on", "straight")[int(name[5:]) - 1]
    return "a dance begun" if name.startswith("in-a-dance-") else "dance"


def by_name(want):
    """Which act does it, by its name."""
    return {"nod": r"\bnod\b|(^|\W)nod$", "shake": r"head_?shake|shake", "taller": r"pose|stand|stretch", "left": r"left", "up": r"(look|aim)_up|ceiling|gaze_up", "down": r"(look|aim)_down|desk", "straight": r"straight|cent|ahead|aim_user|look_at_face|home|front",
            "dance": r"dance|wiggle|music_", "a dance begun": r"dance|wiggle|music_"}.get(want, r"light")


def so(want, before, after, during):
    """Whether the thing is so, and it in figures. None: it was so already, or nobody told."""
    if want in ("left", "up", "down", "straight", "taller"):
        places = [one for one in during if one]
        if not before or not places:
            return None, "its posture isn't told"
        if want == "taller":
            most = max(one["share"] for one in places)
            told = f"{before['share']} → {most} of 100"
            return (None, told + ", it stood tall already") if before["share"] >= 95 else (most - before["share"] >= TALLER, told)
        yaw, pitch = (lambda one: math.degrees(one["aim"]["yaw_rad"])), (lambda one: math.degrees(one["aim"]["pitch_rad"]))
        if want == "straight":
            was, now = abs(yaw(before)), abs(yaw(places[-1]))
            told = f"{was:.0f}° → {now:.0f}° off the middle"
            return (None, told + ", it was straight already") if was < TURN else (now <= MIDDLE and now < was, told)
        of, way = (yaw, 1) if want == "left" else (pitch, 1 if want == "up" else -1)
        most = max((way * (of(one) - of(before)) for one in places))
        return most >= TURN, f"{most:.0f}° {want}"
    if not before or not after:
        return None, "its light isn't told"
    look = lambda one: f"{one['colour']} {one['level']}" if one["on"] else "off"
    told = f"{look(before)} → {look(after)}"
    was, now = ({"off": not one["on"], "on": one["on"], "blue": one["on"] and one["colour"] == "blue"}.get(want) for one in (before, after))
    if want == "dimmer":
        return (None, told) if not before["on"] or before["level"] <= 1 else (after["on"] and after["level"] < before["level"], told)
    if want == "warmer":
        return (None, told + ", warm already") if before["on"] and before["colour"] in WARM and before == after else (after["on"] and after["colour"] in WARM, told)
    return (None, told + ", so already") if was else (now, told)


def judge(run_cases, bus):
    of = {topic: [(at, body) for at, name, body in bus if name == topic] for topic in TOPICS}
    light = [(at, ((body.get("self") or {}).get("light"))) for at, body in of["world/state"]]
    light = [(at, one) for at, one in light if one]
    last = lambda rows, at: next((one for when, one in reversed(rows) if when <= at), None)
    out = []
    for n, case in enumerate(run_cases):
        since = case["said"][0]["from"]
        until = run_cases[n + 1]["said"][0]["from"] if n + 1 < len(run_cases) else math.inf
        if len(case["said"]) > 1:
            until = min(until, case["said"][1]["from"])
        want, decided = asked_for(case["id"]), collections.OrderedDict()
        for at, body in of["mind/decision"]:
            if since <= at < until and body.get("cause") == "line":
                decided[body["id"]] = body
        # The same answer is told again as it ends; a look back's acts may be on it alone.
        names = {body["cause_id"] for body in decided.values()} | set(decided)
        asked = [(act["actor"], act["verb"], act.get("setting"), act.get("looked_back")) for body in decided.values() for act in body.get("acts", []) if act["actor"] in PARTS]
        acts, first_word = collections.OrderedDict(), None
        for at, body in of["act/progress"]:
            if not since <= at < until or not (body.get("asked_by") in names or body.get("cause") in names):
                continue
            if body["kind"] == "speech":
                if body["status"] == "started" and first_word is None:
                    first_word = at
                continue
            one = acts.setdefault(body["id"], {"what": body["what"], "kind": body["kind"], "marked": bool(MARKED.search(body["id"])), "step": body.get("cause") not in (None, *names), "began": None, "ended": None, "why": None})
            if body["status"] == "started":
                one["began"] = at
            elif body["status"] != "waits":
                one["ended"], one["why"] = body["status"], body.get("why")
                # An act that ends at once tells no beginning.
                one["began"] = one["began"] or (at if body.get("began", True) and body["status"] == "done" else None)
        does = re.compile(by_name(want), re.I)
        its = [one for one in acts.values() if one["began"] and does.search(one["what"])]
        begun = [one for one in acts.values() if one["began"] and not one["step"] and not one["marked"]]
        if not its and len(begun) == 1:  # by another name than any here: then the thing itself decides
            its = begun
        own = [one for one in its if not one["step"]] or its[:1]
        others = [one for one in begun if one not in its and one["kind"] in ("move", "light", "skill")]
        wrong, open_ = [], []
        if want in ("nod", "shake", "dance", "a dance begun"):
            done, told = (bool(its) if want == "a dance begun" else any(one["ended"] == "done" for one in its)), ""
            if its and not done and all(one["ended"] is None for one in its):
                done = None
                told = "its end isn't told"
        else:
            rows = [(at, body) for at, body in of["body/posture"]]
            space = rows if want in ("left", "up", "down", "straight", "taller") else light
            end = until if until < math.inf else since + 60_000
            done, told = so(want, last(space, since), last(space, end), [body for at, body in rows if since <= at < end] if space is rows else [])
        if not its:  # the head turns to whoever calls too, and that's no answer to "look left"
            done = False
        if done is None:
            open_.append(told)
        elif not done:
            wrong.append("not done")
        if len(own) > 1:
            wrong.append(f"{len(own)} times")
        if others:
            wrong.append("besides: " + ", ".join(one["what"] for one in others))
        begins = min((one["began"] for one in its), default=None)
        late = None if None in (begins, first_word) else begins - first_word
        if late is not None and late > LATE:
            wrong.append(f"{late / 1000:.1f} s behind its first word")
        if not decided:
            wrong = ["no answer to it"]
        said = any(body.get("said") for body in decided.values())
        out.append({"id": case["id"], "want": want, "mind": [f"{verb}{'.' + setting if setting else ''}{' (back)' if back else ''}" for _, verb, setting, back in asked],
                    "acts": [f"{one['what']}{' in its words' if one['marked'] else ' (a step of it)' if one['step'] else ''}: {'not begun' if not one['began'] else one['ended'] or 'begun'}{', ' + one['why'] if one['why'] else ''}" for one in acts.values()],
                    "told": told, "late": late, "right": "no" if wrong else "?" if open_ else "yes", "why": "; ".join(wrong or open_) + ("; said something" if "not done" in wrong and said else ""), "asked": bool(asked)})
    return out


def report(found, out=print):
    out("| request | wants | the mind asked | what came of it | seen from outside | begins, against its first word | right | |\n|---|---|---|---|---|---:|---|---|")
    for one in found:
        out(f"| {one['id']} | {one['want']} | {', '.join(one['mind']) or 'nothing'} | {'; '.join(one['acts']) or 'nothing'} | {one['told']} | {'' if one['late'] is None else format(one['late'] / 1000, '+.1f') + ' s'} | {one['right']} | {one['why']} |")
    count = collections.Counter(one["right"] for one in found)
    out(f"\nthe right one, once, done and in time: {count['yes']} of {len(found)}; not to be judged {count['?']}; the mind asked for nothing in {sum(not one['asked'] for one in found)}")


def test():
    at = [1_000_000 + n * 30_000 for n in range(13)]
    cases = [{"id": f"asks-{n + 1:02}", "said": [{"from": at[n], "to": at[n] + 1_500}]} for n in range(12)]
    posture = lambda share=60, yaw=0, pitch=0: {"stand": "standing", "share": share, "aim": {"yaw_rad": math.radians(yaw), "pitch_rad": math.radians(pitch)}, "moving": False, "at_us": 1}
    shows = lambda on=True, colour="white", level=4: {"self": {"light": {"on": on, "colour": colour, "level": level, "whose": "person", "drawn": True}}}

    def day(change=None):
        rows, state = [(at[0] - 9_000, "body/posture", posture()), (at[0] - 9_000, "world/state", shows())], {}
        acts = [("skills", "run", "pose", "run.pose", "skill", posture(100)), ("body", "move", "look_left", "move.look_left", "move", posture(100, 30)), ("light", "light", "warm", "light.warm", "light", shows(True, "warm")), ("body", "move", "nod", "move.nod", "move", None),
                ("body", "move", "aim_up", "move.aim_up", "move", posture(100, 30, 20)), ("light", "light", "dim", "light.warm", "light", shows(True, "warm", 2)), ("body", "move", "headshake", "move.headshake", "move", None), ("light", "light", "blue", "light.blue", "light", shows(True, "blue", 2)),
                ("body", "move", "look_down", "move.look_down", "move", posture(100, 30, -20)), ("light", "light", "off", "light.off", "light", shows(False, "blue", 2)), ("light", "light", "on", "light.blue", "light", shows(True, "blue", 2)), ("body", "move", "aim_user", "move.aim_user", "move", posture(100, 2, 0))]
        for n, (actor, verb, setting, what, kind, then) in enumerate(acts):
            t, d = at[n] + 3_000, f"d-l{n}"
            rows += [(t, "mind/decision", {"id": d, "cause": "line", "cause_id": f"l{n}", "said": True, "acts": [{"actor": actor, "verb": verb, "setting": setting}]}),
                     (t + 100, "act/progress", {"id": f"{d}-s1", "status": "started", "kind": "speech", "what": "say", "cause": d}),
                     (t + 500, "act/progress", {"id": f"{d}-0", "status": "started", "kind": kind, "what": what, "asked_by": f"l{n}"}),
                     (t + 3_000, "act/progress", {"id": f"{d}-0", "status": "done", "kind": kind, "what": what, "asked_by": f"l{n}"})]
            if then:
                rows.append((t + 2_500, "body/posture" if "aim" in then else "world/state", then))
        rows = change(rows) if change else rows
        return judge(cases, sorted(rows, key=lambda row: row[0]))

    marks = lambda found: "".join({"yes": "y", "no": "n", "?": "?"}[one["right"]] for one in found)
    assert marks(day()) == "y" * 12, [(one["id"], one["right"], one["why"], one["told"]) for one in day()]
    nod = lambda rows, **new: rows + [(at[3] + 9_000, "act/progress", {"id": "d-l3-9", "status": "started", "kind": "move", "what": "move.nod", "asked_by": "l3", **new})]
    assert day(nod)[3]["why"] == "2 times"
    assert day(lambda rows: [row for row in rows if not (row[1] == "act/progress" and row[2]["id"] == "d-l1-0")])[1]["why"] == "not done; said something"
    assert day(lambda rows: [row if row[2].get("what") != "move.look_left" else (*row[:2], {**row[2], "what": "move.turn"}) for row in rows])[1]["right"] == "yes"
    assert day(lambda rows: nod(rows, cause="run-1"))[3]["right"] == day(lambda rows: nod(rows, what="move.bob", cause="run-1"))[3]["right"] == "yes"
    assert day(lambda rows: nod(rows, what="move.bob"))[3]["why"] == "besides: move.bob"
    assert day(lambda rows: nod(rows, what="move.bob", id="d-l3-m1"))[3]["right"] == "yes"
    assert "not done; said something" == day(lambda rows: [row if not (row[1] == "body/posture" and row[0] == at[1] + 5_500) else (row[0], row[1], posture(100)) for row in rows])[1]["why"]
    assert day(lambda rows: [row if not (row[1] == "act/progress" and row[2]["id"] == "d-l3-0") else (row[0] + 4_000, *row[1:]) for row in rows])[3]["why"] == "4.4 s behind its first word"
    assert day(lambda rows: [row for row in rows if not (row[1] == "mind/decision" and row[2]["id"] == "d-l3")])[3]["why"] == "no answer to it"
    assert day(lambda rows: rows + [(at[1] - 5_000, "body/posture", posture(100, 0)), (at[0] - 8_000, "body/posture", posture(100))])[0]["right"] == "?"
    assert day(lambda rows: [row for row in rows if not (row[1] == "act/progress" and row[2]["id"] == "d-l3-0" and row[2]["status"] == "done")])[3]["right"] == "?"
    stopped = judge([{"id": "in-a-dance-01", "said": [{"from": 1_000, "to": 1_100}, {"from": 13_000, "to": 13_100}]}], [(3_000, "mind/decision", {"id": "d", "cause": "line", "cause_id": "l", "said": False, "acts": [{"actor": "body", "verb": "move", "setting": "dance_long"}]}),
                    (3_100, "act/progress", {"id": "d-0", "status": "started", "kind": "move", "what": "move.dance_long", "asked_by": "l"}), (13_200, "act/progress", {"id": "d-0", "status": "stopped", "kind": "move", "what": "move.dance_long", "asked_by": "l"})])
    assert stopped[0]["right"] == "yes", stopped
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", nargs="?"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    changed.WANTED = TOPICS
    cases, bus = cases_of(given.run), sorted(why_it_took_them.rows([given.run]), key=lambda row: row[0])
    missing = [topic for topic in TOPICS if not any(name == topic for _, name, _ in bus)]
    if missing:
        sys.exit(f"Not in this record, so nothing is counted: {', '.join(missing)}")
    report(judge(cases, bus))


if __name__ == "__main__":
    main()
