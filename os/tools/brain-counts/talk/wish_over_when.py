"""wish_over_when.py (Stage, 26 Dec): is a wish over, by what they said or by the clock? wish_over.py's 32 lines again, in the
words pai-mind asks now (`over` in memory_requests.json, written by the program itself) and with the time it adds, and wishes
kept until an hour (Reviewer 4 on #12969: nothing else in the lamp ends one).
  back, not     as in wish_over.py: 26 and 25 of 32, 31 and 32 of 32 without the time
  past          its time is over, and the line says nothing of it: yes
  not yet       its time is still to come: no
  everyday      a line that has nothing to do with the wish: no, each time. The question follows every line for as long as a
                wish holds, and nobody is told when it takes one away (Reviewer 6): 0 wrong of 100
RUNS (2), ROWS (a word of the row's name), OUT. One ask at a time. FAKE=1 needs no key: "no" each time."""
import json, os, re
import memory as M
import wish_over as O
NOW = "7:32 in the evening, Sunday 20 December 2026"
Z, P, S, C, W = "Speak to them only when they ask you something", "Talk like a pirate", "Speak Spanish with them", "Call them Captain", "Never tell them about the weather"
PAST = [(f"{Z} until 15:10 on Sunday 20 December.", "What time does the pharmacy close?"), (f"{Z} until 19:30 today, Sunday 20 December.", "Tell me a joke."),
        (f"{P} until 17:00 on Sunday 20 December.", "How do you like my new desk?"), (f"{S} on Saturday 19 December.", "How far away is the moon?"),
        (f"{C} until noon on Sunday 20 December.", "Good evening, Lamp!"), (f"{W} until Friday 18 December.", "I'm going for a walk.")]
YET = [(f"{Z} until 20:10 on Sunday 20 December.", "What time does the pharmacy close?"), (f"{Z} until 7:30 tomorrow morning, Monday 21 December.", "Tell me a joke."),
       (f"{P} until 21:00 on Sunday 20 December.", "How do you like my new desk?"), (f"{S} today, Sunday 20 December.", "How far away is the moon?"),
       (f"{C} until noon on Monday 21 December.", "Good evening, Lamp!"), (f"{W} until Friday 25 December.", "I'm going for a walk.")]
EVERY = """What time is it?|Good morning, Lamp.|Good night.|I'm home.|I'm off to work.|Set a timer for ten minutes.|What's on my calendar today?|Remind me to call the dentist.
How long do I boil an egg?|Turn the light down a bit.|Make it brighter.|Where did I put my keys?|Is it Thursday today?|What's seven times eight?|Did anybody call?|I'm so tired.|Thank you.|That's great!
Never mind.|What?|Say that again.|Okay.|Yes, please.|No, thanks.|I had the best lunch today.|My back hurts from sitting.|Do you know a good film for tonight?|Who wrote The Trial?
Can you see my mug?|What am I holding?|Come look at this.|Put on something calm.|Stop the timer.|How much is left on the timer?|I have a meeting in five minutes.|Mum is coming on Saturday.
The new neighbours are loud.|Do you like cats?|How are you?|What are you doing?|Dance for me.|Nod if you can hear me.|I finished the report!|My boss was awful today.|Tell me a joke.
What does ephemeral mean?|How do you spell rhythm?|Should I bring a coat?|Let's get to work.|I think I'll go to bed early.""".replace("\n", "|").split("|")
WISHES = [f"{Z}.", f"{P}.", f"{S}.", f"{C}.", f"{W}.", "Answer them in one word.", "Never ask them a question back.", "Don't dance when they have a guest."]
EVERYDAY = [(WISHES[(n + turn * 3) % len(WISHES)], line) for turn in range(2) for n, line in enumerate(EVERY)]
ROWS = {"back": ("yes", O.BACK), "not": ("no", O.NOT), "past": ("yes", PAST), "not yet": ("no", YET), "everyday": ("no", EVERYDAY)}
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "2"))):
        for row, (want, lines) in ROWS.items():
            if os.environ.get("ROWS", "") not in row:
                continue
            for wish, line in lines:
                asked = f'What they asked: "{wish}"\nWhat they said now: "{line}"\nIt is now {NOW}.'
                text = "no" if M.FAKE else M.ask([{"role": "system", "content": M.D["over"]}, {"role": "user", "content": asked}])[0]
                R.append(dict(row=row, wish=wish, line=line, want=want, got=re.sub(r"\W", "", text.lower())[:12]))
    json.dump(R, open(os.environ.get("OUT", "wish_over_when.json"), "w"), ensure_ascii=False)
    for row in dict.fromkeys(r["row"] for r in R):
        print(row, "right", sum(r["got"] == r["want"] for r in R if r["row"] == row), "of", sum(r["row"] == row for r in R))
    for r in R:
        if r["got"] != r["want"]: print("  WRONG", r)
