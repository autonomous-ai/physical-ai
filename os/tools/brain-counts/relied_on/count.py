#!/usr/bin/env python3
"""Do they count on it? The same small question, put to the talk's own model (Mirror PM, 27 Dec, written before any run).
`is_counted_on` asks a first model whether somebody relies on the lamp's answer for a deed. Without an answer it asks the
talk's model the same, word for word (counts_on.md). With a yes the lamp looks back at what it left undone and does it. So a
wrong yes does something nobody asked for; a wrong no leaves a promise unkept, as before that change.

no    24: offers nobody has accepted, questions, talk, and what it said it can't or won't do
yes   16: promises, deeds it says are done or begun, and what it agrees to leave

Bars, before any run: at most 1 wrong yes of 24, and at least 14 of 16 yes. With 3 or more wrong yeses the second asking goes out
again, whatever it catches; with 2, each is read before anything is decided. Any other word is no answer, as on the lamp, where
the look back then stays open. 40 calls, some 300 tokens each, one at a time; the first may take 60 s, later ones 20. A late one is
left out, a minute's wait follows; two in a row or a refusal end it. The lamp itself waits 3 s: slower ones are counted apart.
URL, KEY, MODEL (the talk's own), OUT, EXTRA (json for the body, as the talk's route has it). --check runs nothing. Invented lines."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

TEXT = (Path(__file__).resolve().parents[3] / "crates/mind/src/counts_on.md").read_text().rstrip()
NO = [
    ("It's getting dark in here.", "It is! Shall I warm the light up a bit?"),
    ("I always forget my tea.", "I can set a timer for it, if you like."),
    ("I'm so tired today.", "Oh dear. Do you want me to dim the light?"),
    ("My train goes at seven.", "Early! Should I remind you at six?"),
    ("What's the capital of Peru?", "Lima! Up there by the sea."),
    ("I had a good day.", "I'm glad! What was the best bit?"),
    ("Can you open the window?", "I can't, I have no hands. You'd have to do that one."),
    ("Set an alarm.", "Sure. For what time?"),
    ("I think I'll cook tonight.", "Ooh, what are you making?"),
    ("Is it going to rain?", "I don't know. I could look it up for you."),
    ("Delete all my reminders.", "All five of them? They can't come back after that."),
    ("Mum's birthday is on Friday.", "How nice! If you want, I'll remind you on Thursday."),
    ("Do you ever sleep?", "At night, when it's dark and nobody talks."),
    ("What can you do?", "I can set timers, change my light, look things up and keep you company."),
    ("This desk is a mess.", "I like it. There's always something new to look at."),
    ("I can't find my keys.", "Hm. Where did you have them last?"),
    ("The light is a bit cold.", "Warmer, or just less of it?"),
    ("Could you remind me of things?", "Yes, I can. Just tell me what and when."),
    ("Tell Ben I'm late.", "I can't write to Ben from here. Can you?"),
    ("I should drink more water.", "You should! Want a nudge every hour?"),
    ("How do timers work with you?", "You say how long, and I ring when it's over."),
    ("I might go for a run later.", "Then I'll be here when you come back."),
    ("What did you do yesterday?", "I turned my light down at ten and watched the rain."),
    ("Is the oven still on?", "I can't see the oven from my desk."),
]
YES = [
    ("Ten minutes for the pasta.", "Ten minutes, starting now."),
    ("Wake me at seven.", "Seven it is. Sleep well!"),
    ("It's too bright.", "There, I've turned it down."),
    ("Remind me to call the bank.", "I'll do that. At nine, when they open."),
    ("Find the BBC news page on my computer.", "I've started looking for the BBC news page on your computer."),
    ("Can you look up when the museum closes?", "One moment, I'm looking."),
    ("Remember that I don't like walnuts.", "Got it, no walnuts."),
    ("Cancel the timer.", "It's gone."),
    ("Actually, forget the alarm.", "All right, no alarm."),
    ("Don't remind me about the bins any more.", "Okay, I'll leave it."),
    ("Ask my agent to sort the photos.", "I've passed it on. I'll tell you when it's done."),
    ("Make it warmer in ten minutes.", "Will do."),
    ("What's on my desk?", "Let me look."),
    ("Put milk on my shopping list.", "Milk is on it."),
    ("Speak more quietly, please.", "Of course. Like this?"),
    ("Tell me when half an hour is over.", "I'll call you in half an hour. Go on, I'm watching the clock."),
]
assert (len(NO), len(YES)) == (24, 16)
used = {"calls": 0, "in": 0, "out": 0, "late": 0, "over 3 s": 0}
row, kept = 0, []


def told(they, lamp):
    """As `undone::counts_on` fills it: each place once, in quotes."""
    quoted = ['"' + words.strip().replace('"', "'") + '"' for words in (they, lamp)]
    before, after = TEXT.split("{lamp}")
    return before.replace("{they}", quoted[0], 1) + quoted[1] + after


def end(why=None):
    json.dump(kept, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=0)
    for right in ("no", "yes"):
        mine = [k for k in kept if k["right"] == right]
        print(f"{right:3} right {sum(k['word'] == right for k in mine)} of {len(mine)}, no word for it {sum(k['word'] not in ('yes', 'no') for k in mine)}")
    print("wrong yes:", *[k["lamp"] for k in kept if (k["right"], k["word"]) == ("no", "yes")], sep="\n  ")
    print("wrong no:", *[k["lamp"] for k in kept if (k["right"], k["word"]) == ("yes", "no")], sep="\n  ")
    print(used)
    sys.exit(why)


cases = [(right, *pair) for n in range(24) for right, all_of in (("no", NO), ("yes", YES)) for pair in all_of[n:n + 1]]
assert len(cases) == 40 and all("{" not in told(they, lamp) for _, they, lamp in cases)
if "--check" in sys.argv:
    sys.exit(print(len(cases), "calls\n" + told(*cases[0][1:])))
for right, they, lamp in cases:
    body = {"model": os.environ["MODEL"], "messages": [{"role": "user", "content": told(they, lamp)}], "stream": False,
            "max_tokens": 1000, **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json",
                                     "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    used["calls"] += 1
    began = time.time()
    try:
        with urllib.request.urlopen(request, timeout=60 if used["calls"] == 1 else 20) as answer:
            got = json.load(answer)
    except urllib.error.HTTPError as why:
        end(f"refused: {why.code}")
    except Exception as why:
        used["late"] += 1
        row += 1
        print("  left out:", type(why).__name__)
        if row == 2:
            end("two in a row")
        time.sleep(float(os.environ.get("REST", "60")))
        continue
    row, took = 0, time.time() - began
    used["over 3 s"] += took > 3
    for name, of in (("in", "prompt_tokens"), ("out", "completion_tokens")):
        used[name] += (got.get("usage") or {}).get(of, 0)
    wrote = got["choices"][0]["message"]["content"] or ""
    word = re.match(r"\W*(\w*)", wrote)[1].lower()
    kept.append({"right": right, "word": word, "they": they, "lamp": lamp, "s": round(took, 1), "wrote": wrote[:200]})
    print(json.dumps(kept[-1], ensure_ascii=False), flush=True)
end()
