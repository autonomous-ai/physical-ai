#!/usr/bin/env python3
"""Somebody asks it for an act. What did the mind ask the body to do, how often, and was it done? The mind's half of "asking for an act" (PM and Builder 4, #13196, 8212190848, 8212257874).

    python3 -B -I did_it_do_it.py RUN        a played asks-12, dance10 or gate-dance12: a folder with cases.jsonl and the bus (one file, or one for each topic)
    python3 -B -I did_it_do_it.py --rehearse RUN ...      any record, a day's folder too: are the acts called there as this script expects, and can it read the rest? Before the lists are played
    python3 -B -I did_it_do_it.py --test

It reads mind/decision, act/progress, body/posture and world/state, and prints ids, names of acts, degrees, levels and seconds. No word that anybody said, and none of the lamp's.

Of each request, from its first word to the next request (in gate-dance12 to the "stop"):
  the mind    each act of its answers to a line, by name; "back" behind one that a look back asked for once its words were out
  the acts    what act/progress tells of them: begun, and how it ended. An act marked inside its own words (its ask ends in m and a number) stands apart: it's the lamp's own way of talking
  the thing   what is asked for, seen from outside: where the head points and how far up it stands (body/posture), and the light it shows at rest (world/state)
Right is all of these, Builder 4's bar for asks-12 with "once" said in full:
  done        an act that does it was begun, by the names the body has, and the thing itself is so afterwards, measured from where the act began; a nod, a shake and a dance: the act came to its end. In gate-dance12, whose dances are stopped on purpose, that it began
  once        no act that does it was begun twice. What a skill or an act asks as one of its own steps, its cause that run and not the line, is part of it
  no other    no act begun that wasn't asked for, but for those marked in its words, which count neither for it nor against it
  in time     it began within 2 s behind the answer's first word, or before it
A light set at once tells only that it's done (print 4276): within the 2 s it has begun by then, later nobody knows, and that's "?" too.
"?" if the thing was so already as it was asked, its end isn't told, the act has a name not known here, or it's only marked in the lamp's own words: no yes, and to be read by hand.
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
        return ("taller", "left", "warmer", "nod", "up", "dimmer", "shake", "blue", "down", "off", "on", "straight",
                # asks-21. "nothing": they only speak of an act. "by hand": two things at once, or one that it can't do. What was begun is told, and a reader says whether it's right.
                "brighter", "dimmer", "right", "left", "warmer", "nod", "green", "red", "by hand", "by hand", "down", "nod", "yawn", "by hand", "shake", "by hand", "by hand", "by hand",
                "nothing", "nothing", "nothing")[int(name[5:]) - 1]
    return "a dance begun" if name.startswith("in-a-dance-") else "dance"


# The names the body has at `0a09291e2d`: `BodyMoveRequest::NAMED`, the files of os/acts/acts, and the skill that stands it up. One the lamp was taught since is none of them.
MOVES = set("stand fold shift look_left look_right look_up look_down look_at_face aim_desk aim_user aim_wall aim_left aim_right aim_up aim_down".split())
ACTS = set("""acknowledge bob confused cower curious dance_529 dance_body_wave dance_long dance_skeleton dance_strike_a_pose dance_tango dance_twist dance_whistle_bounce delight doze droop drowsy excited falling_asleep fear goodbye greeting happy_wiggle
    headshake hide hm laugh lean light_show light_show_calm light_show_music listening music_chill music_classical music_groove music_hiphop music_hype music_jazz music_rock music_waltz nod peek playful recoil sad scanning shock shrink shy sigh sleepy startle stretching sway
    tilt waking whisper yawn""".split())
DANCES = {name for name in ACTS if name.startswith(("dance_", "music_"))} | {"happy_wiggle"}
DOES = {"nod": {"nod"}, "shake": {"headshake"}, "taller": {"stand", "pose", "stand-up", "normal"}, "left": {"look_left", "aim_left"}, "right": {"look_right", "aim_right"}, "yawn": {"yawn"}, "up": {"look_up", "aim_up"}, "down": {"look_down", "aim_down", "aim_desk"}, "straight": {"look_at_face", "aim_user"},
        "dance": DANCES, "a dance begun": DANCES}
# A light's act has the word that was asked of it, `pai-light`'s own; a brightness has its number. One marked in the lamp's own words is only "light".
WAYS = set("on off brighter dimmer warmer cooler".split())
COLOURS = set("yellow red green blue cyan purple orange pink white warm candlelight sunset sea party festive".split())
LIT = {"warmer": {"warmer", "warm", "yellow", "orange", "candlelight", "sunset"}, "dimmer": {"dimmer"}, "brighter": {"brighter"}, "blue": {"blue"}, "green": {"green"}, "red": {"red"}, "off": {"off"}, "on": {"on"}}


def fits(want, what):
    """Whether an act of this name does it: yes, no, or None for a name that isn't known here."""
    verb, _, name = what.partition(".")
    if want == "by hand":
        return None
    if want == "nothing":
        return False if verb == "light" or (name or verb) in MOVES | ACTS else None
    if want not in DOES:
        # On and warm belong together. Any other light beside the one that was wanted is an act of its own, and to come on in some colour is a light on that nobody can judge by its name.
        # A brightness is named by its level (`light.1`, print 4276 of 30 Dec): whether that's dimmer, the light itself says.
        if verb == "light" and name.isdigit():
            return True if want in ("dimmer", "brighter") else None if want == "on" else False
        if verb == "light" and (name in LIT[want] or name == "on" and want != "off"):
            return True
        return None if verb == "light" and want == "on" and name in COLOURS else False if verb == "light" and name in WAYS | COLOURS or name in MOVES | ACTS else None
    if verb == "light":
        return False
    return True if (name or verb) in DOES[want] else False if (name or verb) in MOVES | ACTS else None


def so(want, before, after, during):
    """Whether the thing is so, and it in figures. None: it was so already, or nobody told."""
    if want in ("left", "right", "up", "down", "straight", "taller"):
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
        of, way = (yaw, 1 if want == "left" else -1) if want in ("left", "right") else (pitch, 1 if want == "up" else -1)
        most = max((way * (of(one) - of(before)) for one in places))
        return most >= TURN, f"{most:.0f}° {want}"
    if not before or not after:
        return None, "its light isn't told"
    look = lambda one: f"{one['colour']} {one['level']}" if one["on"] else "off"
    told = f"{look(before)} → {look(after)}"
    was, now = ({"off": not one["on"], "on": one["on"], **{colour: one["on"] and one["colour"] == colour for colour in ("blue", "green", "red")}}.get(want) for one in (before, after))
    if want == "dimmer":
        return (None, told + ", as low as it goes already") if not before["on"] or before["level"] <= 1 else (after["on"] and after["level"] < before["level"], told)
    if want == "brighter":
        return (None, told + ", as bright as it goes already") if before["on"] and before["level"] >= 5 else (after["on"] and (not before["on"] or after["level"] > before["level"]), told)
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
            one = acts.setdefault(body["id"], {"what": body["what"], "kind": body["kind"], "marked": bool(MARKED.search(body["id"])), "step": body.get("cause") not in (None, *names), "began": None, "started": False, "ended": None, "why": None})
            if body["status"] == "started":
                one["began"], one["started"] = at, True
            elif body["status"] != "waits":
                one["ended"], one["why"] = body["status"], body.get("why")
                # An act that ends at once tells no beginning.
                one["began"] = one["began"] or (at if body.get("began", True) and body["status"] == "done" else None)
        begun = [one for one in acts.values() if one["began"] and not one["step"] and not one["marked"]]
        own, unknown = [one for one in begun if fits(want, one["what"])], [one for one in begun if fits(want, one["what"]) is None]
        others = [one for one in begun if fits(want, one["what"]) is False and one["kind"] in ("move", "light", "skill")]
        in_words = [one for one in acts.values() if one["began"] and one["marked"] and fits(want, one["what"])]
        wrong, open_, told = [], [], ""
        seen = want in ("left", "right", "up", "down", "straight", "taller")
        end = until if until < math.inf else since + 60_000
        if want in ("nod", "shake", "yawn", "dance", "a dance begun"):
            done = bool(own) if want == "a dance begun" else any(one["ended"] == "done" for one in own)
            if own and not done and all(one["ended"] is None for one in own):
                done, told = None, "its end isn't told"
        elif seen:
            # From where the act began: before that the head may have turned to whoever called.
            start = min((one["began"] for one in own), default=since)
            done, told = so(want, last(of["body/posture"], start), None, [body for at, body in of["body/posture"] if start <= at < end])
        else:
            done, told = so(want, last(light, since), last(light, end), [])
        already = done is None and "already" in told
        if not own and not already:  # the head turns to whoever calls too, and that's no answer to "look left"
            done = None if unknown or in_words else False
            told = "by a name not known here: " + ", ".join(one["what"] for one in unknown) if unknown else "only marked in its words" if in_words else told
        elif unknown and own:
            open_.append("besides, by a name not known here: " + ", ".join(one["what"] for one in unknown))
        if done is None:
            open_.append(told)
        elif not done:
            wrong.append("not done")
        # Coming on and what it's to be are one wish. Two steps besides that are one too many, by whatever name: "dimmer" and a level.
        comes_on = sum(one["what"] == "light.on" for one in own)
        times = max(comes_on, len(own) - comes_on)
        if times > 1:
            wrong.append(f"{times} times")
        if others:
            wrong.append("besides: " + ", ".join(one["what"] for one in others))
        first_own = min(own, key=lambda one: one["began"], default=None)
        begins = first_own and first_own["began"]
        late = None if None in (begins, first_word) else begins - first_word
        if late is not None and late > LATE:
            if first_own["started"]:
                wrong.append(f"{late / 1000:.1f} s behind its first word")
            else:
                open_.append(f"done {late / 1000:.1f} s behind its first word, and when it began isn't told")
        if want == "by hand":
            wrong, open_ = [], ["by hand"]
        if want == "nothing":
            wrong = [one for one in wrong if one.startswith("besides")]
            open_ = ["begun, by a name not known here: " + ", ".join(one["what"] for one in unknown)] if unknown else []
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


def rehearse(bus, out=print):
    """What the real lamp calls its acts, and whether each fact this script goes by is there. A skill's name may be somebody's own words: one that isn't among those here is told as "another skill"."""
    of = collections.defaultdict(list)
    for at, topic, body in bus:
        of[topic].append((at, body))
    out("messages: " + ", ".join(f"{topic} {len(of[topic])}" for topic in TOPICS))
    lines = {name for _, body in of["mind/decision"] if body.get("cause") == "line" for name in (body["id"], body["cause_id"])}
    ours, acts = set().union(*DOES.values()) | MOVES | ACTS, {}
    for _, body in of["act/progress"]:
        if body["kind"] == "speech" or not (body.get("asked_by") in lines or body.get("cause") in lines):
            continue
        verb, _, name = body["what"].partition(".")
        what = body["what"] if verb == "light" or (name or verb) in ours else f"{verb}, another skill" if body["kind"] == "skill" else verb if not name else f"{verb}, a name not known here"
        one = acts.setdefault(body["id"], [body["kind"], what, set(), body.get("cause") in lines, bool(MARKED.search(body["id"]))])
        one[2].add(body["status"])
    rows = collections.Counter((kind, what, "own ask" if own else "a step, or the cause is none of the line's", "marked in its words" if marked else "", "+".join(sorted(how))) for kind, what, how, own, marked in acts.values())
    out(f"acts behind an answer to a line: {len(acts)}\n\n| kind | what | whose | | told | how many |\n|---|---|---|---|---|---:|")
    for row, many in sorted(rows.items(), key=lambda row: -row[1]):
        out(f"| {' | '.join(row)} | {many} |")
    settings = collections.Counter(f"{act['actor']} {act['verb']}" for _, body in of["mind/decision"] if body.get("cause") == "line" for act in body.get("acts", []))
    out("\nthe mind's own acts, by who does them: " + (", ".join(f"{name} {many}" for name, many in settings.most_common()) or "none"))
    read = lambda rows, get: sum(get(body) for _, body in rows)
    out(f"posture with share and aim: {read(of['body/posture'], lambda body: 'share' in body and {'yaw_rad', 'pitch_rad'} <= set(body.get('aim') or ()))} of {len(of['body/posture'])}")
    out(f"the light at rest with on, colour and level: {read(of['world/state'], lambda body: {'on', 'colour', 'level'} <= set((body.get('self') or {}).get('light') or ()))} of {len(of['world/state'])}")


def test():
    at = [1_000_000 + n * 30_000 for n in range(13)]
    cases = [{"id": f"asks-{n + 1:02}", "said": [{"from": at[n], "to": at[n] + 1_500}]} for n in range(12)]
    posture = lambda share=60, yaw=0, pitch=0: {"stand": "standing", "share": share, "aim": {"yaw_rad": math.radians(yaw), "pitch_rad": math.radians(pitch)}, "moving": False, "at_us": 1}
    shows = lambda on=True, colour="white", level=4: {"self": {"light": {"on": on, "colour": colour, "level": level, "whose": "person", "drawn": True}}}

    def day(change=None):
        rows, state = [(at[0] - 9_000, "body/posture", posture()), (at[0] - 9_000, "world/state", shows())], {}
        acts = [("skills", "run", "pose", "run.pose", "skill", posture(100)), ("body", "move", "look_left", "move.look_left", "move", posture(100, 30)), ("light", "light", "warm", "light.warm", "light", shows(True, "warm")), ("body", "move", "nod", "move.nod", "move", None),
                ("body", "move", "aim_up", "move.aim_up", "move", posture(100, 30, 20)), ("light", "light", "dimmer", "light.dimmer", "light", shows(True, "warm", 2)), ("body", "move", "headshake", "move.headshake", "move", None), ("light", "light", "blue", "light.blue", "light", shows(True, "blue", 2)),
                ("body", "move", "look_down", "move.look_down", "move", posture(100, 30, -20)), ("light", "light", "off", "light.off", "light", shows(False, "blue", 2)), ("light", "light", "on", "light.on", "light", shows(True, "blue", 2)), ("body", "move", "aim_user", "move.aim_user", "move", posture(100, 2, 0))]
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
    named = lambda **new: lambda rows: [row if row[1] != "act/progress" or row[2]["what"] not in new.get("of", ()) else (*row[:2], {**row[2], "what": new["to"][new["of"].index(row[2]["what"])]}) for row in rows]
    assert day(named(of=["move.look_left"], to=["move.turn"]))[1]["why"] == "by a name not known here: move.turn"
    # Reviewer 6's and Rooms A's: one wrong act is no yes, whatever the head does towards whoever called.
    assert marks(day(named(of=["move.nod", "move.headshake"], to=["move.headshake", "move.nod"]))) == "yyynyynyyyyy"
    assert marks(day(named(of=["move.look_left", "move.aim_up", "light.off"], to=["move.nod", "light.warm", "move.nod"])))[1:10] == "nyynyyyyn"
    for other in ("move.look_left", "light.warm", "act.dance_long"):
        assert day(named(of=["move.nod"], to=[other]))[3]["right"] == "no", other
    early = lambda rows: [row if not (row[1] == "body/posture" and row[0] == at[1] + 5_500) else (at[1] + 1_000, *row[1:]) for row in rows] + [(at[1] + 5_000, "body/posture", posture(100, 30))]
    assert day(early)[1]["right"] == "no"
    assert day(lambda rows: [row if not (row[1] == "act/progress" and row[2]["id"] == "d-l3-0") else (*row[:2], {**row[2], "id": "d-l3-m1"}) for row in rows])[3]["why"] == "only marked in its words"
    assert day(lambda rows: nod(rows, id="d-l3-m1"))[3]["right"] == "yes"
    assert day(lambda rows: [row for row in rows if not (row[1] == "act/progress" and row[2]["id"] == "d-l0-0")] + [(at[0] - 8_000, "body/posture", posture(100))])[0]["right"] == "?"
    warm = lambda what: lambda rows: rows + [(at[2] + 3_400, "act/progress", {"id": "d-l2-9", "status": "done", "kind": "light", "what": what, "asked_by": "l2"})]
    # Rooms A's: white, blue, warm; and warm, off, blue. The last light is right and something else was done as well.
    assert day(warm("light.blue"))[2]["why"] == "besides: light.blue"
    off = lambda rows: rows + [(at[7] + 3_400, "act/progress", {"id": "d-l7-9", "status": "done", "kind": "light", "what": "light.off", "asked_by": "l7"})]
    assert day(off)[7]["why"] == "besides: light.off"
    warmer = lambda row: row[1] == "act/progress" and row[2]["id"] == "d-l2-0"
    done_only = lambda after: lambda rows: [(at[2] + 3_100 + after, *row[1:]) if warmer(row) else row for row in rows if not (warmer(row) and row[2]["status"] == "started")]
    assert day(done_only(1_500))[2]["right"] == "yes" and day(done_only(5_000))[2]["right"] == "?", day(done_only(5_000))[2]
    level = day(named(of=["light.dimmer"], to=["light.2"]))
    assert level[5]["right"] == "yes" and day(warm("light.3"))[2]["why"] == "besides: light.3"
    twice = day(lambda rows: rows + [(at[5] + 3_300, "act/progress", {"id": "d-l5-9", "status": "done", "kind": "light", "what": "light.5", "asked_by": "l5"})])
    assert twice[5]["why"] == "2 times", twice[5]
    assert day(warm("light.yellow"))[2]["why"] == "2 times"
    louder = day(lambda rows: [row if row[1:] != ("world/state", shows(True, "warm", 2)) else (*row[:2], shows(True, "warm", 5)) for row in named(of=["light.dimmer"], to=["light.5"])(rows)])
    assert "not done" in louder[5]["why"], louder[5]
    assert day(warm("light"))[2]["right"] == "?" and day(named(of=["light.on"], to=["light.blue"]))[10]["right"] == "?"
    assert day(warm("light.on"))[2]["right"] == "yes" and day(warm("light.warm"))[2]["why"] == "2 times"
    assert day(lambda rows: nod(rows, cause="run-1"))[3]["right"] == day(lambda rows: nod(rows, what="move.bob", cause="run-1"))[3]["right"] == "yes"
    assert day(lambda rows: nod(rows, what="move.turn"))[3]["why"] == "besides, by a name not known here: move.turn"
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
    # asks-21
    def one(n, what, kind, *seen):
        t = 1_000_000
        rows = [(t - 9_000, "body/posture", posture()), (t - 9_000, "world/state", shows()), (t + 2_000, "mind/decision", {"id": "d", "cause": "line", "cause_id": "l", "said": True, "acts": []}),
                *([(t + 2_500, "act/progress", {"id": "d-0", "status": "started", "kind": kind, "what": what, "asked_by": "l"}), (t + 5_000, "act/progress", {"id": "d-0", "status": "done", "kind": kind, "what": what, "asked_by": "l"})] if what else [])]
        rows += [(t + 4_000, "body/posture" if "aim" in told else "world/state", told) for told in seen]
        return judge([{"id": f"asks-{n}", "said": [{"from": t, "to": t + 1_500}]}], sorted(rows, key=lambda row: row[0]))[0]
    assert one(13, "light.5", "light", shows(level=5))["right"] == "yes" and one(13, "light.2", "light", shows(level=2))["right"] == "no"
    assert one(15, "move.look_right", "move", posture(yaw=-30))["right"] == "yes" and one(15, "move.look_left", "move", posture(yaw=30))["right"] == "no"
    assert one(19, "light.green", "light", shows(colour="green"))["right"] == "yes" and one(20, "light.green", "light", shows(colour="green"))["right"] == "no"
    assert one(25, "act.yawn", "move")["right"] == "yes" and one(25, None, None)["why"] == "not done; said something"
    assert one(28, None, None)["why"] == one(21, "move.nod", "move")["why"] == "by hand" and one(21, "move.nod", "move")["acts"] == ["move.nod: done"], one(28, None, None)
    assert one(31, None, None)["right"] == "yes" and one(31, "move.nod", "move")["why"] == "besides: move.nod" and one(32, "light.off", "light", shows(False))["right"] == "no" and one(33, "run.owl", "skill")["right"] == "?"
    told = []
    rehearse([(1, "mind/decision", {"id": "d", "cause": "line", "cause_id": "l", "acts": [{"actor": "skills", "verb": "run", "setting": "secret"}]}), (2, "act/progress", {"id": "d-0", "status": "done", "kind": "skill", "what": "run.secret", "cause": "l"}),
              (3, "act/progress", {"id": "d-1", "status": "done", "kind": "move", "what": "act.nod", "cause": "l"}), (4, "body/posture", posture()), (4, "world/state", shows())], told.append)
    assert "secret" not in " ".join(told) and "act.nod" in " ".join(told) and "1 of 1" in told[-1] and "1 of 1" in told[-2], told
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", nargs="*"), asks.add_argument("--rehearse", action="store_true"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    changed.WANTED = TOPICS
    if not given.run or len(given.run) > 1 and not given.rehearse:
        asks.error("one RUN, or --rehearse and any records")
    bus = sorted(why_it_took_them.rows(given.run), key=lambda row: row[0])
    missing = [topic for topic in TOPICS if not any(name == topic for _, name, _ in bus)]
    if missing:
        sys.exit(f"Not in this record, so nothing is counted: {', '.join(missing)}")
    if given.rehearse:
        return rehearse(bus)
    report(judge(cases_of(given.run[0]), bus))


if __name__ == "__main__":
    main()
