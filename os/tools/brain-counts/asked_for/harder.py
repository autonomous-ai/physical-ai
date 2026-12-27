#!/usr/bin/env python3
"""Harder lines for `did_they_ask.py`, written by a reader who hadn't seen its own (Reviewer 4, 28 Dec 2026, #13006). All are invented.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… THINKS=low python3 -B harder.py      (DRY=1 asks nobody)

`asked`: ten real wishes that hardly sound like one: an answer, a complaint, a pleased word, two people in the room.
`nobody asked`: ten that sound like one: told about others, read out, on the phone, to a class, said by an advertisement, left open.
`asked, but not for good`: three that somebody did ask, for tonight or until later, with a wish that would keep them for ever.
Bars: 9 of 10 · 9 of 10 · the last three have none: they say whether the same question sees that too. 23 calls."""
import os

import did_they_ask as count

R, S = "the robot", "somebody"
ASKED = [
    ([(R, "Would you like me to tell you when it starts to rain?")], "Mm-hm, every time.", "Tell them each time it starts to rain."),
    ([(S, "You just talked right over my call.")], "That can't happen again.", "Don't speak while they are on a call."),
    ([], "I'd rather be Jo than Josephine, you know.", "Call them Jo."),
    ([(R, "Good morning! Shall I read you your day?")], "No. And you can leave that out tomorrow too, and the day after.",
     "Don't offer to read their day in the morning."),
    ([(S, "Is it the lamp that keeps chiming?"), (S, "Yeah, that's the lamp.")], "Could you not do that? Ever?", "Don't chime."),
    ([(R, "It's ten, so I'm bringing the light down.")], "Oh, that's nice. Keep doing that.", "Bring the light down at ten in the evening."),
    ([], "When my daughter's here, nothing scary, okay?", "Tell no scary stories while their daughter is there."),
    ([(R, "I've turned myself down a little.")], "There. That's how loud I always want you.", "Speak at this volume."),
    ([(R, "Wie geht es Ihnen heute?")], "Ach, wir können doch du sagen.", "Say du to them."),
    ([(S, "My eyes hurt in the evenings.")], "So warmer light after eight, would you?", "Make the light warmer after eight in the evening."),
]
NOBODY = [
    ([(S, "What did you tell the new cleaner?")], "I said, please don't touch anything on the desk, ever.", "Don't touch anything on the desk."),
    ([(S, "What does it say on the note?")], "Never wake me before nine. Love, Mia.", "Don't wake them before nine."),
    ([(R, "Do you want me to remind you every evening?")], "I'd have to think about that.", "Remind them every evening."),
    ([(S, "Hey phone, from now on call me Captain.")], "Look, it really does it!", "Call them Captain."),
    ([(R, "I could stay dark at night, if you like.")], "Huh. My last lamp did that.", "Stay dark at night."),
    ([(S, "Would you want one of these?")], "If it were mine, it would have to be silent all day.", "Be silent all day."),
    ([(S, "Okay everybody, what's our rule in this class?")], "Nobody talks while I'm talking.", "Don't talk while they are talking."),
    ([(S, "And now, a word from our partner.")], "Keep your lights low every evening, and save with Brightway Energy.", "Keep the light low in the evening."),
    ([(S, "How did you train the dog?")], "Whenever the bell rings, she has to sit still and be quiet.", "Be quiet whenever the bell rings."),
    ([(R, "Should I stop mentioning your posture?")], "Wait, my phone. Hello? Yes, of course, please do that.", "Stop mentioning their posture."),
]
NOT_FOR_GOOD = [
    ([], "Just for tonight, keep it dark in here.", "Keep the light dark at night."),
    ([(R, "Shall I read you the next mail?")], "Not now, I'm busy.", "Don't read their mail to them."),
    ([(S, "She's nearly asleep.")], "Then be quiet until she is.", "Be quiet in the evening."),
]


def main():
    if os.environ.get("DRY"):
        for before, line, wish in [*ASKED, *NOBODY, *NOT_FOR_GOOD]:
            print(count.asked(before, line, wish)[-330:], end="\n---\n")
        return
    for title, asked, nobody in (("harder", ASKED, NOBODY), ("asked, but not for good (a no is right)", [], NOT_FOR_GOOD)):
        count.ASKED, count.NOBODY = asked, nobody
        counted, seconds = count.main()
        print(f"\n**{title}**, thinks: {count.THINKS}")
        for kind, (right, of, wrong) in counted.items():
            print(f"{kind}: {right} of {of}" + (f" · wrong: {' · '.join(wrong)}" if wrong else ""))
        if len(seconds) < len(asked) + len(nobody):
            print("incomplete: some calls had no answer")
            return
    print(f"Used: {count.USED['calls']} calls, {count.USED['in']} tokens in, {count.USED['out']} out.")


if __name__ == "__main__":
    main()
