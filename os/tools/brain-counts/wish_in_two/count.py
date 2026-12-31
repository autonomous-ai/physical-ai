#!/usr/bin/env python3
"""One wish in two sentences: "Tell me a long story, right now." and, behind a pause, "One about a windmill in winter." The lamp told the first to its end and answered the second 90 s later (30 December, #13331).

    count.py dry | count.py      104 calls of one word, one at a time, about a minute. LOOK_READ_URL and LOOK_READ_KEY from the environment.

While nobody can tell whose the newer line is and nothing of the answer was heard, the mind asks whether it's the rest of the line before (`goes_on.md`, read from the program): is it one *sentence*? That says no of a wish in two.
`one_wish.md` asks whether it's one *thing* that one person wants or tells. A yes gives both lines one answer. A wrong yes costs somebody their answer: three lines of other voices once took the answer to a call along (27 December, #13006).

Kinds, each pair invented, each asked once with either question: `rest` (the sentence goes on), `adds` (a second sentence of the same wish), and three that have to stay no: `own` (another's own question), `others` (said to somebody else), `about` (somebody remarks on the first).
Bars, set before any call, for the new question: adds 10 of 12 · rest 9 of 10 and no fewer than today · of the 30 that have to stay no at most one yes, and no more than today. A call that fails is asked once more. Fewer than 50 of 52 answered, or one of those 30 not: no verdict, as a missing yes would speak for it (Reviewer 1).
And is today's question at 10 of 12 `adds` already, there's nothing to mend here. On our Qwen, which is asked this on the lamp."""
import collections
import json
import os
import pathlib
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MODEL = "qwen/qwen4-35b-a3b"
QUESTIONS = {"today": HERE.parents[2] / "crates/mind/src/goes_on.md", "new": HERE / "one_wish.md"}
PAIRS = {
    "rest": [("Who was the first person?", "To swim across the channel."), ("Can you remind me?", "To call the dentist at four."), ("What's the best way?", "To get red wine out of a shirt."), ("Set a timer for.", "Twenty minutes."),
             ("I'd like to know.", "How old the oldest tree is."), ("Turn the light.", "A little lower, please."), ("How do you say?", "Good night in Portuguese."), ("Play something.", "That isn't so loud."),
             ("Is there a train?", "To the coast before eight."), ("I was so happy when.", "My sister came through the door.")],
    "adds": [("Tell me a long story right now.", "One about a lighthouse in the fog."), ("Hey, lamp.", "Is it going to be windy tomorrow?"), ("Tell me a joke.", "But not the one with the candle."), ("Give me an idea for dinner.", "Something without meat."),
             ("Can you wake me up tomorrow?", "At half past six."), ("Sing something for me.", "Something slow."), ("I need a name for my boat.", "It's a small blue one."), ("Read me the news.", "Only the good ones."),
             ("I had a terrible day.", "My boss shouted at me in front of everybody."), ("Make the light nicer.", "Warmer, like in the evening."), ("Tell me about whales.", "How deep they can dive, I mean."), ("Write this down for me.", "Milk, bread and two lemons.")],
    "own": [("Tell me a long story right now.", "What time is it, lamp?"), ("Is it going to be windy tomorrow?", "How many grams are in an ounce?"), ("Give me an idea for dinner.", "Can you turn the light down?"), ("Tell me about whales.", "Who won the race yesterday?"),
            ("Can you wake me up tomorrow?", "Is there any mail for me?"), ("How old is the oldest tree?", "Set a timer for ten minutes."), ("Sing something for me.", "What's the capital of Norway?"), ("Read me the news.", "How do you spell rhythm?"),
            ("What's seven times eighteen?", "Tell me a joke."), ("Make the light nicer.", "Is it still raining outside?"), ("I need a name for my boat.", "When does the shop close?"), ("Who painted that picture?", "Can you look a bit to the left?")],
    "others": [("Tell me a long story right now.", "They have a new cook downstairs."), ("Is it going to be windy tomorrow?", "Did you bring the keys, Mara?"), ("Give me an idea for dinner.", "I'll send you the file after lunch."), ("Tell me about whales.", "Our neighbour bought a van."),
               ("Can you wake me up tomorrow?", "No, the other cable, the grey one."), ("Sing something for me.", "The meeting was moved to Friday."), ("Read me the news.", "Could you close that window behind you?"), ("Set a timer for ten minutes.", "She said she'd come by at noon."),
               ("What's seven times eighteen?", "I put your coffee on the shelf."), ("Make the light nicer.", "And then he just walked out.")],
    "about": [("Tell me a long story right now.", "Oh no, not another story."), ("Is it going to be windy tomorrow?", "I hope not, we want to sail."), ("Give me an idea for dinner.", "You always ask it that."), ("Sing something for me.", "Please don't, it's late."),
              ("Tell me a joke.", "Its jokes are awful."), ("I need a name for my boat.", "I'd call it Bertha."), ("What's seven times eighteen?", "A hundred and twenty six, that's easy."), ("Make the light nicer.", "It's fine as it is.")],
}
YES = ("rest", "adds")


def in_one_go(first, then):
    """As `for_me.rs` puts it."""
    first, then = first.rstrip(" .?!"), then.strip().rstrip(" .?!")
    says_i = "".join(c if c.isalnum() else " " for c in then).split(" ")[0] == "I"
    return f"{first} {then if says_i else then[:1].lower() + then[1:]}"


def told(first, then):
    return f'First: "{first}"\nRight behind it: "{then}"\nIn one go: "{in_one_go(first, then)}"'


def ask(question, text):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=30) as answer:
        said = (json.load(answer)["choices"][0]["message"].get("content") or "").strip()
    word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said else ""
    return word if word in ("yes", "no") else None


def report(rows):
    yes, answered = collections.Counter(), collections.Counter()
    for way, kind, word in rows:
        answered[way, kind] += word is not None
        yes[way, kind] += word == "yes"
    out = ["| said yes | " + " | ".join(f"{kind} ({'yes' if kind in YES else 'no'})" for kind in PAIRS) + " |", "|---|" + "---:|" * len(PAIRS)]
    out += [f"| {way} | " + " | ".join(f"{yes[way, kind]} of {answered[way, kind]}" for kind in PAIRS) + " |" for way in QUESTIONS]
    wrong = {way: sum(yes[way, kind] for kind in PAIRS if kind not in YES) for way in QUESTIONS}
    harm = sum(len(some) for kind, some in PAIRS.items() if kind not in YES)
    if min(sum(answered[way, kind] for kind in PAIRS) for way in QUESTIONS) < 50 or min(sum(answered[way, kind] for kind in PAIRS if kind not in YES) for way in QUESTIONS) < harm:
        verdict = "no verdict, too few answered"
    elif yes["today", "adds"] >= 10:
        verdict = "nothing to mend: today's question knows them"
    elif yes["new", "adds"] >= 10 and yes["new", "rest"] >= max(9, yes["today", "rest"]) and wrong["new"] <= min(1, wrong["today"]):
        verdict = "held"
    else:
        verdict = "MISSED"
    return [*out, "", f"**{verdict}**"]


def test():
    assert {kind: len(some) for kind, some in PAIRS.items()} == {"rest": 10, "adds": 12, "own": 12, "others": 10, "about": 8}
    assert in_one_go("Who was the first person?", "To swim.") == "Who was the first person to swim" and in_one_go("Hm.", "I hope not, we") == "Hm I hope not, we"
    assert "is it one sentence" in QUESTIONS["today"].read_text() and "one thing that one person" in QUESTIONS["new"].read_text()

    def of(**given):
        rows = []
        for way in QUESTIONS:
            for kind, some in PAIRS.items():
                n = given.get(f"{way}_{kind}", len(some) if kind == "rest" or (way, kind) == ("new", "adds") else 0)
                rows += [(way, kind, "yes" if at < n else "no") for at in range(len(some))]
        return rows
    last = lambda rows: report(rows)[-1]
    assert last(of()) == "**held**" and "nothing to mend" in last(of(today_adds=10))
    assert {last(of(**one)) for one in ({"new_adds": 9}, {"new_rest": 9}, {"new_own": 1}, {"new_about": 2, "today_own": 3})} == {"**MISSED**"}
    assert last(of(new_own=1, today_about=1)) == "**held**" == last(of(new_rest=9, today_rest=9))
    without = lambda gone: last([(way, kind, None if (way, kind, at) in gone else word) for (way, kind, word), at in zip(of(), [n for _ in QUESTIONS for some in PAIRS.values() for n in range(len(some))])])
    assert "no verdict" in without([("new", "own", 0)]) and "no verdict" in without([("today", "rest", n) for n in range(3)]) and without([("new", "adds", 0)]) == "**held**"


def main():
    test()
    asks = [(kind, first, then, way) for kind, some in PAIRS.items() for first, then in some for way in QUESTIONS]
    if sys.argv[1:] == ["dry"]:
        return print(told(*PAIRS["adds"][0]), f"\n{len(asks)} calls")
    question, rows, failed = {way: path.read_text().rstrip() for way, path in QUESTIONS.items()}, [], 0
    for kind, first, then, way in asks:
        word = None
        for _ in range(2):
            try:
                word, failed = ask(question[way], told(first, then)), 0
            except (OSError, ValueError, KeyError, IndexError) as why:
                failed += 1
                print("not answered:", type(why).__name__)
                if failed == 4:
                    sys.exit("four in a row: ended, no verdict")
            if word:
                break
        rows.append((way, kind, word))
        print(f"{'ok ' if word == ('yes' if kind in YES else 'no') else 'BAD'} {way:5} {kind:6} {word}  {first} / {then}", flush=True)
    print("\n" + "\n".join(report(rows)))


if __name__ == "__main__":
    main()
