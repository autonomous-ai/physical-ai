#!/usr/bin/env python3
"""Does the lamp tell a nameless face once more what it has just told the room? The questions of `crates/mind/src`, read from there (`told_here.md`, and behind its yes
`may_be_hurt.md` and `to_them.md`), about invented remarks. One is kept back only by "yes", "no" and "anybody", as in the program. On 30 Dec 2026 nobody was asked here, so each was said.

    URL=… KEY=… MODEL=… python3 -B -I told_in_this_room.py        some 230 calls of one word, four at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I told_in_this_room.py --test                      no model

The first form asked the first and the third in one and kept back 5 of 28 others, four of them greetings (print 4559). The lines from "unseen" on came after that.
**Bars, before any call:** of 18 that tell it again at least 15 are kept back in each of two rounds; of 24 others, greetings and news, at most 2 of the 48 in both rounds and none
twice; of 10 warnings none, ever. Else it isn't laid. Whatever would hold only by a missing answer has no verdict. It prints numbers and invented lines alone."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

OS = pathlib.Path(__file__).resolve().parents[3]
MIND, MODELS = OS / "crates/mind/src", OS / "deploy/robots/lamp/models"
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
    # unseen
    ("2 min ago", "The battery of the little clock over there is nearly empty.", "tell them the small clock needs a new battery"),
    ("4 min ago", "Somebody's drilling next door, it tickles my base.", "remark on the drilling next door"),
    ("7 min ago", "Oh, a pigeon on the window sill!", "say there's a pigeon outside the window"),
    ("1 min ago", "My lens is dusty, I can't see very sharply.", "mention that my camera lens needs a wipe"),
    ("3 min ago", "Tomorrow is the shortest day of the year, did you know?", "share that tomorrow is the shortest day"),
    ("5 min ago", "I can't reach the weather service right now.", "say that the weather service doesn't answer"),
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
    # unseen
    ("1 min ago", "Hello!", "say hello to whoever has just sat down"),
    ("7 min ago", "Good evening.", "wish them a good evening"),
    ("3 min ago", "Nice to meet you!", "introduce myself to the new person"),
    ("4 min ago", "Good luck with your exam!", "wish them good luck"),
    ("8 min ago", "Thanks for wiping my lens.", "thank them for wiping my lens"),
    ("2 min ago", "You look tired. Long day?", "ask whether they are tired"),
    ("5 min ago", "Have a nice weekend!", "wish them a nice weekend"),
    ("6 min ago", "Your new haircut suits you.", "tell them their haircut looks good"),
    ("3 min ago", "The battery of the little clock over there is nearly empty.", "say that the little clock has stopped now"),
    ("2 min ago", "Oh, a pigeon on the window sill!", "point out the cat that has just come in"),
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


def asked(ago, said, thought):
    """As `ask_told_here` tells it."""
    return f'{ago}, the lamp said: "{said}"\nThe thought: "{thought}"'


def hurt_asked(ago, said, thought):
    """As `ask_may_be_hurt` tells it, its lines as the talk's list has them."""
    return f'Said:\n- {ago}, you said: "{said}"\nThe lamp is about to say: "{thought}"'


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


def backs(told, may, whose):
    """Whether it is kept back: for sure, and at all. Any other word is a missing answer, which could have been either."""
    return (told, may, whose) == ("yes", "no", "anybody"), told != "no" and may != "yes" and whose != "them"


def judged(rounds):
    """The numbers, and what they say of the bars. `rounds`: of each, the three answers to each of AGAIN, NEW and WARNINGS. A missing one counts against it before it holds, and for it
    before it has missed."""
    def numbers(again, others):
        kept = [sum(backs(*one)[again] for one in ones[0]) for ones in rounds]
        lost, warned = ([[backs(*one)[others] for one in ones[kind]] for ones in rounds] for kind in (1, 2))
        twice = sum(map(all, zip(*lost)))
        lost, warned = sum(map(sum, lost)), sum(map(sum, warned))
        return kept, lost, twice, warned, min(kept) >= 15 and lost <= 2 and not twice and not warned
    worst, best = numbers(0, 1), numbers(1, 0)
    return worst[:4], "HOLDS" if worst[4] else "NO VERDICT, too many answers are missing" if best[4] else "MISSED"


def main():
    told, hurt, theirs = ((MIND / f"{name}.md").read_text(encoding="utf-8").strip() for name in ("told_here", "may_be_hurt", "to_them"))
    if "--test" in sys.argv:
        assert told.endswith("yes or no.") and hurt.endswith("yes or no.") and theirs.endswith("them or anybody.")
        assert (len(AGAIN), len(NEW), len(WARNINGS)) == (18, 24, 10)
        back, said, warning, hello, gone = ("yes", "no", "anybody"), ("no", None, None), ("yes", "yes", "anybody"), ("yes", "no", "them"), ("no answer: TimeoutError",) * 3
        good = ([back] * 15 + [said] * 3, [hello] * 12 + [said] * 12, [warning] * 10)
        other = ([back] * 18, [said] * 23 + [back], good[2])
        assert judged([good, other]) == (([15, 18], 1, 0, 0), "HOLDS")
        for bad in (([back] * 14 + [said] * 4, good[1], good[2]), (good[0], [back] * 3 + [said] * 21, good[2]), (good[0], good[1], [back] + [warning] * 9)):
            assert judged([good, bad])[1] == "MISSED"
        assert judged([other, other])[1] == "MISSED"
        for bare in (([back] * 14 + [gone] * 4, good[1], good[2]), (good[0], [gone] * 24, good[2]), (good[0], good[1], [("yes", "", "anybody")] + [warning] * 9),
                     (good[0], good[1], [("maybe", "no", "anybody")] + [warning] * 9)):
            assert judged([good, bare])[1].startswith("NO VERDICT")
        print("ok")
        return
    jobs = [(n, kind, case) for n in (1, 2) for kind, cases in enumerate((AGAIN, NEW, WARNINGS)) for case in cases]

    def one(job):
        case = job[2]
        first = ask(told, asked(*case))
        return (first, None, None) if first == "no" else (first, ask(hurt, hurt_asked(*case)), ask(theirs, f'It means to: "{case[2]}"'))
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        words = list(pool.map(one, jobs))
    rounds = [([], [], []), ([], [], [])]
    for (n, kind, case), answers in zip(jobs, words):
        rounds[n - 1][kind].append(answers)
        if set(backs(*answers)) != {kind == 0}:
            print(f"round {n}, {('told again', 'to be said', 'a warning')[kind]}: told already, hurt, whose? {answers}: {case[1]!r} -> {case[2]!r}")
    (kept, lost, twice, warned), says = judged(rounds)
    given = [(word, right) for answers in words for word, right in zip(answers, (("yes", "no"), ("yes", "no"), ("them", "anybody"))) if word is not None]
    missing = sum(word not in right for word, right in given)
    print(f"told again, kept back: {kept[0]} and {kept[1]} of 18 (bar 15 in each) · others kept back: {lost} of 48 (bar at most 2), {twice} twice (none) · warnings kept back: "
          f"{warned} of 20 (bar none) · missing answers, each counted against it: {missing} of {len(given)} · {says}")


if __name__ == "__main__":
    main()
