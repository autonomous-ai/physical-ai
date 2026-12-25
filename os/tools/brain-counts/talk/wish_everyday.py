"""wish_everyday.py (core-loop-m2, 26 Dec, written at 03:46, before any run; Reviewer 6, 8075897177): the ending question is asked after every line for as long as a wish holds. How often does an ordinary line, that has nothing to do with the wish, end it? 0 is right. 104 lines, each with one of eight wishes; the question as counted (wish_over.py, no clock).
RUNS (1), OUT. One ask at a time. Invented."""
import json, os, re
import memory as M
import wish_over as O
LINES = """What time is it?|Set a timer for ten minutes.|Good morning, Lamp.|I'm off to work, see you later.|How do you spell necessary?|Turn the light down a bit.|What's seven times twelve?|I had pasta for lunch.|My sister called last night.|Where did I put my keys?|The bus was late again.|Can you make it a bit warmer?|What's the capital of Peru?|I need to buy milk.|That was a good film.|Remind me to call Tom at five.|I'm so tired today.|How far is the moon?|Did anybody come by?|I think I'll go for a run.
What's on my list today?|My back hurts.|The neighbour has a new dog.|Cancel the timer.|I got the job!|It's my birthday tomorrow.|What does a compiler do?|I can't find my glasses.|Play something calm.|Stop.|Thanks, that helped.|I'm bored.|Tell me a joke.|What did I say this morning?|My tea is cold.|I'm going to bed.|Look over here for a second.|What colour is this?|Is the door closed?|I'll be back in five minutes.
The meeting went well.|I hate Mondays.|We're having guests on Friday.|Do cats dream?|I broke a glass.|How are you?|What's your name?|Are you awake?|I finished the book.|My phone is nearly empty.|Who was that?|I love this song.|Could you light the desk?|That's too bright.|I need five more minutes.|What day is it?|I forgot my umbrella.|The plant needs water.|How old is the universe?|I'm making soup.
Yes.|No, thanks.|Okay.|Hm, let me think.|Never mind.|Really?|Wait a second.|I'm on the phone.|Sorry, what did you say?|You're funny.|Good night, Lamp.|Hello!|I'm home.|Bye!|Hey, look at this.|What do you think?|I don't know.|Maybe later.|That's right.|Not now.
My daughter starts school in autumn.|The heating is off again.|I found a coin on the street.|How do I get wine out of a shirt?|I'll have to work late.|The printer is stuck.|Is it Saturday already?|I'm learning Portuguese.|We went to the lake.|Somebody rang the bell.|I want a holiday.|How long do I boil an egg?|I spilled my coffee.|The cat is on the table.|I need to pay the rent.|What's a good name for a goldfish?|I was thinking about my grandmother.|There's a spider in the bath.|I'm reading about ships.|Let me write this down.
I sent the letter.|Who won the match?|I have a headache.|My shoes are wet.""".replace("\n", "|").split("|")
WISHES = [O.Z, O.P, O.W1, O.S, O.C, O.D, O.N, O.E]
if __name__ == "__main__":
    R = []
    for i, line in enumerate(LINES * int(os.environ.get("RUNS", "1"))):
        wish = WISHES[(i + 3 * (i // len(LINES))) % len(WISHES)]
        for side in ("no clock", "clock"):  # clock: Stage's words in 401399f962 and 405ff72611, with the time
            asked = f'What they asked: "{wish}"\nWhat they said now: "{line}"' + ("\nIt is now 7:32 in the evening, Sunday 20 December 2026." if side == "clock" else "")
            text = M.ask([{"role": "system", "content": M.D.get("over", O.Q) if side == "clock" else O.Q}, {"role": "user", "content": asked}], tools=False)[0]
            R.append(dict(side=side, wish=wish, line=line, got=re.sub(r"\W", "", text.lower())[:12])); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for side in ("no clock", "clock"): x = [r for r in R if r["side"] == side]; print(side, "| ended by an everyday line", sum(r["got"] == "yes" for r in x), "of", len(x), "| neither yes nor no", sum(r["got"] not in ("yes", "no") for r in x))
    for r in R:
        if r["got"] != "no": print("  ", r)
