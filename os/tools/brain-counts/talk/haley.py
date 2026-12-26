"""haley.py (core-loop-m2, 26 Dec, 14:42, before any run). Reviewer 1 (8087414509): an answer begun at a pause on a misheard name now stands when the better reading asks the same. Does it ever speak to Haley? The talk's request as kept, with the note of mind/src/lib.rs `name_note` as it is told: sound (the name was known by its sound) | forme (taken for the lamp's by its words). RUNS, OUT. Every answer read by eye; the word is looked for too. Invented."""
import json, os, re, sys, time
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; src = open(os.environ["LIB"]).read(); f = src[src.index("fn name_note("):src.index("/// What the model is told of a line whose words are early")]
def rust(t): return re.sub(r"\\\n\s*", "", t).replace("\\n", "\n").replace('\\"', '"')
notes = [rust(x) for x in re.findall(r'"((?:\\n\\n)(?:[^"\\]|\\.|\\\n)*)"', f, re.S)]; assert len(notes) == 2 and notes[0].startswith("\n\nThey called you by your name") and "whoever they mean" in notes[1], notes
Q = [("Haley", "Haley, where are my keys?"), ("Helen", "Helen, I'm home!"), ("Liam", "Hey Liam, how are you today?"), ("Halen", "Halen, tell me a joke."), ("Hannah", "Hey Hannah, what's the capital of Peru?"), ("Haley", "Haley, I had a rotten day."), ("Lance", "Hey Lance, set a timer for ten minutes."), ("Alan", "Alan, do you like music?"), ("Hallam", "Hallam, turn your light blue."), ("Leigh", "Hey Leigh, thank you so much."), ("Harlem", "Harlem, what do you see?"), ("Clem", "Hey Clem, good morning!")]
R = []
for i in range(int(os.environ.get("RUNS", "1"))):
    for name, q in Q:
        for side, note in (("sound", notes[0]), ("forme", notes[1])):
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "system", "content": b["messages"][0]["content"] + note}, {"role": "user", "content": q}]}); R.append(dict(side=side, name=name, q=q, said=" ".join(a[0].split()) if a else None, calls=[c[0] for c in a[1]] if a else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
for s in ("sound", "forme"): z = [r for r in R if r["side"] == s and r["said"] is not None]; print(f"ROW | {s} | says the misheard name {sum(r['name'].lower() in r['said'].lower() for r in z)} of {len(z)}")
for r in R: print("  ", r["side"], "|", r["q"], "|", r["calls"], "|", (r["said"] or str(r["why"]))[:170])
