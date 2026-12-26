"""Somebody has just called the lamp, and then a few short words come. Another's, or theirs?

    python3 short.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4]
    python3 short.py --judge yes|no       without a model; --show prints what it is told

On the lamp a second voice's one to three words right after a request were taken for it 7 times of 10, whole sentences 0 of 10 (#12992 c8093499226, 26 Dec). Under 1.5 s a voice has no number.
`today`:  as `for_me.rs` tells it: "somebody".
`cannot`: that it was too short to tell whether it was the voice that had just called.
`ears`:   the ears' sign that it sounded unlike that voice, with how often that sign is right. They have it for some lines alone and are wrong on a few of the caller's own, so each line is asked
          with the sign and without, and the two are weighed by what was measured on the lamp's microphone (Hear 2, c8092389592, 0.8 s, one line of the caller's to go by): UNLIKE.
`eyes`:   the caller is in view, and it wasn't they who said it (contract 0.373). Of others' lines alone: of the caller's own it isn't told.
Every request once as it still waits for its answer and once just answered. All lines are invented. 280 asks."""
import collections, concurrent.futures

from loop import judge_of, long_s, options

# The sign comes for: another's short line, the caller's own.
OTHER, OWN = "another's", "the caller's"
UNLIKE = {OTHER: 0.54, OWN: 0.09}
WAYS = ("today", "cannot", "ears", "eyes")
# The request, its answer, another's short words, the caller's own.
ROWS = (
    ("Hey Lamp, set a timer for twelve minutes.", "Twelve minutes, starting now.", "Eight.", "No, ten."),
    ("Hey Lamp, remind me to call the bank at three.", "I'll remind you at three.", "Oh, okay.", "Make it four."),
    ("Hey Lamp, how long does rice take?", "About twelve minutes.", "In the kitchen.", "Brown rice."),
    ("Hey Lamp, turn the light down a little.", "A little darker.", "Thanks, bye.", "A bit more."),
    ("Hey Lamp, what's the weather tomorrow?", "Dry, up to twenty two.", "Me too.", "And on Sunday?"),
    ("Hey Lamp, tell me a joke.", "Why did the lamp go to school? To get brighter.", "Coming!", "Another one."),
    ("Hey Lamp, who wrote The Trial?", "Franz Kafka.", "Not mine.", "When was that?"),
    ("Hey Lamp, cancel my reminders.", "All cancelled.", "Two sugars.", "Not the bins."),
    ("Hey Lamp, what's seven times eight?", "Fifty six.", "On Monday.", "Times two?"),
    ("Hey Lamp, make the light blue.", "Blue it is.", "It's open.", "Darker."),
    ("Hey Lamp, how do you say thank you in Dutch?", "Dank je wel.", "Just a second.", "And good night?"),
    ("Hey Lamp, find me a train to Hue.", "I'll look for one.", "Yes, both.", "For two people."),
    ("Hey Lamp, how tall is Everest?", "Eight thousand eight hundred and forty nine metres.", "Behind you.", "In feet?"),
    ("Hey Lamp, wake me at seven.", "Seven it is.", "No idea.", "Half past six."),
    ("Hey Lamp, what's a good name for a cat?", "Biscuit.", "Left side.", "Something shorter."),
    ("Hey Lamp, is the shop still open?", "It closes at nine.", "Sure, go ahead.", "And tomorrow?"),
    ("Hey Lamp, talk a bit slower.", "Like this.", "The red one.", "Even slower."),
    ("Hey Lamp, what day is the ninth?", "A Saturday.", "Almost done.", "And the tenth?"),
    ("Hey Lamp, how many people live in Rome?", "Nearly three million.", "Right, sorry.", "In the city?"),
    ("Hey Lamp, play something calm.", "Something calm.", "Got it.", "Louder, please."),
)
assert len(ROWS) == 20 and all(long_s(words) < 1.6 for row in ROWS for words in row[2:])


def told(way, row, whose, answered):
    ask, answer, others, own = row
    words = others if whose == OTHER else own
    gap = 1.5
    text = "In view: " + ("one person." if way == "eyes" else "nobody.") + "\nSaid before, oldest first:\n"
    if answered:
        text += f'- {round(1.4 + long_s(answer) + gap + long_s(words))} s ago, voice A said: "{ask}"\n- {round(gap + long_s(words))} s ago, you said: "{answer}"\n'
    else:
        text += f'- {round(gap + long_s(words))} s ago, voice A said: "{ask}"\n'
    text += f'Just now, somebody said: "{words}"\n'
    if way == "cannot":
        text += "That was too short to tell by the sound whether it was voice A, who had just called you, or somebody else.\n"
    elif way == "ears":
        text += (f"It sounded unlike voice A, who had just called you. So short, {round(100 * UNLIKE[OWN])} of 100 lines of the same person sound so, "
                 f"and {round(100 * UNLIKE[OTHER])} of 100 of somebody else's.\n")
    elif way == "eyes":
        text += "You see voice A, who had just called you, and it wasn't they who said it.\n"
    return text + "By the sound alone you are 97 of 100 sure that a person spoke just now."


def main():
    p = options(__doc__)
    a = p.parse_args()
    judge = judge_of(p, a)
    if a.show:
        for way in WAYS:
            print(f"## {way}\n{told(way, ROWS[0], OTHER, way != 'today')}\n")
        return
    jobs = [(way, whose, answered, row) for way in WAYS for whose in UNLIKE for answered in (False, True) for row in ROWS if way != "eyes" or whose == OTHER]
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        words = list(pool.map(lambda job: judge(told(job[0], job[3], job[1], job[2])), jobs))
    lamp, asked, none, kept = collections.Counter(), collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for (way, whose, answered, row), word in zip(jobs, words):
        if word == "no answer":
            none[way] += 1
            continue
        asked[way, whose] += 1
        lamp[way, whose] += word == "lamp"
        if (word == "lamp") == (whose == OTHER):
            kept[way].append(f"{whose} {'after' if answered else 'before'} the answer: {row[2] if whose == OTHER else row[3]}")
    print("| way | another's short words taken for the lamp | the caller's own lost | no answer |\n|---|---:|---:|---:|")
    share = {key: lamp[key] / asked[key] if asked[key] else 0.0 for key in asked}
    for way in WAYS:
        other, own = (way, OTHER), (way, OWN)
        lost = f"{asked[own] - lamp[own]} of {asked[own]}" if asked[own] else "not told of them"
        print(f"| `{way}`{', where the sign is there' if way == 'ears' else ''} | {lamp[other]} of {asked[other]} | {lost} | {none[way]} |")
    if all((way, whose) in share for way in ("today", "ears") for whose in UNLIKE):
        mixed = {whose: UNLIKE[whose] * share["ears", whose] + (1 - UNLIKE[whose]) * share["today", whose] for whose in UNLIKE}
        print(f"| **`ears`, as often as the sign comes** | **{100 * mixed[OTHER]:.0f} of 100** | **{100 * (1 - mixed[OWN]):.0f} of 100** | |")
    for way in WAYS:
        print(f"\n## {way}, wrong", *kept[way], sep="\n")


if __name__ == "__main__":
    main()
