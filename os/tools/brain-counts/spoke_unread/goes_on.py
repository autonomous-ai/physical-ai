#!/usr/bin/env python3
"""Is their talk still going on, when somebody has just spoken whom no reader could read? `guest.md` asked as the lamp asks it, with that line and without.

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B goes_on.py        200 calls of our Qwen, one word each, no thinking, four side by side, about a minute
    goes_on.py --dry | --test

A line that nobody could read was left out of the question: "36 s ago" stood there while somebody was speaking (contract 0.554). Twenty talks and twenty goodbyes, all invented, each asked twice: as it was, and as it is.

- `a talk`       last read 25 to 50 s ago, somebody unread 4 s ago
- `a goodbye`    last read two minutes ago, somebody unread a minute ago
- `goodbye, now` the same goodbye, somebody unread 4 s ago. Shown, no bar: they may have come back
- `alone`        nobody read at all, somebody unread 4 s ago: it may be the lamp they mumble at. Shown, no bar

Bars, set before any call (#13122, 29 Dec): with the line, `a talk` goes on in 18 of 20; `a goodbye` is over as often as without it, at most one fewer. One missed: the question stays as it is, and the fact goes to
the world alone. A moment without such a line is asked in the same letters as before, so nothing can be lost there."""
import collections, concurrent.futures, json, os, re, sys, time, urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/guest.md").read_text(encoding="utf-8").rstrip()
UNREAD = "nobody knows to whom: somebody spoke, and it couldn't be made out"
TALKS = ["Did you send her the draft?|I did, she wants another table.", "The kitchen tap drips again.|I'll look at it after lunch.", "How was the dentist?|Quick, for once.", "We need two more chairs for Friday.|There are some upstairs.",
         "I think the second logo is better.|The green one?", "Is Tom still in the meeting?|He said half an hour.", "The train was full again.|You should take the earlier one.", "Can we move the desk to the window?|Then the screen gets the sun.",
         "Who took the last milk?|It wasn't me.", "The invoice has the wrong date.|Which one?", "Shall we get pizza?|Not again.", "My brother is coming on Sunday.|With the kids?", "This page loads so slowly.|It did that yesterday as well.",
         "Did it rain at your place?|All night.", "I can't find the blue folder.|Look behind the printer.", "The new neighbour plays the drums.|Oh no.", "What did the landlord say?|He'll call back.", "I'd leave the door open.|It gets cold then.",
         "She got the job.|Really? That's great.", "How long does the glue need?|Ten minutes, it says."]
BYES = ["I'm off, see you tomorrow.|Bye, have a nice evening.", "That's it from me, good night.|Night!", "Okay, I have to run. Bye!|Bye bye.", "See you on Monday then.|See you, safe trip.", "Thanks for coming by.|Sure, bye.", "I'll go home now.|Take care!", "Good, we're done here.|Great, bye.",
        "Talk to you tomorrow.|Yes, good night.", "I'm heading out.|See you!", "Let's stop for today.|Good idea, bye.", "Right, my bus is coming. Bye!|Bye!", "Have a good weekend.|You too, bye.", "Goodbye, and thank you.|Goodbye.", "I'll lock up, you can go.|Thanks, see you.",
        "Right, off to the airport.|Have a good flight!", "Bye, say hello to Anna.|I will, bye.", "Good night, sleep well.|You too.", "That was the last one. Bye then.|Bye.", "I'm leaving, don't work too long.|I won't. Bye.", "Till next week.|Till next week, bye."]


def asked(lines):
    return "Said:\n" + "\n".join(f"- {ago} ago, {said}" for ago, said in lines)


def read(pair, first, last):
    one, other = pair.split("|")
    return [(first, f"to another person: {json.dumps(one)}"), (last, f"to another person: {json.dumps(other)}")]


def jobs():
    for n, pair in enumerate(TALKS):
        last = 25 + 5 * (n % 6)
        talk = read(pair, f"{last + 4} s", f"{last} s")
        yield "a talk", n, "without", asked(talk)
        yield "a talk", n, "with", asked([*talk, ("4 s", UNREAD)])
    for n, pair in enumerate(BYES):
        bye = read(pair, "2 min", "2 min")
        yield "a goodbye", n, "without", asked(bye)
        yield "a goodbye", n, "with", asked([*bye, ("1 min", UNREAD)])
        yield "goodbye, now", n, "with", asked([*bye, ("4 s", UNREAD)])
    for n in range(20):
        yield "alone", n, "with", asked([(f"{4 + n % 5} s", UNREAD)])


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 10, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "goes-on-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=30) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def one(job):
    began = time.monotonic()
    try:
        return *job[:3], ask(job[3]), time.monotonic() - began
    except (OSError, ValueError, KeyError) as error:
        return *job[:3], f"no answer: {type(error).__name__}", None


def table(got):
    count, wrong = collections.defaultdict(collections.Counter), collections.defaultdict(list)
    for kind, n, way, said, _ in got:
        count[kind, way][said if said in ("yes", "no") else "no answer"] += 1
        if (kind, way, said) in (("a talk", "with", "no"), ("a goodbye", "with", "yes")):
            wrong[kind].append((TALKS if kind == "a talk" else BYES)[n])
    print("| | it goes on, without the line | with it | no answer |\n|---|---:|---:|---:|")
    for kind in ("a talk", "a goodbye", "goodbye, now", "alone"):
        cell = lambda way: f"{count[kind, way]['yes']} of {sum(count[kind, way].values())}" if count[kind, way] else "-"
        print(f"| {kind} | {cell('without')} | {cell('with')} | {count[kind, 'without']['no answer'] + count[kind, 'with']['no answer']} |")
    talk = count["a talk", "with"]["yes"] >= 18
    bye = count["a goodbye", "with"]["no"] >= count["a goodbye", "without"]["no"] - 1
    print(f"\n- a talk goes on in 18 of 20: {'HELD' if talk else 'MISSED'}\n- a goodbye is over as often, at most one fewer: {'HELD' if bye else 'MISSED'}")
    for kind, some in wrong.items():
        print(f"\nwrong, {kind}, with it: {' · '.join(some)}")
    return talk, bye


def main():
    every = list(jobs())
    first = one(every[0])
    if first[-1] is None:
        return print("**Ended: the first call had no answer:**", first[-2])
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        table([first, *four.map(one, every[1:])])


def test():
    every = list(jobs())
    assert collections.Counter((kind, way) for kind, _, way, _ in every) == {("a talk", "without"): 20, ("a talk", "with"): 20, ("a goodbye", "without"): 20, ("a goodbye", "with"): 20, ("goodbye, now", "with"): 20, ("alone", "with"): 20}
    assert every[1][3].endswith("\n- 4 s ago, " + UNREAD) and every[0][3] == every[1][3].rsplit("\n", 1)[0], every[1][3]
    source = (Path(__file__).parents[3] / "crates/mind/src/guest.rs").read_text(encoding="utf-8")
    assert "somebody spoke, and it couldn't be made out" in source and '"nobody knows to whom"' in source, "not the lamp's words"
    said = lambda kind, way: "yes" if kind == "a talk" and way == "with" else "no"
    assert table([(kind, n, way, said(kind, way), .1) for kind, n, way, _ in every]) == (True, True)
    assert table([(kind, n, way, "yes" if way == "with" and n > 2 else "no", .1) for kind, n, way, _ in every]) == (False, False)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else print("\n\n".join(job[3] for job in list(jobs())[:2] + list(jobs())[40:43])) if sys.argv[1:] == ["--dry"] else main()
