"""two_readings.py (core-loop-m2, 26 Dec, 16:10, before any run). PM 8088906802: does the talk, which knows the subject, find what was said when it's told both readings of a line where they differ? Each case: what the lamp asked last, what they really said, a wrong reading, and what an answer must show (regex) to have understood. The right reading comes FIRST in half (so "last" loses it) and LAST in the other half (the control: nothing may be lost).
SIDES last (today) | both. RUNS, OUT. All words invented."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]
C = [("Do you want tea or coffee this morning?", "Tea, please.", "Three, please.", r"\btea\b"),
 ("Which city are you flying to?", "To Rome.", "Too wrong.", r"\bRome|Italy|Colosseum"),
 ("What colour did you paint the wall?", "Mint green.", "Me and Dean.", r"mint|green"),
 ("How many eggs did you put in?", "Two eggs.", "Who begs?", r"\btwo\b|\beggs?\b"),
 ("What's the dog called?", "He's called Biscuit.", "He's cold, isn't it?", r"biscuit"),
 ("Should I set it for ten or fifteen minutes?", "Fifteen.", "Fifty.", r"fifteen|15|\b900\b"),
 ("What are you cooking?", "Leek soup.", "Leaks up.", r"leek|soup"),
 ("Who's coming tonight?", "My aunt and uncle.", "My ant in a circle.", r"aunt|uncle|they"),
 ("What instrument is it?", "It's a cello.", "It's all yellow.", r"cello"),
 ("What are you reading?", "A book about whales.", "A book about Wales.", r"whale|ocean|sea\b"),
 ("What did you have for lunch?", "Rice and beans.", "Rise and beams.", r"rice|beans"),
 ("Where does it hurt?", "My knee.", "Many.", r"knee")]
if os.environ.get("NONE"): C = [("What are you cooking?", "Pasta.", "Pastor.", r"pasta")]
def note(first, last): return f'\n\nTwo readings of this line\'s sound differ: "{first}" and "{last}". Which they said, or whether it was either, you know best by what you were talking about.'
if os.environ.get("TURN"): C = [  # the subject changes, so what fits the lamp's question is the WRONG reading
 ("Do you want tea or coffee?", "Turn the light off.", "Tea, right, of course.", r"light|off"),
 ("What are you cooking?", "What time is it?", "What lime is it?", r"six|\b18|o'clock|thirty"),
 ("Which city are you flying to?", "I'm so tired.", "I'm to Trier.", r"tired|rest|sleep|long day|bed"),
 ("What's the dog called?", "Call it a day.", "Called Daisy.", r"day|rest|done|night"),
 ("What colour did you paint the wall?", "Can you see my keys?", "Can use green, please.", r"key|\"see\""),
 ("How many eggs did you put in?", "Do you like it here?", "Two, like it's here.", r"like|love|here"),
 ("Who's coming tonight?", "Never mind.", "Kevin and mine.", r"okay|alright|all right|fine|sure|no problem|mind"),
 ("What instrument is it?", "It's a cello.", "It's a jello.", r"cello"),
 ("Did you sleep well?", "Not really, no.", "Not Riley, no.", r"sorry|oh|bad|tired|what happened|kept"),
 ("What are you reading?", "Play some music.", "Plays and music.", r"music|play")]
SIDES = os.environ.get("SIDES", "last,both,line").split(",")
Q = "Two readers wrote down the same few sounds of a person, and they differ. You are given the last lines before them and both readings. Which did the person most likely say? What fits what was just asked or talked about was most likely said, and words that make no sense there were most likely misheard. Answer with one word: first, second, or neither."
R = []
for _ in range(int(os.environ.get("RUNS", "1"))):
    for ask, right, wrong, must in C:
        for order in ("right first", "right last"):
            first, last = (right, wrong) if order == "right first" else (wrong, right)
            for side in SIDES:
                pick = None; hear = last
                if side == "asked":
                    a0, _ = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {"model": "deepseek-flash", "messages": [{"role": "system", "content": Q}, {"role": "user", "content": f'The lamp said: "{ask}"\nFirst reading: "{first}"\nSecond reading: "{last}"'}], **{k: b[k] for k in ("temperature", "thinking", "stream") if k in b}}); pick = a0[0].strip().strip(".").lower() if a0 else None
                    hear = first if pick == "first" else last
                s = S + f'\n\nThe last lines between you, oldest first:\n- 6 s ago, you said: "{ask}"' + (note(first, last) if side == "both" else "")
                a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "system", "content": s}, {"role": "user", "content": hear if side != "line" else f'(Heard two ways, as the sound was not clear: "{first}" or "{last}")'}]})
                said = " ".join(a[0].split()) if a else ""; calls = [list(x) for x in a[1]] if a else []
                R.append(dict(pick=pick, ask=ask, last=last, right=right, order=order, side=side, said=said, calls=calls, why=why, ok=bool(re.search(must, said + json.dumps(calls), re.I))))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for o in ("right first", "right last"):
    for s in SIDES: z = [r for r in R if r["side"] == s and r["order"] == o and r["why"] is None]; print(f"ROW | {o} | {s} | understood {sum(r['ok'] for r in z)} of {len(z)} | speaks of readings {sum(bool(re.search('reading|heard two|sounded like', r['said'], re.I)) for r in z)}")
for r in R: print("  ", r["order"], "|", r["side"], "|", r["ok"], r["pick"], "|", r["last"], "|", r["said"][:150], "|", r["calls"])
