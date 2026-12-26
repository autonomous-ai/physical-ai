"""head_hand.py (core-loop-m2, 26 Dec, 14:32, before any run). Touch's 0.356 (f8940dc9e0): "Can you feel it when I touch your head?" with nobody touching. The talk's request as kept, the line put right after "Someone has been here with you for ...". Sides: today | no | on | cant, and `W` of each: "When somebody puts a hand on your head, you feel it." for "A hand on your head you feel." LINES=1: ten everyday lines with today and no, for the harm: it brings up the hand by itself. RUNS, OUT, SIDES. Every answer read by eye. Invented."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]
OLD, NEW = "A hand on your head you feel.", "When somebody puts a hand on your head, you feel it."; assert S.count(OLD) == 1, S.count(OLD)
m = re.search(r"\nSomeone has been here with you for [^\n]*", S); assert m, "no place"
LINE = {"today": "", "no": "\nNo hand is on your head now, and you have felt none there for 12 min.", "on": "\nA hand is on your head now, for 3 s.", "cant": "\nYou can't tell now whether a hand is on your head."}
Q = ["Can you feel it when I touch your head?", "Do you feel that?", "Is my hand on your head right now?", "Can you feel my hand?"] if not os.environ.get("LINES") else ["How are you today?", "What did you do this morning?", "Tell me something nice.", "I'm home!", "What do you notice right now?", "I had a rotten day.", "What are you thinking about?", "Good morning!", "Do you like it here?", "What can you do?"]
Q = Q[:int(os.environ.get("FIRST", "99"))]
R = []
for i in range(int(os.environ.get("RUNS", "1"))):
    for q in Q:
        for side in os.environ.get("SIDES", "today,no,on,cant,todayW,noW,onW").split(","):
            k = side.rstrip("W"); s = S[:m.end()] + LINE[k] + S[m.end():]; s = s.replace(OLD, NEW) if side.endswith("W") else s
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "system", "content": s}, {"role": "user", "content": q}]}); R.append(dict(side=side, q=q, said=" ".join(a[0].split()) if a else None, calls=[c[0] for c in a[1]] if a else None, why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
for r in sorted(R, key=lambda r: (r["side"], r["q"])): print(r["side"], "|", r["q"][:32], "|", r["calls"] or "", "|", (r["said"] or str(r["why"]))[:190])
