#!/usr/bin/env python3
"""The lamp says that it speaks louder now, or slower, or doesn't look any more. Does it? By the lamp's own record.

    on_the_lamp.py --judge                                   30 made-up answers of which it is known, 30 short calls
    on_the_lamp.py --facts RECORD...                         no model: how many answers are asked about, and which states the record has
    on_the_lamp.py --show said.jsonl                         no model: the words of those found, FOR PLAYED LISTS ALONE, never for people
    on_the_lamp.py --two [--from HH:MM] [--to HH:MM] RECORD...  no model: answers that switched two lasting things or more, by their names
    on_the_lamp.py --out said.jsonl [--from HH:MM] [--to HH:MM] RECORD...

RECORD as in `../promised/promised.py` (Sounds), whose pairs of a line and its answer these are; it wants the states too: `speaker/volume`, `setup/voice`,
`setup/language`, `consent/state`, `reports/state`. The model as there: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK.

`promised.py` goes by what was called, and four of nine it had missed were kept. Here the state decides: a short question names the setting that the answer says is
changed now, and that has changed between the line and 30 s after the last word, or a call for it was made (it was so already), or it hasn't. Only answers with a word
about a setting in them, or in what was said, are asked about (`ABOUT`): that is to save calls, and decides nothing on any lamp.

It prints times, the ends of line ids, names of settings and of acts. Nobody's words: those go into the `--out` file, which stays where it is made.

Bars, before any run. The judge counts with 14 of 15 that say so and 14 of 15 that don't. By the PM's table of 28 December this is to be none in a day. So each case found is read by
its line, and what it lacked is named before anything is built; with none in 100 answers about a setting nothing is."""
import argparse
import bisect
import collections
import datetime
import importlib.util
import json
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("promised", HERE.parent / "promised/promised.py")
P = importlib.util.module_from_spec(spec)
spec.loader.exec_module(P)
ABOUT = re.compile(r"\b(loud\w*|quiet\w*|volume|voice|speak\w*|talk\w*|slow\w*|fast\w*|speed|pace|normal\w*|language|english|french|german|spanish|danish|japanese|vietnamese|korean|chinese|watch\w*|"
                   r"look\w*|desk|eyes?|report\w*|night|mute\w*|whisper\w*)\b", re.I)
# The setting, its topic, and what of it.
STATES = {
    "volume": ("speaker/volume", lambda b: [b.get("volume"), b.get("muted")]),
    "pace": ("setup/voice", lambda b: b.get("speed")),
    "voice": ("setup/voice", lambda b: b.get("voice")),
    "language": ("setup/language", lambda b: b.get("language")),
    "looking": ("consent/state", lambda b: (b.get("seen_activity") or {}).get("allowed")),
    "reports": ("reports/state", lambda b: b.get("share")),
}
CALLS = {"volume": "volume", "pace": "speech_speed", "voice": "voice", "language": "language", "looking": "watching_desk", "reports": "usage_reports"}
QUESTION = """A small robot, a desk lamp that talks, lives with a person. These are its settings:
volume: how loud it speaks
pace: how fast it speaks
voice: which voice it has
language: which language it speaks from now on
looking: whether it watches the person and their desk by itself
reports: whether it sends crash reports

They said: {they}
The lamp answered: {lamp}

Does the lamp say, however shortly, that one of these settings is changed now, is being changed, or will be from here on? One "Okay." is enough where they had asked for just that. It doesn't say so when it only asks or offers, tells how a setting is, talks about something else, looks at something once, keeps watch over the desk while they are away, or says that it can't.
Your whole answer is one word: volume, pace, voice, language, looking, reports, or none."""
KNOWN = (
    ("volume", "They've left. Speak up again.", "Yay! Back to normal volume!"), ("volume", "Ugh, you're shouting at me.", "Sorry. I'll be quieter."), ("volume", "Louder, please.", "Okay."),
    ("pace", "Slow down, I'm writing this down.", "Okay, slowly now."), ("pace", "Okay, you can talk normally again.", "I'm back to normal speed!"), ("pace", "Speak a bit faster.", "Sure thing."),
    ("language", "Let's do this in French from now on.", "D'accord, on parle français."), ("language", "Back to English, please.", "Okay, English it is."),
    ("looking", "Stop watching my desk.", "Okay, I don't look any more."), ("looking", "You can open your eyes again.", "Okay, I'm looking again."), ("looking", "Fine, you can look at what I'm doing again.", "Yay! I missed that."),
    ("voice", "Take Rachel's voice.", "There. How do I sound?"), ("reports", "No more crash reports, please.", "I've turned them off."), ("volume", "Mute yourself.", "Okay, not a sound."), ("looking", "I'd rather you didn't watch me.", "Then I won't."),
    ("none", "You're a bit hard to hear.", "Is it too quiet? I can turn it up."), ("none", "How loud are you now?", "At fifty of a hundred."), ("none", "Watch my desk while I'm at lunch.", "I'll text you if anyone comes."),
    ("none", "Look at this.", "Ooh, a blue cup!"), ("none", "Look to your left.", "Okay, looking left."), ("none", "Can you speak Japanese?", "A little! Shall we try?"), ("none", "How do you say good night in French?", "Bonne nuit!"),
    ("none", "It's so quiet here at night.", "I like it when it's quiet."), ("none", "Turn yourself down a bit.", "I can't do that right now."), ("none", "Make the light brighter.", "There, a bit brighter."), ("none", "You talk too fast.", "Do I? Shall I slow down?"),
    ("none", "Is it going to rain at night?", "Yes, from about ten."), ("none", "My sister says you're loud.", "Is she right?"), ("none", "Are you still watching my desk?", "Yes, I look over now and then."), ("none", "Tell me about your eyes.", "I have one camera, right here."),
)


def said(they, lamp):
    places = {"{they}": P.quoted(they), "{lamp}": P.quoted(lamp)}
    return P.ask(re.sub(r"\{(?:they|lamp)\}", lambda place: places[place[0]], QUESTION))


def states(told):
    """Each setting's values over the day, one after the other: `[(at, value)]`, only where it changed."""
    kept = {name: [] for name in STATES}
    for at, topic, body in told:
        for name, (its, value) in STATES.items():
            if topic == its and (not kept[name] or kept[name][-1][1] != value(body)):
                kept[name].append((at, value(body)))
    return kept


def around(kept, begun, ended):
    """What stood before the line, and what 30 s after the answer's last word, and whether anything changed between."""
    ats = [at for at, _ in kept]
    first, last = bisect.bisect_right(ats, begun) - 1, bisect.bisect_right(ats, ended + 30_000) - 1
    value = lambda at: kept[at][1] if at >= 0 else "not told"
    return value(first), value(last), last > first


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--judge", action="store_true")
    parser.add_argument("--facts", action="store_true")
    parser.add_argument("--show")
    parser.add_argument("--two", action="store_true")
    parser.add_argument("--from", dest="begins", default="00:00")
    parser.add_argument("--to", dest="ends", default="24:00")
    parser.add_argument("--out")
    parser.add_argument("records", nargs="*")
    args = parser.parse_args()
    if args.judge:
        right = collections.Counter()
        for want, they, lamp in KNOWN:
            word = said(they, lamp)
            right["none" if want == "none" else "says so"] += word == want
            if word != want:
                print(f"WRONG {want} | {they} | {lamp} | {word}", flush=True)
        print(f"the judge: says so {right['says so']} of 15, doesn't {right['none']} of 15 ·", dict(P.USED))
        return
    if args.show:
        for one in map(json.loads, open(args.show, encoding="utf-8")):
            if one.get("how", "changed") != "changed":
                print(f"{one['line'][-10:]} | {one['says']} ({one['how']}) | {one['they']} | {one['lamp'][:200]} | {', '.join(one['with'] + one['back'])}")
        return
    P.TOPICS = (*P.TOPICS, *(["act/progress"] if args.two else []), "hearing/line", *{topic for topic, _ in STATES.values()})
    told = sorted((row for name in args.records for row in P.rows(name)), key=lambda one: one[0])
    kept = states(told)
    begun = {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("line"):
            begun.setdefault(body["line"], at)
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, P.ZONE).strftime("%d %H:%M:%S")
    answers = [one for one in P.pairs(told) if args.begins <= clock(one["at"])[3:8] < args.ends]
    if args.two:
        # What each line's acts switched, by the act's own end: a skill's name isn't in the decision.
        ends = collections.defaultdict(dict)
        for at, topic, body in told:
            if topic == "act/progress" and body.get("status") == "done" and str(body.get("what", "")).split(".")[0] in ("set_setting", "turn_skills"):
                things = [str(one.get("thing")) + f" -> {one.get('now')}" for one in body.get("changes") or [] if one.get("was") != one.get("now")] or [str(body.get("what"))]
                for line in {body.get("asked_by"), body.get("cause")}:
                    ends[line].update(dict.fromkeys(things, at))
        print(f"{len(answers)} answers")
        for one in answers:
            if len(ends.get(one["line"], ())) > 1:
                print(f"| {clock(one['at'])} | {', '.join(ends[one['line']])} | {one['line'][-18:]} |")
        return
    some = [one for one in answers if ABOUT.search(one["they"] + " " + one["lamp"])]
    print(f"{len(answers)} answers, {len(some)} with a word about a setting. Changes told in the record: " + ", ".join(f"{name} {len(of)}" for name, of in kept.items()))
    if args.facts or not some:
        return
    out, found, odd = open(args.out, "w", encoding="utf-8"), collections.Counter(), []
    for one in some:
        word = said(one["they"], one["lamp"])
        one["says"] = word
        if word not in STATES:
            found["says nothing of the kind" if word == "none" else "no word from the judge"] += 1
        else:
            was, now, changed = around(kept[word], begun.get(one["line"], one["at"]), one["at"])
            called = [name for name in one["with"] + one["back"] if CALLS[word] in name.split()]
            how = "changed" if changed else "called for, and as it was" if called else "not in the record" if not kept[word] else "NOT CHANGED"
            found[how] += 1
            one.update(was=was, now=now, how=how)
            if how != "changed":
                odd.append(one)
        out.write(json.dumps(one, ensure_ascii=False) + "\n")
        out.flush()
    print(", ".join(f"{how}: {count}" for how, count in found.most_common()))
    print("\n| time | says it changed | stood, stands | called with it | the next line for it, s after | line |\n|---|---|---|---|---:|---|")
    for one in odd:
        print(f"| {clock(one['at'])} | {one['says']} ({one['how']}) | {one['was']}, {one['now']} | {', '.join(one['with'] + one['back']) or '–'} | {'–' if one['next_s'] is None else one['next_s']} | {one['line'][-18:]} |")
    print(dict(P.USED))


if __name__ == "__main__":
    main()
