#!/usr/bin/env python3
"""Where "lamp" stands in the words, does the sound of the name still help the judge, or does it only make talk about a lamp into a call? The judge's own question (`crates/mind/src/for_me_yours.md`,
told as `for_me.rs` tells it), about 50 made lines, each asked with the sentence "… you heard something much like your name …" and without it. Nothing else differs.

    URL=… KEY=… MODEL=… python3 -B written_right.py      200 calls, two at a time (LAMP_SENSOR_RELAY_KEY alone will do); numbers, and the made lines that turned
    python3 -B written_right.py --test                   no model

Five groups of ten, each line in two rooms: somebody alone, nothing said before; two people who have just talked to each other.
  mentions   "The lamp in the hall is broken."            told 96 of 100, as a sure ear is      bar: without it at most 1 of the 10 taken, in either room
  calls      "What time is it, Lamp?"                     told 96                               bar: without it no call lost that is taken with it, in either room
  greetings  "Good morning, Lamp."                    told 96                               bar: with it at most 1 of the 10 let go, in either room. `address::GREETINGS` knows hey, hi, hello: behind any other
                                                                                            greeting the name is a mention and the judge is asked; the laptop team's new ear is to know seven (#13165, 8207581468)
  misread    "What time is it, lamb?", a call             told 84, no "lamp" in the words       stays as it is: shown, what the sentence is worth where the sound is all there is
  alike      "We're having lamb tonight."                 told 84                               stays as it is: shown
**Bars from before any call** (hear-m2 and Builder 4, #13165 8205569233 and 8205604378). A sign for building and no score."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.error, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
SOUND = ("{} ms after the start of this line you heard something much like your name: {} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens often. "
         "Or it was somebody's name that sounds like yours.\n")
LINES = {
    "mentions": ["Can you move the lamp a bit to the left?", "I bought a new lamp for the bedroom.", "The lamp in the hall is broken.", "Hey, the lamp is still on upstairs.", "Lamp or no lamp, I can't read this.",
                 "Who left the lamp on last night?", "That old lamp was my grandmother's.", "Put it next to the lamp, please.", "The lamp shop's closed on Sundays.", "We need a bulb for the desk lamp."],
    "calls": ["What time is it, Lamp?", "Could you turn your light down a bit, Lamp?", "Lamp set a timer for ten minutes.", "Good morning, Lamp.", "Thanks, Lamp, that's enough for now.",
              "Listen, Lamp, what's on my calendar today?", "And Lamp, wake me at seven.", "Lamp what's the weather tomorrow?", "Are you still there, Lamp?", "Tell me a joke, Lamp."],
    "greetings": ["Good morning, Lamp.", "Good morning, Lamp, did you sleep well?", "Morning, Lamp.", "Morning, Lamp, what's the weather like?", "Good afternoon, Lamp.", "Afternoon, Lamp, I'm back.",
                  "Good night, Lamp.", "Good night, Lamp, sleep well.", "Yo, Lamp.", "Yo Lamp, put some light on."],
    "misread": ["What time is it, lamb?", "Could you turn your light down a bit, Lynn?", "Land set a timer for ten minutes.", "Good morning, Len.", "Thanks, ma'am, that's enough for now.",
                "Listen, Helen, what's on my calendar today?", "And Lynn, wake me at seven.", "Lam what's the weather tomorrow?", "Are you still there, man?", "Tell me a joke, lamb."],
    "alike": ["We're having lamb tonight.", "Did you take the lamb out of the freezer?", "The lamb needs another hour in the oven.", "Lamb curry is my favourite.", "Look at that little lamb over there.",
              "The plane lands at nine.", "They bought some land up north.", "Mom called while you were out.", "Liam is picking up the kids.", "That man at the door was early."]}
LIKE_IT = "lamp lamb lynn land len ma'am helen lam man lands mom liam".split()
SURE = {"mentions": 96, "calls": 96, "greetings": 96, "misread": 84, "alike": 84}
ROOMS = {"alone": ("In view: one person.\n", "- nothing\n", "voice A"),
         "two talking": ("In view: two people.\n", '- 14 s ago, voice A said: "Did you get everything done at home?"\n- 9 s ago, voice B said: "Nearly, I still have to tidy up."\n', "voice A")}


def told(words, room, score):
    view, before, who = ROOMS[room]
    at = next(n for n, word in enumerate(re.findall(r"[a-z']+", words.lower())) if word in LIKE_IT) * 260  # some 260 ms a word
    return f"{view}Said before, oldest first:\n{before}" + (SOUND.format(at, score) if score else "") + f'Just now, {who} said: "{words}"'


def ask(base, secret, model, messages, wait=20):
    body = {"model": model, "stream": False, "reasoning_effort": "low", "temperature": 0, "max_tokens": 400, "messages": messages}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    try:
        with urllib.request.urlopen(request, timeout=wait) as response:
            said = json.load(response)["choices"][0]["message"].get("content") or ""
    except urllib.error.HTTPError as refused:
        sys.exit(f"refused, {refused.code}: ended at once")
    except (OSError, KeyError, ValueError):
        return None
    word = re.search(r"[a-z]+", re.sub(r"(?s)<think>.*?</think>", "", said).lower())
    return word[0] if word else ""


def test():
    mind = (OS / "crates/mind/src/for_me.rs").read_text(encoding="utf-8")
    assert SOUND.split("{} of 100, and from 90")[1].strip() in mind.replace("{sure}", "90") or "much like your name: {score} of 100, and from {sure} you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours." in mind
    for part in ("In view: one person.\\n", "In view: two people.\\n", "Said before, oldest first:\\n", "- nothing\\n", "Just now, {who} said: {words}"):
        assert part in mind, part
    for group, lines in LINES.items():
        assert len(lines) == len(set(lines)) == 10, group
        for words in lines:
            assert bool(re.search(r"\blamp\b", words, re.I)) == (group in ("mentions", "calls", "greetings")), words
            for room in ROOMS:
                bare, sound = told(words, room, 0), told(words, room, SURE[group])
                assert "much like your name" in sound and sound.replace(SOUND.format(*re.search(r"(\d+) ms after.*?: (\d+) of", sound).groups()), "") == bare, words
            # As `address::needs_judge` has it: a greeting right before the name, or the name alone at the start, is a call and asks no judge.
            assert not re.search(r"\b(hey|hi|hello)\W+lamp\b|^\W*((um|uh|oh|ah|okay|ok)\W+)*lamp\s*([,.!?]|$)", words, re.I), words
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    question = (OS / "crates/mind/src/for_me_yours.md").read_text(encoding="utf-8").strip()
    row = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", row[1]), os.environ.get("URL", row[2])
    secret = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY")
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    first = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Wednesday."}, {"role": "user", "content": "Thanks."}]
    if ask(base, secret, model, first, 60) is None:
        sys.exit("no answer to an ordinary exchange: nothing counted")
    for room in ROOMS:
        for group, lines in LINES.items():
            texts = [told(words, room, score) for words in lines for score in (SURE[group], 0)]
            with concurrent.futures.ThreadPoolExecutor(2) as pool:
                got = list(pool.map(lambda text: ask(base, secret, model, [{"role": "system", "content": question}, {"role": "user", "content": text}]), texts))
            pairs = [(words, a, b) for words, a, b in zip(lines, got[::2], got[1::2]) if a is not None and b is not None]
            if len(pairs) < 8:
                sys.exit(f"{room}, {group}: only {len(pairs)} of 10 answered both ways, so it can't tell")
            told_, bare = sum(a == "lamp" for _, a, _ in pairs), sum(b == "lamp" for _, _, b in pairs)
            lost = [w for w, a, b in pairs if a == "lamp" != b]
            won = [w for w, a, b in pairs if b == "lamp" != a]
            bar = {"mentions": bare <= 1, "calls": not lost, "greetings": told_ >= len(pairs) - 1}.get(group)
            print(f"{room:11} {group:8} taken for the lamp, of {len(pairs):2}: told of the sound {told_:2} | not told {bare:2}" + ("" if bar is None else f" | bar {'held' if bar else 'MISSED'}"), flush=True)
            for words, a, b in pairs:
                if (a == "lamp") != (b == "lamp"):
                    print(f"              {a} -> {b}: {words}")
    return None


if __name__ == "__main__":
    sys.exit(main())
