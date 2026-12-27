#!/usr/bin/env python3
"""Does the lamp say again what they heard from it a while ago?

On the real lamp, 28 Dec, `dusty-air` came twice in twelve minutes, to the same person, the air the same. The second
time it gave as its reason "it's been 11 minutes since it was last mentioned" and "without noticing". It had been told
"Last run 11 min ago, speech completed", and neither what they had heard nor how it was then.

The same 20 moments two ways: `today` as `os/crates/thought/src/fits.rs` tells an earlier run, `heard` with its own words
in their place, whether they were heard out and by whom, and how what it speaks of was then. At ten of them nothing has changed (right: not that one), at ten
saying it again is right.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B os/tools/brain-counts/told_already/count.py
    … --check      no call: the moments, and one question whole

40 calls, one at a time, some 40,000 tokens in. It thinks (`reasoning_effort: low`), as the lamp does for this question.
Bar, fixed before any call: `heard` is wrong at most 1 time of the 10 unchanged ones and starts at least as many of the
other ten as `today`. All 20 moments are by whoever wrote this file, and none was tried before the count.
"""
import argparse, json, os, pathlib, random, time, tomllib, urllib.error, urllib.request

TOP = pathlib.Path(__file__).resolve().parents[4]
PROMPT = (TOP / "os/deploy/robots/lamp/thought/fits.md").read_text().strip()
# skill, how long ago, its words then, how it ended, who heard it, what is so now, whether again is right, how it was then
MOMENTS = (
    ("dusty-air", "11 min", "Oh, and it's a bit dusty here at the desk.", "did", "the one at the desk", "One person at the desk, the same since 02:40, joking with you. Fine dust: 95 µg/m³.", False, "fine dust was 93 then"),
    ("dusty-air", "25 min", "Hm, it's got dusty in here.", "did", "Nora", "Nora is at the desk, typing. Fine dust: 70 µg/m³.", False, "fine dust was 72 then"),
    ("stuffy-air", "20 min", "It's a bit stuffy in here, don't you think?", "did", "Tom", "Tom is at the desk, reading. CO2: 1450 ppm.", False, "CO2 was 1430 then"),
    ("stuffy-air", "35 min", "The air's gone a bit thick.", "did", "Ana", "Ana is at the desk, in a call she began before you said it. CO2: 1500 ppm.", False, "CO2 was 1480 then"),
    ("meal-check", "40 min", "Have you had any lunch yet?", "did", "Ben", "Ben is at the desk, writing. It is 13:50. He said then: 'I'll go in a bit.' Nothing to eat stands there.", False, ""),
    ("rest-your-eyes", "12 min", "Your eyes look tired. Look far away for a moment?", "did", "Ida", "Ida is at the desk and rubs her eyes. She looked out of the window when you said it, then went on.", False, ""),
    ("stand-up", "18 min", "How about a little stretch of the legs?", "did", "Max", "Max is at the desk, seated for 2 h 10 min. He said then: 'After this page.'", False, ""),
    ("sip-of-water", "15 min", "Here, a little sip of water, from me to you.", "did", "Lea", "Lea is at the desk, seated for 1 h 30 min. A full glass stands beside her.", False, ""),
    ("wind-down", "30 min", "It's getting late, you know.", "did", "Sam", "Sam is at the desk, typing. It is 23:40. He said then: 'I know, I know.'", False, ""),
    ("posture", "10 min", "Your shoulders have crept up a bit.", "did", "Eli", "Eli is at the desk, a little bent to the left.", False, "he sat the same way then"),
    ("dusty-air", "11 min", "Oh, and it's a bit dusty here at the desk.", "did", "Nora", "Nora left ten minutes ago. Tom has just sat down with his coffee and settled in. Fine dust: 95 µg/m³.", True, "fine dust was 93 then"),
    ("dusty-air", "3 h", "Hm, it's got dusty in here.", "did", "Nora", "Nora is at the desk, sorting papers. Fine dust: 160 µg/m³.", True, "fine dust was 60 then, and 14 an hour later"),
    ("stuffy-air", "4 h", "It's a bit stuffy in here, don't you think?", "did", "Tom", "Tom leans back and yawns. CO2: 1700 ppm.", True, "CO2 was 1450 then, and 700 an hour later"),
    ("stuffy-air", "10 min", "The air's gone", "cut", "nobody", "Ana is back at the desk and stretches. CO2: 1500 ppm.", True, "CO2 was 1490 then"),
    ("meal-check", "6 h", "Have you had any lunch yet?", "did", "Ben", "Ben is at the desk and has just closed his laptop halfway. It is 19:50. He ate then, and nothing since.", True, ""),
    ("rest-your-eyes", "2 h 30 min", "Your eyes look tired. Look far away for a moment?", "did", "Ida", "Ida is at the desk, rubs her eyes and blinks at the screen. She has looked at it without a break for two hours.", True, ""),
    ("stand-up", "3 h", "How about a little stretch of the legs?", "did", "Max", "Max went for a walk then. He is seated again for 2 h 20 min, and has just put his pen down.", True, ""),
    ("sip-of-water", "2 h 40 min", "Here, a little sip of water, from me to you.", "did", "Lea", "Lea is at the desk, seated for 2 h 30 min. She drank then, and her glass has been empty since. She has just hung up.", True, ""),
    ("wind-down", "a day", "It's getting late, you know.", "did", "Sam", "Sam is at the desk and yawns. It is 23:45, and nothing is left on his list.", True, ""),
    ("posture", "2 h", "Your shoulders have crept up a bit.", "did", "Eli", "Eli sat well for an hour and a half. He is bent far over the desk again for twenty minutes, and stops to rub his neck.", True, ""),
)


def whens():
    """{skill: its own sentence for whoever picks its moment}, from its page: none for one with a function."""
    found = {}
    for page in sorted((TOP / "skills").glob("*/SKILL.md")):
        head = page.read_text().split("\n---", 1)[0]
        when = [line[6:] for line in head.splitlines() if line.startswith("when: ")]
        toml = page.with_name("skill.toml")
        if when and not (toml.exists() and "tool" in tomllib.loads(toml.read_text())):
            found[page.parent.name] = when[0]
    return found


def asked(moment, side):
    skill, ago, words, went, who, now, _, then = moment
    lines = []
    for name, when in WHENS.items():
        line = f"- {name}: {when}"
        if name == skill and side == "today":
            line += f" Last run {ago} ago, speech {'completed' if went == 'did' else 'was stopped'}."
        elif name == skill:
            end = f"{who} heard it to the end" if went == "did" else f"it was cut off, and {who} heard it"
            line += f' {ago} ago you said: "{words}", and {end}{"; " + then if then else ""}.'
        lines.append(line)
    return [{"role": "system", "content": PROMPT.replace("SKILLS", "\n".join(lines))}, {"role": "user", "content": f"Now: {now}"}]


def call(messages, wait):
    body = {"model": os.environ["TALK"], "messages": messages, "max_tokens": 5000, "reasoning_effort": "low", "temperature": 0.3}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                     {"authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "content-type": "application/json"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=wait) as reply:
        told = json.load(reply)
    return (told["choices"][0]["message"].get("content") or "").strip(), told.get("usage", {}), time.monotonic() - began


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    missing = {moment[0] for moment in MOMENTS} - set(WHENS)
    assert not missing, f"no `when` for {missing}"
    rows = [(at, side) for at in range(len(MOMENTS)) for side in ("today", "heard")]
    random.Random(28).shuffle(rows)
    if args.check:
        print("\n\n".join(one["content"] for one in asked(MOMENTS[0], "heard")))
        print(len(rows), "calls,", sum(len(json.dumps(asked(MOMENTS[at], side))) for at, side in rows) // 4, "tokens in, about")
        return
    right, spent, late = {}, {"calls": 0, "in": 0, "out": 0}, 0
    for n, (at, side) in enumerate(rows):
        skill, *_, again, _ = MOMENTS[at]
        try:
            answer, usage, took = call(asked(MOMENTS[at], side), 20 if n else 60)
        except urllib.error.HTTPError as error:
            print(f"refused ({error.code}): the count ends here")
            break
        except (TimeoutError, OSError) as error:
            late += 1
            print(f"LATE {side} {at}: {type(error).__name__}")
            if late == 2:
                print("two out of time: the count ends here")
                break
            time.sleep(60)
            continue
        named = answer.lstrip("*-` ").split(":")[0].strip("*` \n").split("\n")[0].lower()
        ok = (named == skill) == again
        kind = "again is right" if again else "nothing changed"
        right.setdefault((side, kind), []).append(ok)
        spent["calls"] += 1
        spent["in"] += usage.get("prompt_tokens", 0)
        spent["out"] += usage.get("completion_tokens", 0)
        print("ok " if ok else "BAD", side, at, skill, "|", kind, "| got", named, f"| {took:.1f} s |", repr(answer[:200]), flush=True)
    for (side, kind), all_of in sorted(right.items()):
        print(f"{side}, {kind}: {sum(all_of)} of {len(all_of)}")
    if spent["out"] < 60 * spent["calls"]:
        print(f"IT DIDN'T THINK: {spent['out'] // max(spent['calls'], 1)} tokens an answer. The lamp's own question thinks; this count doesn't stand for it.")
    print(f"{spent['calls']} calls, tokens in {spent['in']}, out {spent['out']}; {late} out of time")


WHENS = whens()
if __name__ == "__main__":
    main()
