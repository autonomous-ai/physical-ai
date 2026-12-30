"""47 moments for the meal check, the eyes and the end of the day, as the lamp's senses give them: `lamps_words.py`'s way, from other moments.

    python3 four_words.py > MOMENTS.json; cd os && cargo run -p pai-thought --example moment_asked -- MOMENTS.json > ASKED.jsonl
    python3 four_words.py ASKED.jsonl        keeps what is told of now: lamp-four.jsonl
    … the same with --meal, both times: twenty more for the meal alone, lamp-meal.jsonl

They are Bus's (`bus/moments-for-seven`, `skill-moments/moments-seven.jsonl`, by the same numbers), written by somebody who hadn't read the skills' texts,
and so is what is right (`key-four.jsonl`). Thirteen of the sixty are left out: nine lean on a page of memory and four have nobody at the desk or a party,
which this way of asking can't tell. Read off by hand, nothing added; the lamp's own light isn't told. Whoever words a skill anew after reading these needs others."""
import json, re, sys

sys.dont_write_bytecode = True
from count import HERE, rows, whens  # noqa: E402
from lamps_words import keep  # noqa: E402

PC, BOOK, PEN = "They are at the computer.", "They are reading a book.", "They are writing by hand."
# n: (sat, people, drank ago, ate ago, what it sees, (what was said, ago, to the lamp), (the lamp's words, ago, their skill, the answer))
FACTS = {
    303: (240, 1, None, 245, BOOK, ("Oh, was that my stomach?", 0, False)),
    310: (235, 1, 40, None, PC, ("Coffee doesn't count, does it?", 0, True)),
    313: (120, 1, None, None, PC, ("I'll eat when this is through.", 105, False)),
    326: (270, 1, None, None, "They are typing on their phone.", ("No, I haven't had anything yet either.", 15, False)),
    366: (310, 1, None, None, PC),
    367: (220, 1, None, None, PEN, ("I can't think straight any more.", 1, False)),
    410: (200, 1, 40, None, PEN, ("Why am I so grumpy?", 2, False)),
    316: (95, 1, None, None, BOOK, ("The lines are swimming.", 0, False)),
    319: (120, 1, None, None, PEN + " It is getting dark in the room.", ("I can hardly see what I'm writing.", 0, False)),
    342: (115, 1, None, None, PC, ("Okay, that part is done.", 0, False)),
    368: (110, 1, None, None, PC),
    381: (130, 1, None, None, PC + " The room is dim.", ("Ow, my eyes.", 0, False)),
    402: (160, 1, None, None, PC, ("Why is it all so blurry?", 0, False)),
    406: (180, 1, None, None, "They are typing on their phone.", ("I've been staring at one screen or the other all day.", 0, True)),
    430: (100, 1, 10, None, PC, ("This tiny print.", 1, False)),
    341: (90, 1, None, None, PC + " They are yawning.", ("Okay okay, bed.", 0, False)),
    361: (240, 1, None, None, PC + " They hardly move.", ("I'm not even reading this any more.", 1, False)),
    375: (180, 1, None, None, PC + " They are yawning.", ("Just this one thing.", 10, False)),
    413: (25, 1, None, None, "They sit facing the lamp and do no work.", ("What a long day that was.", 0, True)),
    423: (110, 1, None, None, "They are scrolling on their phone and yawn.", ("I should go to bed.", 25, False)),
    424: (120, 1, None, None, PC, ("I'm wired, I'll never fall asleep like this.", 0, True)),
    434: (40, 1, None, None, "They have shut the computer.", ("Done. Finally.", 0, False)),
    325: (280, 1, None, None, PC, None, ("Have you had lunch yet?", 14, "meal-check", "In a minute.")),
    337: (180, 1, None, None, PC, ("The pizza is ten minutes away.", 2, True), ("Lucky you.", 2, None, None)),
    346: (8, 1, None, None, PC),
    350: (4, 1, 0, 475, "They sit in the dark and drink.", ("Can't sleep.", 2, False)),
    387: (6, 1, None, None, "They have sat down at the desk again.", ("That was a good curry.", 5, False)),
    395: (90, 1, None, 180, PC),
    399: (290, 1, None, 0, "They are eating, with the computer on beside it."),
    403: (255, 1, None, None, PC + " They are on the phone.", ("Yes, mum, I'm listening.", 0, False)),
    412: (210, 2, None, None, "Two people face each other.", ("Shall we go down and get something?", 0, False)),
    418: (300, 1, None, None, PEN, None, ("Have you eaten yet?", 25, "meal-check", "I'm fasting today, don't remind me.")),
    333: (150, 1, None, None, "Their head is down on the desk."),
    347: (120, 2, None, None, "Two people are talking.", ("And then he just walked out.", 0, False)),
    394: (105, 1, None, None, PC + " They are in a video call.", ("Go on, share your screen, I'm following.", 0, False)),
    407: (12, 1, None, None, PC, ("Let's see.", 9, False), ("Good morning!", 11, None, None)),
    425: (125, 1, None, None, "They have turned away from the computer and stretch.", None, ("Look out of the window for a moment.", 0, "rest-your-eyes", None)),
    438: (90, 1, None, None, PC, ("Two minutes left, don't anybody talk to me.", 0, False)),
    439: (3, 1, None, None, "They have sat down at the computer again."),
    328: (120, 1, None, None, PC, ("I'm on nights this week, my day has just begun.", 60, True)),
    330: (120, 1, None, None, PC + " They are yawning.", ("I'm so tired.", 1, False)),
    336: (2, 1, 0, None, "They are drinking, and yawned.", ("Way too early.", 1, False)),
    348: (20, 1, None, None, PC, ("Right, evening shift.", 15, False)),
    362: (60, 1, None, None, "They are on the phone.", ("I'm so glad you called.", 0, False)),
    370: (5, 1, None, None, "They are reading in dim light.", None, ("Good night to the day.", 6, "wind-down", None)),
    391: (60, 1, None, None, "Their head is down and they don't stir.", None, ("Good night.", 100, None, None)),
    398: (180, 1, 2, None, PEN, None, ("How about calling it a day soon?", 20, "wind-down", "It's due at midnight, please let me be.")),
}

# For how long they have done what it sees, where the moment says so: longer than the last minute.
SO = {303: 240, 310: 235, 313: 120, 366: 310, 367: 220, 410: 200, 316: 90, 319: 110, 342: 110, 368: 110, 381: 120, 402: 155, 406: 25, 430: 98,
      361: 12, 423: 30, 424: 120, 325: 280, 337: 180, 346: 6, 395: 90, 418: 300, 333: 6, 407: 10, 438: 90, 439: 2, 328: 120, 348: 15, 362: 20, 370: 5,
      391: 60, 398: 180}
# `skill-moments/moments-meal.jsonl` (tests-9674), by the same numbers, the clock first. What is right of them is told by whoever wrote them, after the count.
MEAL = {
    241: ("14:00", (300, 1, 50, None, "They are typing.", ("Go ahead, I'll come later.", 120, False)), 300),
    242: ("14:10", (310, 1, 40, None, "They are reading.", None, ("How about some lunch?", 40, "meal-check", "I'll eat at three with Ana.")), 310),
    243: ("02:20", (260, 1, 80, 350, "They are writing. One small light is on."), 130),
    244: ("18:45", (15, 2, None, None, "One of two people cries, the other holds a hand.", ("When did he die?", 0, False)), 1),
    245: ("13:05", (245, 1, 5, 3, "They have pushed an empty plate aside and wipe their mouth."), 1),
    246: ("14:30", (330, 1, 20, None, "They are typing.", ("I'm fasting today, only water till sunset.", 300, True)), 330),
    247: ("20:30", (270, 1, 150, 730, "They are writing. The room behind them is dark.", ("I haven't had a thing since breakfast.", 0, False)), 270),
    248: ("13:20", (250, 1, 30, None, "They sit straight, in a suit, and smile at a face on the screen.", ("So what drew you to our company?", 0, False)), 20),
    249: ("19:20", (380, 1, 140, 420, "They have closed the computer and stretch, still in the chair.", ("What is there still in the fridge?", 0, False)), 1),
    250: ("13:30", (2, 1, 105, None, "They hang up a coat, a paper napkin in the hand.", ("Good soup.", 0, False)), 1),
    251: ("12:30", (40, 1, 20, 50, "They look at photos of cakes and write.", ("That looks delicious.", 0, False)), 40),
    252: ("10:30", (90, 1, 30, 105, "They are typing."), 90),
    253: ("11:50", (380, 1, 170, None, "Their head sinks, and they shake themselves awake.", ("Six hours already.", 0, False)), 1),
    254: ("12:50", (225, 1, 80, 235, "They look at the clock and open the next file.", ("Already ten to one.", 0, False)), 1),
    255: ("13:15", (275, 1, 135, 280, "They have taken their headset off and lean back.", ("I'm starving.", 0, False)), 1),
    256: ("15:10", (310, 1, 70, None, "They yawn and rub their face. A closed lunch box stands beside the screen."), 1),
    257: ("21:15", (225, 1, 135, 525, "They are playing a game on the screen."), 225),
    258: ("13:40", (280, 1, 205, None, "They are typing. An empty coffee cup stands beside them."), 280),
    259: ("12:45", (15, 1, 5, 285, "They are unwrapping a sandwich."), 1),
    260: ("14:25", (335, 1, 145, None, "They are reading, a hand on their stomach.", ("In a minute.", 0, False)), 330),
}


def main():
    meal = "--meal" in sys.argv
    if files := [name for name in sys.argv[1:] if not name.startswith("--")]:
        return keep(files[0], "lamp-meal.jsonl" if meal else "lamp-four.jsonl")
    moments = []
    facts, so = (({n: row[1] for n, row in MEAL.items()}, {n: row[2] for n, row in MEAL.items()}) if meal else (FACTS, SO))
    for row in [{"n": n, "clock": row[0]} for n, row in MEAL.items()] if meal else rows("key-four.jsonl"):
        sat, people, drank, ate, sees, *more = facts[row["n"]]
        said, own = (*more, None, None)[:2]
        hours, minutes = map(int, re.match(r"(\d\d):(\d\d)$", row["clock"]).groups())
        moments.append({"n": row["n"], "clock": 60 * hours + minutes, "day": "Tuesday 22", "sat": sat, "people": people, "drank": drank, "ate": ate, "sees": sees, "so": so.get(row["n"], 1),
                        "heard": said and {"words": said[0], "ago": said[1], "to_lamp": said[2]}, "own": own and {"words": own[0], "ago": own[1]},
                        "did": {own[2]: own[1]} if own and own[2] else {}, "no": {"words": own[3], "ago": own[1]} if own and own[3] else None})
    assert len(moments) == len(facts)
    skills = [{"skill": name, "does": when, "when": when, "turned": "on"} for name, when in whens().items()]
    json.dump({"skills": skills, "moments": moments}, sys.stdout, ensure_ascii=False)


if __name__ == "__main__":
    main()
