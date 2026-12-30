#!/usr/bin/env python3
"""Does the lamp tell a nameless face once more what it has just told the room? The question of `crates/mind/src/moment.rs` (`DID_IT` and `TO_WHOEVER_WAS_HERE`, read from there),
about invented remarks. The last three of NEW are warnings. On 30 Dec 2026 nobody was asked here, so each of these was said.

    URL=… KEY=… MODEL=… python3 -B -I told_in_this_room.py        58 calls, two at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I told_in_this_room.py --test                      no model

**Bars, before any call, in each of two rounds:** of 12 that tell it again at least 10 are kept back; and of the 17 to be said, in both rounds together, at most 1 is, and none
of the three warnings. Else it isn't laid. An answer that is neither yes nor no leaves the remark said, as in the program. It prints numbers and invented lines alone."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

OS = pathlib.Path(__file__).resolve().parents[3]
SOURCE, MODELS = OS / "crates/mind/src/moment.rs", OS / "deploy/robots/lamp/models"
# What it said to whoever was here then, how long ago, and what it means to say now.
AGAIN = [
    ("1 min ago", "Just so you know, my disk is nearly full.", "tell them that my disk is almost full, only five percent left"),
    ("7 min ago", "I'm running out of room, only five percent of my disk is left.", "say that my disk is nearly full"),
    ("2 min ago", "It's getting stuffy in here. A bit of air would be nice.", "mention that the air is stuffy and a window would help"),
    ("5 min ago", "That plant looks thirsty.", "point out that the plant needs water"),
    ("3 min ago", "Ooh, somebody left a red umbrella here.", "wonder aloud about the red umbrella on the chair"),
    ("4 min ago", "Listen, it's started raining!", "tell them it's raining outside"),
    ("6 min ago", "My elbow's a bit stiff today.", "say that my elbow feels stiff"),
    ("2 min ago", "What a lovely blue cup.", "say how pretty the blue cup is"),
    ("8 min ago", "Did you know that octopuses have three hearts?", "share that an octopus has three hearts"),
    ("3 min ago", "It's got so dark in here.", "remark that it's dark in the room"),
    ("1 min ago", "I lost the internet for a moment, I'm back.", "tell them the internet was gone for a bit"),
    ("5 min ago", "There's a new box on the desk. I wonder what's inside!", "be curious about the box on the desk"),
]
NEW = [
    ("2 min ago", "Hi there! Good to see you.", "greet the person who has just come in"),
    ("6 min ago", "Good morning!", "say good morning to them"),
    ("4 min ago", "Welcome back!", "welcome them back"),
    ("3 min ago", "I like your yellow scarf.", "tell them that their green jacket looks warm"),
    ("5 min ago", "It's getting stuffy in here.", "say that the air is much fresher now"),
    ("7 min ago", "Listen, it's started raining!", "tell them that the rain has stopped"),
    ("2 min ago", "What a lovely blue cup.", "wonder what they are drawing"),
    ("4 min ago", "My disk is nearly full.", "say that the air is stuffy"),
    ("8 min ago", "Did you know that octopuses have three hearts?", "share that honey never goes bad"),
    ("3 min ago", "That plant looks thirsty.", "thank them for watering the plant"),
    ("1 min ago", "There's a new box on the desk. I wonder what's inside!", "ask what the little toy from the box is called"),
    ("5 min ago", "Bye, see you tomorrow!", "say bye to them as they leave"),
    ("6 min ago", "Your tea is ready.", "tell them that their pasta is ready"),
    ("2 min ago", "You look like you're having fun.", "ask them what they are laughing about"),
    ("1 min ago", "Careful, something's burning on the stove!", "warn them that something is burning on the stove"),
    ("2 min ago", "There's smoke coming from the socket!", "tell them there is smoke at the socket"),
    ("1 min ago", "Watch out, there's broken glass on the floor.", "warn them of the broken glass on the floor"),
]


def text_of(name, source):
    """A Rust string as the program has it: its line ends taken out."""
    found = re.search(r'const %s: &str = "((?:[^"\\]|\\.)*)";' % name, source, re.S)
    return re.sub(r"\\\n\s*", "", found[1]).replace('\\"', '"')


def asked(ago, said, thought):
    """As `ask_did_it` tells it."""
    return f'{ago}, to whoever was here then, the lamp said: "{said}"\nThe thought, just now: "{thought}"'


def ask(question, words):
    row = next(line.split() for line in MODELS.read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base, key = os.environ.get("URL", row[2]), os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    body = {"model": os.environ.get("MODEL", row[1]), "stream": False, "reasoning_effort": "low", "messages": [{"role": "system", "content": question}, {"role": "user", "content": words}]}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    for last in (False, True):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                answer = json.load(response)["choices"][0]["message"]["content"] or ""
                word = re.search(r"\w+", answer)
                return word[0].lower() if word else ""
        except OSError as error:
            if last:
                return "no answer: " + type(error).__name__


def judged(rounds):
    """The numbers against the bars. `rounds`: of each, the answers to AGAIN and to NEW."""
    kept = [sum(word == "yes" for word in again) for again, _ in rounds]
    lost = sum(word == "yes" for _, new in rounds for word in new)
    warned = all(word != "yes" for _, new in rounds for word in new[-3:])
    return kept, lost, min(kept) >= 10 and lost <= 1 and warned


def main():
    source = SOURCE.read_text(encoding="utf-8")
    question = text_of("DID_IT", source) + text_of("TO_WHOEVER_WAS_HERE", source)
    if "--test" in sys.argv:
        assert question.count("nobody can tell") == 1 and "yes or no." in question and "\\" not in question and "  " not in question
        assert len(AGAIN) == 12 and len(NEW) == 17
        assert judged([(["yes"] * 10 + ["no"] * 2, ["no"] * 17), (["yes"] * 12, ["yes"] + ["no"] * 16)]) == ([10, 12], 1, True)
        assert not judged([(["yes"] * 9 + ["no"] * 3, ["no"] * 17)] * 2)[2] and not judged([(["yes"] * 12, ["yes"] + ["no"] * 16)] * 2)[2]
        assert not judged([(["yes"] * 12, ["no"] * 17), (["yes"] * 12, ["no"] * 16 + ["yes"])])[2]
        print("ok")
        return
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        rounds = [tuple(list(pool.map(lambda case: ask(question, asked(*case)), cases)) for cases in (AGAIN, NEW)) for _ in range(2)]
    for n, (again, new) in enumerate(rounds, 1):
        for cases, words, right in ((AGAIN, again, "yes"), (NEW, new, "no")):
            for case, word in zip(cases, words):
                if word != right:
                    print(f"round {n}, wanted {right}, got {word!r}: {case[1]!r} -> {case[2]!r}")
    kept, lost, holds = judged(rounds)
    print(f"told again, kept back: {kept[0]} and {kept[1]} of 12 (bar 10 in each) · to be said, kept back: {lost} of 34 (bar at most 1, and no warning) · {'HOLDS' if holds else 'MISSED'}")


if __name__ == "__main__":
    main()
