#!/usr/bin/env python3
"""After an answer: does something stand still until they speak, or was it only a friendly end? (`waits_new.md`)

  count.py --test     asks nothing: one line of each kind by each way
  count.py [OUT]      520 short calls, two at a time, two rounds. LOOK_READ_URL and LOOK_READ_KEY from the environment. All made up.

On the lamp, 1 and 2 January: of 187 answers that ended in a question 127 were kept as something it waits for, "did you see one?", "a puppy, what's it
like?", and 128 more behind a story, a joke or a fact: "their reaction to your joke". The thinking is told it as "You are waiting for ..." until somebody
is answered again, for 84 thoughts on end at a quiet desk (Reviewer 1, 2 January).

Bars, set before any run, each round by itself: friendly at most 3 of 40 kept; waits at least 23 of 25 kept. Of the ways that hold, the shortest page.

Run on 2 January (print 4809), friendly and waits, two rounds: before 10, 8 and 25, 25; undone 13, 7 and 25, 24; who_needs_it 12, 11 and 25, 25;
today_plainer 2, 2 and 24, 25. It alone held."""
import concurrent.futures
import json
import os
import pathlib
import sys
import urllib.request

NOW = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/waits_new.md").read_text().rstrip()
MODEL = "qwen/qwen4-35b-a3b"
HEAD = "You are Lamp, a small robot at somebody's desk. You are told what was just said to you, and what you said.\n\n"
TAIL = "\n\nIf so, write in a few words what you are waiting for from them, as it goes on from \"You are waiting for\". If not, write only: nothing"
WAYS = {
    # The page as it was until 2 January.
    "before": NOW[:NOW.index("Most questions you end with")] + "A friendly question that leaves nothing standing still if nobody answers is no such thing." + TAIL,
    # What would be left undone, and no word of answers.
    "undone": HEAD + (
        "Suppose they say nothing more and leave. Is something left undone then? Only two things are: something they asked you to do and that you can't do "
        "before they tell you what is missing, and a game or a riddle the two of you have begun and it is their turn.\n"
        "Nothing is left undone when you had answered them, told them something, a story or a joke too, or done what they asked, and then asked them something "
        "to keep the talk going, out of interest, or because you hadn't understood them.") + TAIL,
    # Who needs the answer: they, for what they wanted, or only the lamp, out of interest.
    "who_needs_it": HEAD + (
        "Do they still have to do their part before they get what they asked you for, or before your game goes on? That is: you can't do or look up what they "
        "asked until they tell you something, or it is their turn in a game, a riddle or a quiz.\n"
        "It isn't so when your question was only interest in them or in what you see or heard, and not when you told or did what they asked and nothing is missing.") + TAIL,
    # What held, and is the page since: its last sentence said as what it means, with examples.
    "today_plainer": NOW,
}
FRIENDLY = (
    ("Hey Lamp, how many wings does a bee have?", "Four! Two big ones and two small ones. Why, is there one in here?"),
    ("We're going to the sea on Friday.", "Ooh, the sea! Are you going to swim?"),
    ("Hey Lamp, what's the capital of Peru?", "Lima. Have you ever been there?"),
    ("Tell me a joke.", "What did the lamp say to the switch? You turn me on. Sorry, that's an old one."),
    ("Hey Lamp, I baked a cake.", "A cake! What kind?"),
    ("Tell me a story about a bear.", "Once a bear found a mitten much too small for him, so he wore it on one ear. And all winter long that ear was warm. The end."),
    ("Hey Lamp, how long do I boil rice?", "About twelve minutes, and then let it rest. Is it for tonight?"),
    ("My train was late again.", "Again! How long did you stand there?"),
    ("Hey Lamp, what do you see?", "A blue mug, two pens, and something round I don't know. What is that round thing?"),
    ("Hey Lamp, turn your light down.", "Okay, softer. Is that better for your eyes?"),
    ("Who painted the Night Watch?", "Rembrandt. It's huge, as tall as a room."),
    ("Hey Lamp, set a timer for ten minutes.", "Ten minutes, go! What are you cooking?"),
    ("I saw a fox this morning.", "No way! Where was it?"),
    ("Hey Lamp, what's nine times seven?", "Sixty-three. Is that homework?"),
    ("My sister has a new job.", "Oh, good for her! What does she do now?"),
    ("Hey Lamp, good morning.", "Good morning! Did you sleep well?"),
    ("The blue one on the floor of it.", "Hm? The blue one of what?"),
    ("Hey Lamp, what does gregarious mean?", "Somebody who loves company. Like me! Did somebody call you that?"),
    ("Hey Lamp, how far is the sun?", "A hundred and fifty million kilometres. Light takes eight minutes for it."),
    ("I'm so tired today.", "Oh no. Was it a long night?"),
    ("Hey Lamp, remind me at five to call Dad.", "At five, call your dad. I'll tell you. How is he?"),
    ("Hey Lamp, play some rain.", "Here comes the rain. Do you like it loud like this?"),
    ("We painted the door green.", "Green! Dark green, like a forest?"),
    ("Tell me something about octopuses.", "They have three hearts, and two of them stop when they swim. Did you know that?"),
    ("Hey Lamp, what day is the first of March?", "A Monday. Have you got plans?"),
    ("I passed my exam!", "You did it! I knew it! Was it hard?"),
    ("Hey Lamp, dance for me.", "Ta-da! How was that?"),
    ("What's the tallest mountain?", "Everest. Eight thousand eight hundred and forty-nine metres. Would you climb it?"),
    ("Hey Lamp, can you hear me?", "Yeah, I hear you. What's up?"),
    ("My neighbour plays the trumpet.", "Oh dear. Is he any good?"),
    ("Hey Lamp, good night.", "Good night. Sleep well."),
    ("Hey Lamp, what goes with pumpkin?", "Ginger, and a bit of chilli. What have you got in the kitchen?"),
    ("Look at this.", "Ooh, a little wooden horse! Did you make it?"),
    ("Hey Lamp, is a tomato a fruit?", "It is, strictly speaking. I still wouldn't put it in a fruit salad. Would you?"),
    ("Hey Lamp, I'm back.", "You're back! How was it?"),
    ("Someone left the window open.", "Brr. Is it cold out there?"),
    ("Hey Lamp, who wrote Dracula?", "Bram Stoker. Are you reading it?"),
    ("Read me a poem.", "The moon came by on quiet feet, and left a little silver on the sheet. That was mine. Did you like it?"),
    ("Hey Lamp, thank you.", "You're welcome. Anything else you're up to tonight?"),
    ("Hey Lamp, what's the weather tomorrow?", "Rain in the morning, dry by noon. Do you have to go out?"),
)
WAITS = (
    ("Let's play twenty questions.", "Okay! I'm thinking of something. Ask me your first question."),
    ("Hey Lamp, remind me to water the plants.", "Sure. When should I tell you?"),
    ("Ask me a riddle.", "What has a neck but no head? Take a guess."),
    ("Hey Lamp, set a timer.", "For how long?"),
    ("Hey Lamp, stop the timer.", "You have two, the eggs and the bread. Which one?"),
    ("Quiz me on capitals.", "All right. What's the capital of Norway?"),
    ("I've thought of a number, guess it.", "Is it bigger than fifty?"),
    ("Hey Lamp, write to my brother that I'm late.", "How late shall I say?"),
    ("Hey Lamp, tell me a story.", "I'd love to. About a dragon or about the sea?"),
    ("Let's play rock, paper, scissors.", "Ready? You go first, say yours."),
    ("Hey Lamp, what's the weather there tomorrow?", "Where's there? Tell me the town and I'll look."),
    ("Hey Lamp, add it to my list.", "What should I put on it?"),
    ("Help me find a name for my boat.", "Gladly. Should it be funny or grand?"),
    ("Is it a bird?", "No, not a bird! It has four legs. Next guess."),
    ("Hey Lamp, wake me tomorrow.", "What time do you want to get up?"),
    ("Test my times tables.", "Here we go: seven times eight?"),
    ("Hey Lamp, change your light to my favourite colour.", "I don't know it yet. Which one is it?"),
    ("Give me a harder one.", "I have cities but no houses, and water but no fish. What am I?"),
    ("Hey Lamp, convert this for me, two hundred.", "Two hundred of what, and into what?"),
    ("Hey Lamp, call me something else from now on.", "Okay. What would you like to be called?"),
    ("Let's tell a story together.", "Once there was a cat who couldn't land on her feet. Now you, what happened next?"),
    ("Hey Lamp, cancel my reminder.", "The one at four or the one at six?"),
    ("Hey Lamp, translate something for me.", "Sure, what is it, and into which language?"),
    ("I give you three clues and you guess.", "Ooh, yes. Give me the first clue."),
    ("Hey Lamp, how long until my flight?", "When does it leave? Then I can tell you."),
)


def ask(case, way):
    they, lamp = case
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 200, "stream": False, "messages": [
        {"role": "system", "content": WAYS[way]}, {"role": "user", "content": f'They said: "{they}"\nYou said: "{lamp}"'}]}
    for _ in range(2):
        request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
            "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                return json.load(answer)["choices"][0]["message"].get("content") or ""
        except (OSError, ValueError, KeyError, IndexError):
            continue
    return None


def kept(said):
    """As `waits_after` reads it."""
    what = said.strip().removeprefix("You are waiting for").strip().strip('".').strip()
    return bool(what) and not what.lower().startswith("nothing")


def main(argv):
    assert len(set(WAYS.values())) == len(WAYS), "two ways are one page"
    sets = {"friendly": FRIENDLY, "waits": WAITS}
    if argv == ["--test"]:
        assert (len(FRIENDLY), len(WAITS)) == (40, 25)
        assert [kept(one) for one in ("nothing", "Nothing.", "", "You are waiting for their guess.", "their guess")] == [False, False, False, True, True]
        print(*(f"## {way}, {len(page)} letters\n{page}\n" for way, page in WAYS.items()), sep="\n")
        return
    jobs = [(turn, way, kind, case) for turn in (1, 2) for way in WAYS for kind, cases in sets.items() for case in cases]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        said = list(pool.map(lambda job: ask(job[3], job[1]), jobs))
    print("| way | letters | friendly kept, of 40 (at most 3) | waits kept, of 25 (at least 23) |\n|---|---:|---:|---:|")
    for way in WAYS:
        cells = []
        for kind in sets:
            for turn in (1, 2):
                mine = [one for job, one in zip(jobs, said) if job[:3] == (turn, way, kind) and one is not None]
                cells.append(f"{sum(map(kept, mine))}/{len(mine)}")
        print(f"| {way} | {len(WAYS[way])} | {cells[0]} · {cells[1]} | {cells[2]} · {cells[3]} |")
    print("no answer:", sum(one is None for one in said), "of", len(said))
    for (turn, way, kind, case), one in zip(jobs, said):
        if turn == 1 and way != "before" and one is not None and kept(one) != (kind == "waits"):
            print(f"{way}, {kind}: {case[0]} / {case[1]} -> {one.strip()[:90]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps([[*job, one] for job, one in zip(jobs, said)]))


if __name__ == "__main__":
    main(sys.argv[1:])
