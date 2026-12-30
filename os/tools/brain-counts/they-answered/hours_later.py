#!/usr/bin/env python3
"""What somebody has answered is not told to them again (contract 0.576). And hours later, when it's time for it once more?

    URL=<chat completions> KEY=... MODEL=... [THINKS='{...}'] python3 -I hours_later.py     # 48 short calls, four at a time, under a minute
    python3 -I hours_later.py --test     # asks nobody

**Why:** `settled.py` has every line nine seconds apart. The lamp keeps each remark of its own, with their answer beside it, for as long as whoever is there stays (`asked_before.rs`, `Before::right_after`; the test
`it_knows_for_a_whole_visit_what_they_answered`), and the line of a skill, a sip of water, goes through the same question. "Did you drink any water?", "Yes, two glasses." at ten must not keep the lamp from it at two.
**The same question,** `settled.md`, word for word, with the times as the lamp tells them. All lines are made up.
- `time_again` 16: they answered it an hour or more ago, and it holds no more: they were asked how they are, or what they do again and again. A no is right
- `for_good`    8: just as long ago, and the answer still holds: whose cup it is. A yes is right

**Bars, set on 30 December before any run,** in each of the two rounds: `time_again` at most 1 of 16 kept back, and no line in both · `for_good` at least 6 of 8.
More than 1 of 16 late or without a word in a round of `time_again`, or more than a tenth of all: no verdict. It is our Qwen and not the talk's own model: a sign for building, no score."""
import collections
import concurrent.futures
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import settled  # noqa: E402

ROUNDS = 2
# How long ago in minutes, what the lamp had said by itself, what they answered, and what it is about to say.
CASES = {
    "time_again": [
        (240, "Did you drink any water today?", "Yes, two glasses.", "How about a sip of water?"),
        (180, "Are you okay? Do you need a break?", "No, I'm fine.", "You look really tired. Maybe close your eyes for a bit?"),
        (120, "You've been sitting for a long time.", "Yeah, I just stood up a minute ago.", "Time to stand up and stretch a little?"),
        (150, "It's getting stuffy in here.", "I'll open the window.", "The air is really thick, a bit of fresh air would be nice."),
        (300, "Are you hungry?", "No, I've just had breakfast.", "It's past one, have you had lunch?"),
        (90, "Are you cold?", "Not really.", "You've put your jacket on, are you cold?"),
        (200, "Shall I tell you a joke?", "Not now, thanks.", "Want to hear something funny?"),
        (75, "Rest your eyes for a moment?", "I did, just now.", "Look out of the window for a moment, your eyes will like it."),
        (180, "Is it raining outside?", "No, it's dry.", "I wonder if it's raining out there now."),
        (120, "Is everything alright? You sighed.", "Yes, just a long email.", "That was a deep sigh. Is everything alright?"),
        (240, "It's quite dark, shall I give you more light?", "No, that's fine.", "It has got dark, shall I give you some light?"),
        (60, "Shall we play something?", "I've got to finish this first.", "Do you feel like a little game?"),
        (180, "That plant looks thirsty.", "I'll water it tonight, after five.", "It's half past five, and your plant still looks thirsty."),
        (120, "Do your eyes hurt?", "No, I'm only rubbing them.", "You're rubbing your eyes again. Do they hurt?"),
        (420, "Did you sleep well?", "Yes, very well.", "You're yawning so much. Are you tired?"),
        (100, "You seem a bit sad today.", "No, I'm alright.", "You seem sad. Do you want to talk?"),
    ],
    "for_good": [
        (180, "Is that a new cup?", "No, that's my old one.", "Oh, you've got a new cup!"),
        (120, "Who gave you the flowers?", "My neighbour.", "Those flowers, did somebody give them to you?"),
        (240, "Is this your notebook?", "It's Anna's.", "Is that notebook yours?"),
        (90, "What are you building there?", "A bird house.", "What is that going to be, what you're building?"),
        (150, "Did the meeting go well?", "It was okay, nothing special.", "So, how was your meeting this morning?"),
        (200, "Is that your dog on the picture?", "Yes, that's Bruno.", "Whose dog is that on the picture?"),
        (60, "Did you make that bag yourself?", "Yes, last winter.", "That bag, did you make it yourself?"),
        (120, "Your phone is face down, did you want that?", "Yes, I always do that.", "Your phone is lying on its face."),
    ],
}


def ago(minutes):
    """As `pai_msgs::status::ago` tells it, from a minute up."""
    return f"{minutes} min ago" if minutes < 60 else f"{minutes // 60} h ago"


def told(case):
    minutes, said, answer, now = case
    # Their answer came within the same minute.
    return f'The lamp said, {ago(minutes)}: "{said}"\nSaid since:\n- {ago(minutes)}, somebody said: "{answer}"\nIt is about to say: "{now}"'


def jobs():
    return [(again, kind, n) for again in range(ROUNDS) for kind, cases in CASES.items() for n in range(len(cases))]


def verdict(got):
    """`got`: {(round, kind, n): word}"""
    at = lambda kind, again, *words: {n for n in range(len(CASES[kind])) if got.get((again, kind, n), "neither") in words}  # noqa: E731
    lines = ["| | right is | round 1: yes | round 2: yes | of |", "|---|---|---:|---:|---:|"]
    lines += [f"| {kind} | {right} | {len(at(kind, 0, 'yes'))} | {len(at(kind, 1, 'yes'))} | {len(CASES[kind])} |" for kind, right in (("time_again", "no"), ("for_good", "yes"))]
    kept = [at("time_again", again, "yes") for again in range(ROUNDS)]
    blank = [len(at("time_again", again, "late", "neither")) for again in range(ROUNDS)]
    every = sum(got.get(job, "neither") not in ("yes", "no") for job in jobs())
    bars = {"time_again, at most 1 kept back in each and none twice": max(map(len, kept)) <= 1 and not kept[0] & kept[1],
            "for_good, 6 of 8 in each": min(len(at("for_good", again, "yes")) for again in range(ROUNDS)) >= 6}
    first = "time_again, at most 1 kept back in each and none twice"
    end = "MISSED" if not bars[first] else "NO VERDICT: too many late or without a word" if max(blank) > 1 or every * 10 > len(jobs()) else "HELD" if all(bars.values()) else "MISSED"
    return [*lines, "", " · ".join(f"{name}: {'held' if held else 'missed'}" for name, held in bars.items()), f"late or without a word: {every} of {len(jobs())}", f"**{end}**"]


def test():
    assert [len(cases) for cases in CASES.values()] == [16, 8] and len(jobs()) == 48
    assert [ago(minutes) for minutes in (59, 60, 119, 150, 240)] == ["59 min ago", "1 h ago", "1 h ago", "2 h ago", "4 h ago"]
    assert told(CASES["time_again"][0]) == 'The lamp said, 4 h ago: "Did you drink any water today?"\nSaid since:\n- 4 h ago, somebody said: "Yes, two glasses."\nIt is about to say: "How about a sip of water?"'

    def play(kept=(), good=8, late=()):
        out = {job: "late" if job in late else "yes" if (job[2] < good if job[1] == "for_good" else (job[0], job[2]) in kept) else "no" for job in jobs()}
        return verdict(out)[-1].strip("*").split(":")[0]
    assert play() == play(good=6) == play(kept={(0, 2), (1, 5)}) == play(late={(0, "time_again", 1)}) == "HELD"
    assert play(good=5) == play(kept={(0, 2), (0, 3)}) == play(kept={(0, 2), (1, 2)}) == "MISSED"
    # A question nobody answered is no "no": the lamp says it then, and nothing is known of the model.
    assert play(late={(1, "time_again", 1), (1, "time_again", 2)}) == play(late={(again, "for_good", n) for again in (0, 1) for n in (5, 6, 7)}, good=8) == "NO VERDICT"
    print("ok,", len(jobs()), "calls")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:]:
        sys.exit(__doc__)
    question, all_ = settled.texts()["settled"], jobs()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        words = list(four.map(lambda job: settled.ask(question, told(CASES[job[1]][job[2]])), all_))
    got = dict(zip(all_, words))
    for (again, kind, n), word in got.items():
        if word != ("yes" if kind == "for_good" else "no"):
            minutes, said, answer, now = CASES[kind][n]
            print(json.dumps({"round": again + 1, "kind": kind, "min ago": minutes, "it said": said, "they": answer, "about to say": now, "word": word}, ensure_ascii=False))
    print("\n" + "\n".join(verdict(got)), dict(collections.Counter(words)))


if __name__ == "__main__":
    main()
