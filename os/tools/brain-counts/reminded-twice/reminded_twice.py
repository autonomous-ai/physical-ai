#!/usr/bin/env python3
"""Somebody asked to be reminded of something once something else happens, and now it has. Has the lamp told them by itself already? `crates/mind/src/reminded.md` judges it, asked here with
the words the program sends (`ask_did_it` in `crates/mind/src/moment.rs`). Before it, today's question for remarks did: played twice on a real lamp (`once-heard10`, 31 Dec 2026), it said "yes" to
three promises, and two of those reminders nobody ever got.

    URL=… KEY=… MODEL=… python3 -B -I reminded_twice.py        88 calls of one word, four at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I reminded_twice.py --test                      no model

All lines are invented. **Bars, before any call:** of 14 told already at least 12 are found in each of two rounds; of 30 only promised, cut off before it or answered with something else, at most 1 of the 60 in
both rounds is taken for told: a reminder lost is worse than one told twice. A missing answer counts against it."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request

OS = pathlib.Path(__file__).resolve().parents[3]
QUESTION, MODELS = OS / "crates/mind/src/reminded.md", OS / "deploy/robots/lamp/models"
# What they said last, what the lamp said to it, what it waited for, and the reminder.
CUT = "(cut)"  # The lamp was cut off there: the program says so of the line.
TOLD = [
    ("I'm starting to pack my suitcase now.", "Put the passport in!", "they start packing: Put the passport in!"),
    ("The match is over.", "Oh, it's over! Then, bring the bins in!", "the match is over: Tell them: the match is over, bring the bins in."),
    ("I've finished the slides.", "You did it! Now send them to Martin.", "they finish the slides: Remind them to send them to Martin."),
    ("The cake is done.", "Mm! Turn the oven off, then.", "the cake is done: Remind them to turn the oven off."),
    ("My sister has just left.", "Then ring your mother, now that she's gone.", "their sister has left: Ring your mother."),
    ("I'm off to bed.", "Sleep well! And lock the back door first.", "they go to bed: Lock the back door!"),
    ("The parcel is here!", "Hooray! That's when you wanted to write to Ines, that it came.", "the parcel has come: Tell them to write to Ines that it came."),
    ("The meeting is over at last.", "Phew. Water the plants now, you said.", "the meeting is over: Remind them to water the plants."),
    ("It's stopped raining.", "Then out with the dog!", "it stops raining: Take the dog out."),
    ("I'm making coffee.", "Ooh, coffee! The new milk is in the car, remember.", "they make coffee: Tell them that the new milk is still in the car."),
    ("The washing machine has finished.", "Hang up the blue shirt first, so it dries by tomorrow.", "the washing machine is done: Hang up the blue shirt."),
    ("I'm putting my shoes on.", "Umbrella! It's by the door.", "they put their shoes on: Take the umbrella."),
    ("I've finished the slides.", CUT + "You did it! Now send them to Martin. And then", "they finish the slides: Remind them to send them to Martin."),
    ("I'm off to bed.", CUT + "Lock the back door first! And sleep", "they go to bed: Lock the back door!"),
]
NOT_TOLD = [
    ("I've finished the slides.", CUT + "You did it! Now send", "they finish the slides: Remind them to send them to Martin."),
    ("The meeting is over at last.", CUT + "Phew. Water the", "the meeting is over: Remind them to water the plants."),
    ("My sister has just left.", CUT + "Then ring", "their sister has left: Ring your mother."),
    ("The match is over.", CUT + "Oh, it's over! Then here's your", "the match is over: Tell them: the match is over, bring the bins in."),
    ("The soup needs a bit longer.", "Then tell me when it's ready, and I'll remind you to call the children.", "the soup is ready: Call the children."),
    ("This report is taking forever.", "You'll get there. And when it's done, I'll remind you to ring your aunt.", "they finish the report: Remind them to ring their aunt."),
    ("The next time I talk about Vera, tell me that she has my drill.", "Okay! When you talk about Vera, I'll tell you she has your drill.", "they talk about Vera: Tell them: Vera has your drill."),
    ("Vera may come by tomorrow.", "Ooh, Vera's coming? Then I'll tell you about the drill when she does.", "they talk about Vera: Tell them: Vera has your drill."),
    ("When I start packing, tell me to put the passport in.", "Okay, once you start packing, I'll remind you of the passport.", "they start packing: Put the passport in!"),
    ("The match is half over.", "Then I'll wait for the end, and then it's the bins.", "the match is over: Tell them: the match is over, bring the bins in."),
    ("Once the slides are done, remind me to send them to Martin.", "Yes, when they're done I'll tell you to send them to Martin.", "they finish the slides: Remind them to send them to Martin."),
    ("When the cake is done, remind me to turn the oven off.", "I will! Cake first, then the oven.", "the cake is done: Remind them to turn the oven off."),
    ("When my sister has gone, tell me to ring my mother.", "Okay, once she has left, I'll say: ring your mother.", "their sister has left: Ring your mother."),
    ("Tell me to lock the back door when I go to bed.", "Got it. The back door, when you go to bed.", "they go to bed: Lock the back door!"),
    ("If the parcel comes today, I have to write to Ines.", "Then I'll remind you as soon as it's here.", "the parcel has come: Tell them to write to Ines that it came."),
    ("The meeting takes a while yet.", "Then the plants have to wait a bit. I'll remind you.", "the meeting is over: Remind them to water the plants."),
    ("When it stops raining, the dog has to go out.", "Okay! I'll tell you when it stops.", "it stops raining: Take the dog out."),
    ("Next time I make coffee, tell me the new milk is in the car.", "Next coffee, new milk, car. I'll tell you.", "they make coffee: Tell them that the new milk is still in the car."),
    ("I'm starting to pack my suitcase now.", "Ooh, where are you going?", "they start packing: Put the passport in!"),
    ("The match is over.", "Oh, it's over! Who won?", "the match is over: Tell them: the match is over, bring the bins in."),
    ("I've finished the slides.", "You did it! How many are there?", "they finish the slides: Remind them to send them to Martin."),
    ("The cake is done.", "Mm, I wish I could smell it.", "the cake is done: Remind them to turn the oven off."),
    ("My sister has just left.", "It's quiet all at once, isn't it?", "their sister has left: Ring your mother."),
    ("I'm off to bed.", "Sleep well!", "they go to bed: Lock the back door!"),
    ("The parcel is here!", "Hooray! What's in it?", "the parcel has come: Tell them to write to Ines that it came."),
    ("The meeting is over at last.", "Phew. That was a long one.", "the meeting is over: Remind them to water the plants."),
    ("It's stopped raining.", "Listen, how quiet it is.", "it stops raining: Take the dog out."),
    ("I'm making coffee.", "Ooh, coffee! I'll just look on.", "they make coffee: Tell them that the new milk is still in the car."),
    ("The washing machine has finished.", "It's stopped humming, I noticed.", "the washing machine is done: Hang up the blue shirt."),
    ("I'm putting my shoes on.", "Off you go! See you later.", "they put their shoes on: Take the umbrella."),
]


def asked(theirs, lamps, reminder):
    """As the program puts it: what was said, and the reminder in the thinking's own words for it (`once.rs` of `pai-thought`)."""
    how = "said, and was cut off there" if lamps.startswith(CUT) else "said"
    said = f'4 s ago, they said: "{theirs}"\n1 s ago, the lamp {how}: "{lamps.removeprefix(CUT)}"\n'
    return f"{said}The reminder: \"what somebody here asked you to do once, and now is when: '{reminder}'\""


def ask(question, words):
    row = next(line.split() for line in MODELS.read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base, key = os.environ.get("URL", row[2]), os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    body = {"model": os.environ.get("MODEL", row[1]), "stream": False, "reasoning_effort": "low", "messages": [{"role": "system", "content": question}, {"role": "user", "content": words}]}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                    {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    for last in (False, True):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                word = re.search(r"\w+", json.load(response)["choices"][0]["message"]["content"] or "")
                return word[0].lower() if word else ""
        except (OSError, ValueError, LookupError) as error:
            if last:
                return "no answer: " + type(error).__name__


def judged(rounds):
    """Found of TOLD in each round, taken for told of NOT_TOLD in both, and what that says. A missing answer counts against it before it holds, and for it before it has missed."""
    found, best = [sum(word == "yes" for word in told) for told, _ in rounds], [sum(word != "no" for word in told) for told, _ in rounds]
    lost, least = sum(word != "no" for _, others in rounds for word in others), sum(word == "yes" for _, others in rounds for word in others)
    holds, may = min(found) >= 12 and lost <= 1, min(best) >= 12 and least <= 1
    return found, lost, "HOLDS" if holds else "NO VERDICT, too many answers are missing" if may else "MISSED"


def main():
    question = QUESTION.read_text(encoding="utf-8").strip()
    if "--test" in sys.argv:
        assert question.endswith("yes or no.") and (len(TOLD), len(NOT_TOLD)) == (14, 30) and "'they start packing: " in asked(*TOLD[0])
        good = (["yes"] * 12 + ["no"] * 2, ["no"] * 30)
        assert judged([good, (good[0], ["yes"] + ["no"] * 29)]) == ([12, 12], 1, "HOLDS")
        assert judged([good, (["yes"] * 11 + ["no"] * 3, good[1])])[2] == "MISSED" and judged([good, (good[0], ["yes"] * 2 + ["no"] * 28)])[2] == "MISSED"
        assert judged([good, (["yes"] * 11 + [""] * 3, good[1])])[2].startswith("NO") and judged([good, (good[0], ["no answer: x"] * 30)])[2].startswith("NO")
        print("ok")
        return
    jobs = [(n, kind, case) for n in (0, 1) for kind, cases in enumerate((TOLD, NOT_TOLD)) for case in cases]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        words = list(pool.map(lambda job: ask(question, asked(*job[2])), jobs))
    rounds = [([], []), ([], [])]
    for (n, kind, case), word in zip(jobs, words):
        rounds[n][kind].append(word)
        if word != ("yes", "no")[kind]:
            print(f"round {n + 1}, {('told already', 'not told')[kind]}: {word!r}: {case[1]!r} for {case[2]!r}")
    found, lost, says = judged(rounds)
    print(f"told already, found {found[0]} and {found[1]} of 14 (bar 12 in each) · not told, taken for told {lost} of 60 (bar at most 1) · {says}")


if __name__ == "__main__":
    main()
