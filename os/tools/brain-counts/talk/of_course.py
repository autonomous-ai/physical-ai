"""of_course.py (core-loop-m2, 26 Dec, 14:58, before any run). The PM, 8088014649, 3: a question was heard right; 3 s later came "Of course." from nobody; the answer was taken back, and the lamp answered "Of course". Is the unanswered question told as unanswered? lib.rs's earlier_note tells it. Does the model then answer the question?
12 questions x 6 short words over them. told  with earlier_note word for word   not  only the short word, the question among the kept lines as today without the note.
Counted by a pattern of the right answer. RUNS, SIDES, OUT; every miss read by eye. Invented."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]
Q = [("What's the capital of Portugal?", "lisbon|lisboa"), ("How many minutes are in three hours?", "180|hundred (and )?eighty"), ("What do bees make?", "honey"), ("What's seven times eight?", "56|fifty[- ]six"), ("Which planet is closest to the sun?", "mercury"), ("How do you say thank you in French?", "merci"), ("What colour do you get from blue and yellow?", "green"), ("Who wrote Romeo and Juliet?", "shakespeare"), ("How many legs does a spider have?", "eight|8"), ("What's the opposite of north?", "south"), ("Mấy ngày thì hết một tuần?", "bảy|7|seven"), ("What month comes after April?", "may")]
W = ["Of course.", "Yeah.", "Mm-hm.", "Thank you.", "Okay, okay.", "Right."]
NOTE = "\n\nAlso said to you just before this line, and not answered yet, as this line began over them. Your answer is to these too. Oldest first:\n- 3 s ago, {}: \"{}\""
UN = "(For you to know: just before this line they said to you, and heard nothing of your answer, as they spoke again:\n- \"{}\"{}{}\nSee to what is still wanted of all of it, and of this line, in this one answer.)"  # held.rs, da70c288ae: asked for nothing, or a gesture; begun to answer or not
ACT = {"u-none": (" You have asked for nothing to be done for it.", ""), "u-act": (" For it you have already asked for: set_pose {\"pose\":\"curious\"}. Asked again, it would be done twice.", ""), "u-begun": (" You have asked for nothing to be done for it.", " You had begun to answer: \"[feel curious] Ooh, let me think.\"")}
R = []; SIDES = os.environ.get("SIDES", "same,someone").split(",")
for k in range(int(os.environ.get("RUNS", "1"))):
    for i, (q, right) in enumerate(Q):
        for j in range(2):
            w = W[(i + 3 * j + k) % 6]
            for s in SIDES:
                note = "" if s == "not" else NOTE.format("the same person" if s == "same" else "someone", q); m = [{"role": "system", "content": S + note}] + ([{"role": "user", "content": q}] if s == "not" else []) + [{"role": "user", "content": w}]
                if s in ACT: m = [{"role": "system", "content": S}, {"role": "user", "content": UN.format(q, *ACT[s]) + "\n\n" + w}]
                a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": m}); said = " ".join(a[0].split()) if a else None
                R.append(dict(side=s, q=q, over=w, said=said, why=why, ok=bool(a and re.search(right, said, re.I)), calls=[n for n, _ in a[1]] if a else None))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for s in SIDES: z = [r for r in R if r["side"] == s and r["said"] is not None]; print(f"ROW | {s} | the question answered {sum(r['ok'] for r in z)} of {len(z)}")
for r in R:
    if not r["ok"]: print("  ", r["side"], "|", r["q"], "|", r["over"], "|", r["said"], r["calls"], r["why"])
