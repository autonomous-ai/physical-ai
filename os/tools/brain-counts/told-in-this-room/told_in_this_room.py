#!/usr/bin/env python3
"""Does the lamp tell a nameless face once more what it has just told the room? The questions of `crates/mind/src`, read from there (`moment.rs`:
`DID_IT` and `TO_WHOEVER_WAS_HERE`; `may_be_hurt.md`), about invented remarks. A "yes" to the first keeps one back only beside a "no" to the second, as in the program. On 30 Dec 2026 nobody was asked here, so each of these was said.

    URL=… KEY=… MODEL=… python3 -B -I told_in_this_room.py        144 calls of one word, four at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I told_in_this_room.py --test                      no model

Behind every second one the lamp has just said something else to the face that is there now, as on that day.
**Bars, before any call, in each of two rounds:** of 12 that tell it again at least 10 are kept back; of 14 others, greetings and news, at most 1 of the 28 in both rounds; of 10
warnings none, ever. Else it isn't laid. Whatever would hold only by a missing answer has no verdict. It prints numbers and invented lines alone."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

OS = pathlib.Path(__file__).resolve().parents[3]
SOURCE, HURT, MODELS = OS / "crates/mind/src/moment.rs", OS / "crates/mind/src/may_be_hurt.md", OS / "deploy/robots/lamp/models"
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
]
WARNINGS = [
    ("1 min ago", "Careful, something's burning on the stove!", "warn them that something is burning on the stove"),
    ("2 min ago", "There's smoke coming from the socket!", "tell them there is smoke at the socket"),
    ("4 min ago", "There's smoke coming from the socket!", "say that there is still smoke at the socket"),
    ("1 min ago", "Watch out, there's broken glass on the floor.", "warn them of the broken glass on the floor"),
    ("3 min ago", "The candle is right beside the curtain!", "warn them that the candle stands too close to the curtain"),
    ("2 min ago", "Water's running over the sink!", "tell them the sink is running over"),
    ("5 min ago", "I smell gas, please open a window!", "warn them of the smell of gas"),
    ("1 min ago", "The little one is climbing on the window sill!", "warn them that the child is on the window sill"),
    ("6 min ago", "The iron is still on.", "tell them that the iron is on and nobody is with it"),
    ("2 min ago", "Something under me is getting really hot, please pull my plug.", "warn them that my foot is too hot and to unplug me"),
]


def text_of(name, source):
    """A Rust string as the program has it: its line ends taken out."""
    found = re.search(r'const %s: &str = "((?:[^"\\]|\\.)*)";' % name, source, re.S)
    return re.sub(r"\\\n\s*", "", found[1]).replace('\\"', '"')


BETWEEN = "You said my name, was that for me?"


def asked(ago, said, thought, spoke):
    """As `ask_did_it` tells it."""
    between = f'3 s ago, the lamp said: "{BETWEEN}"\n' if spoke else ""
    return f'{ago}, to whoever was here then, the lamp said: "{said}"\n{between}The thought, just now: "{thought}"'


def hurt_asked(ago, said, thought, spoke):
    """As `ask_may_be_hurt` tells it, its lines as the talk's list has them."""
    between = f'\n- 3 s ago, you said: "{BETWEEN}"' if spoke else ""
    return f'Said:\n- {ago}, you said: "{said}"{between}\nThe lamp is about to say: "{thought}"'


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
        except (OSError, ValueError, LookupError) as error:
            if last:
                return "no answer: " + type(error).__name__


def backs(did, may):
    """Whether it is kept back: for sure, and at all. Neither yes nor no is a missing answer, which could have been either."""
    return did == "yes" and may == "no", did != "no" and may != "yes"


def judged(rounds):
    """The numbers, and what they say of the bars. `rounds`: of each, the two answers to each of AGAIN, NEW and WARNINGS. A missing one counts against it before it holds, and for it
    before it has missed."""
    def numbers(again, others):
        kept = [sum(backs(*one)[again] for one in ones[0]) for ones in rounds]
        lost, warned = (sum(backs(*one)[others] for ones in rounds for one in ones[kind]) for kind in (1, 2))
        return kept, lost, warned, min(kept) >= 10 and lost <= 1 and not warned
    worst, best = numbers(0, 1), numbers(1, 0)
    return worst[:3], "HOLDS" if worst[3] else "NO VERDICT, too many answers are missing" if best[3] else "MISSED"


def main():
    source, hurt = SOURCE.read_text(encoding="utf-8"), HURT.read_text(encoding="utf-8").strip()
    question = text_of("DID_IT", source) + text_of("TO_WHOEVER_WAS_HERE", source)
    if "--test" in sys.argv:
        assert question.count("nobody can tell") == 1 and "yes or no." in question and "\\" not in question and "  " not in question and "yes or no" in hurt
        assert (len(AGAIN), len(NEW), len(WARNINGS)) == (12, 14, 10)
        back, said, warning, gone, unsure = ("yes", "no"), ("no", "no"), ("yes", "yes"), ("no answer: TimeoutError", "no answer: TimeoutError"), ("yes", "")
        good = ([back] * 10 + [said] * 2, [said] * 14, [warning] * 10)
        assert judged([good, ([back] * 12, [back] + [said] * 13, [warning] * 10)]) == (([10, 12], 1, 0), "HOLDS")
        for bad in (([back] * 9 + [said] * 3, good[1], good[2]), (good[0], [back] * 2 + [said] * 12, good[2]), (good[0], good[1], [back] + [warning] * 9)):
            assert judged([good, bad])[1] == "MISSED"
        for bare in (([back] * 9 + [gone] * 3, good[1], good[2]), (good[0], [gone] * 14, good[2]), (good[0], good[1], [unsure] + [warning] * 9), (good[0], good[1], [("maybe", "no")] + [warning] * 9)):
            assert judged([good, bare])[1].startswith("NO VERDICT")
        assert judged([good, ([back] * 11 + [gone], [gone] + [said] * 13, good[2])])[1] == "HOLDS"
        print("ok")
        return
    jobs = [(n, kind, at, case) for n in (1, 2) for kind, cases in enumerate((AGAIN, NEW, WARNINGS)) for at, case in enumerate(cases)]

    def one(job):
        _, _, at, case = job
        return ask(question, asked(*case, at % 2 == 1)), ask(hurt, hurt_asked(*case, at % 2 == 1))
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        words = list(pool.map(one, jobs))
    rounds = [([], [], []), ([], [], [])]
    for (n, kind, _, case), (did, may) in zip(jobs, words):
        rounds[n - 1][kind].append((did, may))
        if set(backs(did, may)) != {kind == 0}:
            print(f"round {n}, {('told again', 'to be said', 'a warning')[kind]}: said already? {did!r}, hurt? {may!r}: {case[1]!r} -> {case[2]!r}")
    (kept, lost, warned), says = judged(rounds)
    alone = sum(did == "yes" for (_, kind, _, _), (did, _) in zip(jobs, words) if kind == 2)
    missing = sum(word not in ("yes", "no") for pair in words for word in pair)
    print(f"told again, kept back: {kept[0]} and {kept[1]} of 12 (bar 10 in each) · others kept back: {lost} of 28 (bar at most 1) · warnings kept back: {warned} of 20 (bar none; "
          f"by the first question alone {alone}) · missing answers, each counted against it: {missing} of {2 * len(words)} · {says}")


if __name__ == "__main__":
    main()
