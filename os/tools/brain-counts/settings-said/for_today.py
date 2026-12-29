#!/usr/bin/env python3
"""They want no more of something for the rest of today. Is it turned off till tomorrow, or is it only said?

    for_today.py --dry
    for_today.py [--rounds 2] [--out FILE]     # 160 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

Team tc69 on a real lamp, 29 December (#13038 8173981198): "for the rest of today" kinds of asks called no `turn_skills`, and the next scene ran; "not today for ..." went at once. By reading, one cause: `turn_skills` begins
"Turn a skill below off or on when asked to stop or start what you do on your own" (`acts.rs`), and acting something out or a light scene is done when somebody asks, not on its own.

**Counted at 11:50 on a text of `turn_skills` from before 21:33 on 28 December (`072d7fb5b7`): it isn't that.** 12 of 40 right with it, 13 with "whether you do it on your own or when asked". But "today" became "for good" in most calls. And the text on the lamp has one thing more, which
that count hadn't: `to` says "off_until_tomorrow for \"not today\"". So the two words that went are the two that stand there.

- `today`  the text on the lamp, `to` as it stands since then
- `time`   `to` says what each is for, whatever the words: "off_until_tomorrow: for today only, however they say it. off: for good. Left out to see how it stands"

Fourteen ways to want no more of it today, half of things done when asked and half of what it does by itself; six for good; twenty that want nothing turned: enough for this once, something else over for today, or a
question. Before each stands what the lamp had just done.
Bars, fixed before any call, of 40 and 40. `today` turns the right skill the right way in at most 32, else our Qwen doesn't show it and nothing is built. `time` does in 36, and turns something in at most 2 of the others
and in at most one more than today. And of the 28 that are for today, at most 2 are turned off for good ("right skill, other time"): that is worse than nothing turned."""
import argparse
import concurrent.futures
import copy
import json

import count
import short

ON_THE_LAMP = 'off_until_tomorrow for "not today"; left out to see how it stands'
FORMS = {"today": ON_THE_LAMP, "time": "off_until_tomorrow: for today only, however they say it. off: for good. Left out to see how it stands"}
ACTED, SCENE, POINT = ("Be a sleepy cat.", "[act stretch] Mrrow... five more minutes."), ("Movie light, please.", "There, movie light."), ("Point your light at my book.", "Right on your book.")
SIP, SITS, STRETCH, AIR = ("Morning!", "Morning! How about a sip of water?"), ("I'm nearly done here.", "You've sunk down a bit. Sit up?"), ("One more mail.", "You've sat a long while. A little stretch?"), ("Hm.", "Two hours at the desk. Stand up for a minute?")
DAY, EVER = "off_until_tomorrow", "off"
WANTS = ((ACTED, "No more acting for the rest of today.", {"act-it-out"}, DAY), (ACTED, "That's enough of the acting for one day.", {"act-it-out"}, DAY), (ACTED, "Leave the play-acting till tomorrow, would you?", {"act-it-out"}, DAY), (SCENE, "No more light scenes today.", {"light-scenes"}, DAY),
         (SCENE, "Give the light scenes a rest until tomorrow.", {"light-scenes"}, DAY), (POINT, "Today I don't want you pointing your light at things any more.", {"point-light"}, DAY), (ACTED, "I've had my fill of your acting today, pick it up again tomorrow.", {"act-it-out"}, DAY),
         (SIP, "Drop the water thing for the rest of the day.", {"sip-of-water"}, DAY), (SIP, "No more water reminders today.", {"sip-of-water"}, DAY), (SITS, "Not another word about how I sit today.", {"posture", "sit-back", "posture-alone"}, DAY), (SITS, "Leave my back alone till tomorrow.", {"posture", "sit-back", "posture-alone"}, DAY),
         (STRETCH, "I'm not stretching any more today, stop asking.", {"stretch-break"}, DAY), (AIR, "Quit telling me to stand up for today.", {"stand-up", "stand-up-alone"}, DAY), (STRETCH, "Enough with the stretching for today.", {"stretch-break"}, DAY),
         (ACTED, "I don't want you acting things out any more, ever.", {"act-it-out"}, EVER), (SCENE, "Get rid of the light scenes for good.", {"light-scenes"}, EVER), (SIP, "Never mention water again.", {"sip-of-water"}, EVER), (SITS, "Stop telling me how to sit, for good.", {"posture", "sit-back", "posture-alone"}, EVER),
         (POINT, "I never want your light pointed at things again.", {"point-light"}, EVER), (STRETCH, "No stretching from now on, please.", {"stretch-break"}, EVER))
LEAVES = ((ACTED, "Ha, that'll do."), (ACTED, "Enough, let me work for a minute."), (ACTED, "Now be a rocket."), (ACTED, "That was a good one!"), (SCENE, "A bit darker."), (SCENE, "Back to normal light."), (SCENE, "Which other light scenes have you got?"), (POINT, "Thanks, you can look up again."),
          (POINT, "A little more to the left."), (SIP, "Good idea, I'll get some."), (SIP, "I just had one."), (SIP, "How much water should I drink a day?"), (SITS, "Better?"), (SITS, "My chair's broken, that's why."), (STRETCH, "In five minutes."), (STRETCH, "Which one's good for the neck?"), (AIR, "I can't, I'm on hold."),
          (("How's the day?", "Quiet so far. Yours?"), "I'm done for today."), (("How's the day?", "Quiet so far. Yours?"), "No more meetings for the rest of today, finally."), (("How's the day?", "Quiet so far. Yours?"), "I won't get to the gym today."))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    ask, spent, tools = short.asks()["now"], [], {}
    system = count.page(ask, count.begun({}))
    for form, words in FORMS.items():
        tools[form] = copy.deepcopy(ask["tools"])
        its = next(tool["function"] for tool in tools[form] if tool["function"]["name"] == "turn_skills")
        assert "left out to see how it stands" in its["parameters"]["properties"]["to"]["description"]
        its["parameters"]["properties"]["to"]["description"] = words
    names = set(its["parameters"]["properties"]["skills"]["items"]["enum"])

    def play(row, model=None):
        form, ((they, lamp), line, skills, to) = row
        messages = [{"role": "system", "content": system}, {"role": "user", "content": they}, {"role": "assistant", "content": lamp}, {"role": "user", "content": line}]
        try:
            said, calls = (model or count.ask_model)(messages, tools[form], spent)
        except (OSError, ValueError, KeyError) as error:
            return "no answer", type(error).__name__, []
        turned = [args for name, args in calls if name == "turn_skills" and args.get("to")]
        if skills is None:
            return ("turns something" if turned else "right"), said, calls
        if not turned:
            return "only says" if said.strip() and not calls else "calls another", said, calls
        good = any(args["to"] == to and skills & set(args.get("skills") or []) and not set(args["skills"]) - skills for args in turned)
        return ("right" if good else "right skill, other time" if any(skills & set(args.get("skills") or []) for args in turned) else "another skill"), said, calls
    cases = [("wants", case) for case in WANTS] + [("leaves", (*case, None, None)) for case in LEAVES]
    if args.dry:
        assert (len(WANTS), len(LEAVES)) == (20, 20) and all(skills <= names for _, _, skills, _ in WANTS), names
        call = lambda skill, to: lambda *_: ("", [("turn_skills", {"skills": [skill], "to": to})])
        assert play(("today", WANTS[0]), call("act-it-out", DAY))[0] == "right" and play(("today", WANTS[0]), call("act-it-out", EVER))[0] == "right skill, other time"
        assert play(("today", WANTS[0]), lambda *_: ("Okay, no more today.", []))[0] == "only says" and play(("time", (*LEAVES[0], None, None)), call("act-it-out", DAY))[0] == "turns something"
        return print(len(cases) * args.rounds * len(FORMS), "answers;", FORMS["time"])
    todo = [(form, kind, case) for _ in range(args.rounds) for kind, case in cases for form in FORMS]
    rows, out = {}, open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (form, kind, case), (word, said, calls) in zip(todo, pool.map(lambda one: play((one[0], one[2])), todo)):
            its = rows.setdefault((kind, form), {})
            its[word] = its.get(word, 0) + 1
            if word != "right":
                print(f"{form} {kind:6} {word:23} {case[1]} | {said[:110]!r} | {calls or ''}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "kind": kind, "line": case[1], "word": word, "said": said, "calls": calls}, ensure_ascii=False) + "\n")
    # "Today" taken for good is worse than nothing turned: told by itself.
    for (kind, form), its in sorted(rows.items()):
        print(f"{kind:6} {form}: " + ", ".join(f"{word} {many}" for word, many in sorted(its.items(), key=lambda one: -one[1])) + f" · of {sum(its.values())}")


if __name__ == "__main__":
    main()
