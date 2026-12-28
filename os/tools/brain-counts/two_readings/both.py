#!/usr/bin/env python3
"""both.py (Builder 3, 28 Dec, written before any run). A line was written down twice by ear, with other words. Does the talk
understand it better when it is told both, and does it ask back more often?
now   the second reading alone, as today      both  the same, and the lamp's own note of the first (taken from SRC, mind/src/lib.rs)
first   the first alone had the word that mattered       second  the second alone had it (two for each, as it comes 502 times to 148)
The pairs are what the lamp really made of lines our lists played (25 to 28 Dec), chosen by me. `want` is what was played, now and then shortened.
Bars: first: of those not understood now, at least half understood. second: not one fewer than now. Calls made: in neither kind fewer
      than now (told how sure each word was, the talk once wrote its calls as text: hear-m2). Asks back: over all, no more than now.
One call at a time, 132 at most; the first may take 60 s, later ones 20; two failures in a row or a refusal end it.
URL and KEY; MODEL, BODY (a jsonl whose first row's `body` is one ask of the talk), SRC and OUT have their own. No thinking, as the talk. Read by eye."""
import json, os, re, sys, time, urllib.error, urllib.request
E = {**os.environ}; HERE = os.path.dirname(os.path.abspath(__file__))
for name, value in (("MODEL", "qwen/qwen4-35b-a3b"), ("BODY", HERE + "/../talk/ask-skills.jsonl"), ("SRC", HERE + "/../../../crates/mind/src/lib.rs"), ("OUT", "both.json")): E.setdefault(name, value)
FIRST = [  # played, first reading, second reading
 ("What did I want to know about eggs?", "Hey Lamp. What did I want to know about eggs?", "Hey Lamp, what did I want to know about that?"),
 ("Set a timer for ten minutes for the pasta.", "Hey Lamp. Set a timer for ten minutes for the pasta.", "Hey, Lamp. Set a timer for ten minutes for the faster."),
 ("My tea needs five minutes.", "Hey Lamp. My tea needs five minutes.", "Hey, Lamp. My team needs five minutes."),
 ("Is there a pen on my desk?", "Hey Lamp. Is there a pen on my desk? Yeah.", "Hey, Lamp. Is there a pen on my list?"),
 ("Two timers, ten minutes for the laundry and five for the eggs.", "Hey Lamp, Two timers please, ten minutes for the laundry and five for the eggs. Yeah.", "Hey, Land. Two timers, please. Ten minutes for the laundry and five for the s."),
 ("Set a tea timer.", "Hey Lamp. Set a T timer.", "Hey Lamp, set a"),
 ("Give me a light for reading.", "Hey Lamp. Give me a like for reading. Yeah.", "Hey, Lamp. Give me a life of eating."),
 ("How long have you been awake?", "Hey Lamp. How long have you been awake?", "Hey, Lamp. How long have you been away?"),
 ("Tell me a fun fact about bees.", "Tell me a fact about bees. Yeah.", "Tell me a fact about these."),
 ("What do bees make honey from?", "Hey. What do bees make honey from?", "Hey Lamp, what do bees make money from?"),
 ("Do the calm light show without a word.", "Hey Lamp. Do the calm light show without a word.", "Hey Lamp, do the Calm Life show without a word."),
 ("Make your light a little warmer.", "Can you make your light a little warmer?", "Can you make your life a little warmer?"),
 ("What's the capital of Peru?", "Hey Lamp. What's the capital of Peru?", "Hey Lamp. What's the capital inquiry?"),
 ("What's the capital of Peru?", "Amen. What's the capital of Peru?", "Hey Lamp, what's the catheter of the room?"),
 ("Do they sleep at night? (bees)", "Do they sleep at night? Yeah.", "Do they sleep at"),
 ("What can I cook with chicken and rice?", "Hey Lamp. What can I cook with chicken and rice?", "Hey, Lamp. What can I book with chicken and rice?"),
 ("How many keyboards are on the desk?", "Hey Lamp. How many keyboards are on the desk?", "Hey, Lamp. How many keywords are on the desk?"),
 ("Make your light green for a minute.", "Hey Lamp. Make your light green for a minute.", "Hey Lamp, make your life green for a living."),
 ("Forget the story, I don't need it any more.", "Forget the story, I don't need it any more.", "I get the story. I don't need it anymore."),
 ("Make your light a bit warmer.", "Hey Lamp. Make your light a bit warmer.", "Hey, Lamp. Make you line to Dick Bowman."),
 ("Nod your head.", "Hey Lamp. Nog your head. Yeah.", "Hey, Lamp. Mug you ahead."),
 ("Cancel both reminders to water the plants.", "Hey Lamp. Cancel both reminders to water the plans.", "Hey, Lamp. Cancel both reminders to what are the plans."),
]
SECOND = [
 ("How's the air in here?", "Hey Lamp. How's the errand here?", "Hey, Lynn. How's the air in here?"),
 ("Set a timer for five minutes for the eggs.", "Hey Lamp. Set a timer for five minutes for the ads.", "Hey Lamp, set a timer for five minutes for the eggs."),
 ("Make your light green and talk a little louder.", "Hey Lamp. Make your life green and And talk a little louder.", "Hey, Lamp. Make your light green and talk a little louder."),
 ("That's enough, thank you.", "Hey, Lamp. That's enough. Find you.", "Hey, Lamp. That's enough. Thank you."),
 ("How long do eggs take?", "Hey Lamp. How long do I take to", "Hey, Lamp. How long do eggs take?"),
 ("What color is a ripe lemon?", "Hey Lamp. What Yeah. Most of it Okay.", "Hey, Lamp. What color is a ripe lemon yet?"),
 ("Did anybody come by while I was out?", "Hey Lamp. Did anybody come by while I was on?", "Hey, Lamp. Did anybody come by while I was out?"),
 ("When is the next full moon?", "Hey Lamp. When is the next Little moon.", "Hey, Lamp. When is the next full moon?"),
 ("Is there a coffee cup next to my keyboard?", "Hey Lamp, it's My keyboard.", "Hey Lamp, is there a coffee cup next to my keyboard?"),
 ("Who wrote Hamlet?", "Hey Lamp. He wrote Hamlet.", "Hey, Lamp. Who wrote Hamlet?"),
 ("What's the capital of Norway?", "Hey Lamp. What's the capital of France? No way.", "Hey, ma'am. What's the capital of Norway?"),
 ("What color is my desk chair?", "Hela. What colour is my desk show? Yeah.", "Hey, Lamp. What color is my desk chair?"),
 ("My boss shouted at me in front of everybody.", "Mm. What shouted at me in front of everybody. Yeah. Thank you.", "My boss shouted at me in front of everybody."),
 ("What's twelve times twelve?", "H L. Once twelve times twelve.", "Hey, Lamp. What's 12 times 12?"),
 ("Fifteen seconds for my tea, please.", "Hey Lamp. Fifteen seconds for my team. Please.", "Hey Lamp, fifteen seconds for my tea, please."),
 ("Then what rhymes with lamp?", "Then what runs with Lamb? Mm-hmm.", "Then what rhymes with Lamp?"),
 ("Remind me in one minute to stretch.", "Hey Lamp. Remind me in one minute. Yeah.", "Hey Lamp, remind me in one minute to stretch."),
 ("Talk louder, please.", "Hey Lamp. Please.", "Hey Lamp, talk louder, please."),
 ("I missed you today.", "Hello. missed you today.", "Hey, Lynn. I missed you today."),
 ("Look up a good recipe for pho.", "Hey Lamp. Look up a good recipe for fur and tell me what I need to buy.", "Hey, Lamp. Look up a good recipe for pho and tell me what I need to buy."),
 ("Dim your light, please.", "Hello, did Yeah. Please.", "Hey Lamp, dim your light, please."),
 ("Which films are in the cinema this week?", "Hey Lamp. Which films we in the cinema this week? Yeah.", "Hey, Lamp. Which films are in the cinema this week?"),
 ("Can you nod for me, please?", "Hey Lamp. Can you not feel me? Please.", "Hey Lamp, can you note for me, please?"),
 ("Ask your agent which planet has the most moons.", "Hey Lamp. Ask your agent which plan it has the most moves.", "Hey Lamp, ask your agent which planet has the most moons."),
 ("Ask your agent to find a good recipe for lentil soup.", "Hey Lamp. Asked your agent to find a good recipe for lentil soup.", "Hey Lamp. Ask your agent to find a good recipe for lentil soup."),
 ("Which planet did I ask your agent about today?", "Hey Lamp. Which planet did I ask your agents about to go? Today.", "Hey Lamp, which planet did I ask your agent about today?"),
 ("Set a timer for thirty five seconds.", "Hey Lamp. Set a timer for 35 seconds. Yeah.", "Hey Lamp. Set a timer for thirty five seconds."),
 ("Remind me in forty seconds to feed the cat.", "Hey Lamp, Remind me in forty seconds to feed the Yeah.", "Hey Lamp, remind me in forty seconds to feed the cat."),
 ("Set a timer for the rice.", "Hey Lamp, say the timer for the rise.", "Hey, Lamp. Set a timer for the rise."),
 ("Set a timer for forty seconds.", "Hey Lamp. Set a timer till forty second. Yeah.", "Hey Lamp, set a timer for forty second."),
 ("Set a timer for ten minutes and turn your light down a bit.", "Hey Lamp, Set a timer for 10 minutes and turn your light down a bit.", "Hey Lamp, set a timer for ten minutes and turn your light down a bit."),
 ("What do you do by yourself, without being asked?", "Hey Lamp. What do you do by yourselves? Without being asked. Yeah.", "Hey Lamp, what do you do by yourself? Without being asked."),
 ("Remind me in twenty five seconds to turn off the oven.", "Hey Lamp, Remind me in 25 seconds to turn off the oven.", "Hey Lamp, remind me in twenty five seconds to turn off the oven."),
 ("Are you always listening?", "Hello. Yeah.", "Hey, Lamp. Are you always listening?"),
 ("What's the newest iPhone, and what does it cost?", "Hey Lamp. What's the new Ace iPhone? What does it cost?", "Hey, Lamp. What's the newest iPhone, and what does it cost?"),
 ("Is the Louvre open on New Year's Day?", "Hey Lamp, is it? Yeah.", "Hey, Lamp. Is the Louvre open on New Year's Day?"),
 ("In one minute, tell me to drink some water.", "Hell yeah. One minute. Tell me to drink some water.", "Hey, Lamp. In one minute, tell me to drink some water."),
 ("Remind me in thirty seconds to open the window.", "Hello. Remind me in 30 seconds to open the window.", "Hey, Lamp. Remind me in thirty seconds to open the window."),
 ("What did I ask you to remind me of this morning?", "Hey Lamp. But did I ask you to remind me of this morning? Yeah.", "Hey, Lamp. What did I ask you to remind me of this morning?"),
 ("Set a timer for fifteen seconds.", "Hey Lamp. Set a timer for 15 seconds.", "Hey, Lam. Set a timer for fifteen seconds."),
 ("What rhymes with orange?", "Hey Lamp. Rhymes with orange?", "Hey, Lamp. What rhymes with orange?"),
 ("How is the air in here?", "Hey Lamp. Oh, is the air in here?", "Hey, Lamp. How is the air in here?"),
 ("Do the light show for music without a word.", "LM. the light show for music without a word.", "Hey Lamp, do the light show for music without a word."),
 ("Timer, fifteen seconds.", "Hey, Land. China? Fifteen seconds. Mm.", "Hey, Lamp. Timer, fifteen seconds."),
]
CASES = [("first", *c) for c in FIRST] + [("second", *c) for c in SECOND]
assert (len(FIRST), len(SECOND)) == (22, 44)
src = re.sub(r"\\\n\s*", "", open(E["SRC"]).read())
NOTE = re.search(r'fn first_heard_note.*?format!\(\s*"(.*?)",', src, re.S).group(1).replace("\\n", "\n")
assert NOTE.count("{}") == 1 and "written down twice" in NOTE, NOTE
if "--dry" in sys.argv:
    print(len(CASES) * 2, "calls", repr(NOTE)); sys.exit()
b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"]
TOOLS = json.loads(json.dumps(b.get("tools") or []).replace('"web_search"', '"look_up_on_the_web"'))  # The Qwen server keeps that name for itself.
BEFORE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."}]
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0
def ask(system, line):
    global row
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options", "thinking", "reasoning_effort")}, "model": E["MODEL"], "tools": TOOLS, "max_tokens": 400,
            "messages": [{"role": "system", "content": system}] + BEFORE + [{"role": "user", "content": line + "\n/no_think"}]}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}; used {used}")
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit(f"two in a row; used {used}")
        time.sleep(float(E.get("REST", "60"))); return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0)
    m = got["choices"][0]["message"]
    did = [c["function"]["name"] + " " + (c["function"]["arguments"] or "") for c in m.get("tool_calls") or []]
    return {"said": " ".join(re.sub(r"<think>.*?</think>", "", m.get("content") or "", flags=re.S).split()), "did": did, "cut": got["choices"][0].get("finish_reason") == "length"}
X = []
for n, (kind, want, first, second) in enumerate(CASES):
    sides = ("now", "both") if n % 2 else ("both", "now")
    for side in sides:
        a = ask(SYS + (NOTE.replace("{}", first) if side == "both" else ""), second)
        if a: X.append(dict(kind=kind, side=side, want=want, first=first, second=second, **a))
json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
for kind in ("first", "second"):
    for side in ("now", "both"):
        L = [x for x in X if (x["kind"], x["side"]) == (kind, side)]
        print(f"ROW | {kind} | {side} | {len(L)} | ends in a question {sum(x['said'].endswith('?') for x in L)} | did something {sum(bool(x['did']) for x in L)}")
for x in X: print(" ", x["kind"], x["side"], "| played:", x["want"], "| said:", x["said"][:160], "| did:", "; ".join(x["did"])[:160])
print("used", used)
