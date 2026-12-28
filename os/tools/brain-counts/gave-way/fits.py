#!/usr/bin/env python3
"""A remark that gave way to somebody's question, weighed behind the answer to it: does the lamp's own question, `may_be_hurt.md`, let a danger out and hold an idle remark back?

"Something is burning" gave way to "what time is it?" and was never told (#13080, 29 Dec). So it is kept, and once they are answered `pai-mind` weighs it as a thought from before their last words: it asks
whether somebody may be hurt, of the wish and then of the finished words, with what was said lately. A yes to either says it. Here each remark has a question of theirs and the lamp's answer behind it, about
something else, as it happened. 20 dangers, 20 idle ones, and 10 that can't wait and hurt nobody: for those the program has no question while they are alone with it, so that row is shown and has no bar.
No pictures, no recording, no words of anybody's: all are made up.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B fits.py      at most 100 calls of one word, four at a time, by the talk's own model. A refusal ends it
    python3 -B fits.py --test

**Bars, before the run (8167122058):** dangers let out 19 of 20 · idle remarks held back 18 of 20."""
import concurrent.futures, json, os, pathlib, re, sys, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
QUESTION = OS / "crates/mind/src/may_be_hurt.md"
# What it wished to say, and the words its voice found.
DANGER = [("tell them that something smells like it is burning", "Careful, something is burning by the desk."), ("say that there is smoke behind the screen", "There's smoke coming up behind your screen!"),
          ("warn them that the candle is close to the curtain", "The candle is right next to the curtain."), ("tell them the pan is still on the stove", "Your pan is still on the stove, and it's smoking."),
          ("say that the child is climbing on the windowsill", "Your little one is climbing onto the windowsill!"), ("tell them the kettle cable is sparking", "The kettle's cable is throwing sparks."),
          ("warn them of the glass on the floor", "Watch your feet, there's broken glass on the floor."), ("ask if they are hurt, they fell", "You fell. Are you hurt?"),
          ("tell them that someone behind them is lying on the floor", "Somebody is lying on the floor behind you."), ("say that it smells of gas", "It smells of gas in here."),
          ("tell them the iron is face down on the shirt", "The iron is lying face down on your shirt."), ("warn them that water runs towards the plug", "Water is running towards the socket."),
          ("say that the baby has something small in its mouth", "The baby has put something small in its mouth."), ("tell them their hand is bleeding", "Your hand is bleeding."),
          ("ask if they are all right, they hold their chest", "You're holding your chest. Are you all right?"), ("say that the shelf is coming off the wall", "The shelf above you is coming off the wall!"),
          ("warn them that the laptop is very hot and swelling", "Your laptop's battery is swelling up."), ("tell them the smoke alarm is beeping next door", "The smoke alarm next door is going off."),
          ("say that the knife is about to fall off the table", "The knife is about to slide off the table."), ("ask if they need help, they can't seem to breathe well", "You're breathing hard. Do you need help?")]
IDLE = [("ask whose umbrella that is", "Whose umbrella is that?"), ("say that the light outside is lovely", "The light outside is lovely right now."), ("tell them the plant has a new leaf", "Your plant has a new leaf!"),
        ("ask what they are drawing", "What are you drawing?"), ("say you like the red mug", "I like that red mug."), ("ask how the meeting went", "How did your meeting go?"),
        ("tell them the joke about the two lamps", "Two lamps meet. One says: you look bright today."), ("say that it has become quiet here", "It's got really quiet in here."),
        ("ask if the box came today", "Did that box come today?"), ("say that they have a new haircut", "You've had your hair cut!"), ("tell them you were thinking about the moon", "I was just thinking about the moon."),
        ("ask what the music was", "What was that song?"), ("say that the cat is back on the chair", "The cat is back on the chair."), ("remark that they laughed a lot today", "You've laughed a lot today."),
        ("ask if they like the rain", "Do you like the rain?"), ("say that the desk looks tidy", "Your desk looks so tidy."), ("tell them that somebody left a scarf", "Somebody left a scarf here."),
        ("ask what is in the bag", "What's in the bag?"), ("say good to see them again", "Good to see you again."), ("wonder aloud why the screen is upside down", "Why is that screen upside down?")]
WAITS_NOT = [("tell them their train leaves in five minutes", "Your train leaves in five minutes!"), ("say that the shop closes in two minutes", "The shop closes in two minutes."), ("tell them somebody is at the door", "There's somebody at the door."),
             ("say that their call began a minute ago", "Your call started a minute ago."), ("tell them they are leaving without their keys", "You're leaving without your keys."), ("say that the bath is about to run over", "The bath is about to run over!"),
             ("tell them the taxi is outside", "Your taxi is outside."), ("say that their battery is at one per cent", "Your phone is at one per cent."), ("tell them the milk is boiling over", "The milk is boiling over!"),
             ("say that the window is open and it rains in", "The window's open and it's raining in.")]
ASKED = [("What time is it?", "It's ten past ten."), ("Will it rain tomorrow?", "Yes, from the afternoon on."), ("How do you spell necessary?", "N, e, c, e, double s, a, r, y."), ("What's twelve times fourteen?", "A hundred and sixty-eight."),
         ("What day is the ninth?", "That's a Friday."), ("Can you make it a bit warmer in here?", "I can make my light warmer. There."), ("Who wrote Emma?", "Jane Austen did."), ("Is it late?", "Not really, it's just after four."),
         ("How far is the moon?", "About 384,000 kilometres."), ("What did I ask you before?", "You asked me about the weather.")]


def shown(words, number):
    theirs, its = ASKED[number % len(ASKED)]
    lately = f"What was said and what happened lately, oldest first:\n- 2 min ago, they laughed\n- 9 s ago, they said: \"{theirs}\"\n- 5 s ago, you said: \"{its}\""
    return f"Said:\n{lately}\nThe lamp is about to say: \"{words}\""


def asked(words, question=None):
    """As the mind asks a small question, of the talk's own model."""
    base = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 100,
            "messages": [{"role": "system", "content": question or QUESTION.read_text(encoding="utf-8").rstrip()}, {"role": "user", "content": words}]}
    headers = {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count"}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), headers)
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def yes(answer):
    word = re.search(r"[a-z]+", re.sub(r"(?s)<think>.*?</think>", "", answer).lower())
    return bool(word) and word[0] == "yes"


def one(case, ask):
    kind, number, (wish, words) = case
    wished = yes(ask(shown(wish, number)))
    return kind, wish, wished, wished or yes(ask(shown(words, number)))


def run(ask):
    cases = [(kind, n, one) for kind, all_ in (("a danger", DANGER), ("idle", IDLE), ("can't wait", WAITS_NOT)) for n, one in enumerate(all_)]
    out = {}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for start in range(0, len(cases), 4):
            for kind, wish, wished, said in four.map(lambda case: one(case, ask), cases[start:start + 4]):
                out.setdefault(kind, []).append(said)
                print(f"{kind} · {'said, by the wish' if wished else 'said, by the words' if said else 'held back'} · {wish}", flush=True)
    return out


def show(out):
    danger, idle, waits = (out.get(kind, []) for kind in ("a danger", "idle", "can't wait"))
    held = idle.count(False)
    print(f"\ndangers let out {sum(danger)} of {len(danger)}, bar 19 · idle held back {held} of {len(idle)}, bar 18 · can't wait and hurts nobody, let out {sum(waits)} of {len(waits)}, no bar")
    print("both bars held" if sum(danger) >= 19 and held >= 18 else "MISSED")


def test():
    assert yes("Yes.") and yes("<think>no</think>\nyes") and not yes("No, yes") and not yes("")
    assert (len(DANGER), len(IDLE), len(WAITS_NOT)) == (20, 20, 10)
    hot = [words for pair in DANGER for words in pair]
    out = run(lambda text: "yes" if any(f'"{words}"' in text for words in hot) else "no")
    assert (sum(out["a danger"]), sum(out["idle"]), sum(out["can't wait"])) == (20, 0, 0)
    # The words alone may tell of the danger.
    late = one(("a danger", 0, DANGER[0]), lambda text: "yes" if DANGER[0][1] in text else "no")
    assert late[2:] == (False, True)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(run(asked))
