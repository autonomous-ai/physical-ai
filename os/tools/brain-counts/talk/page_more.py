"""page_more.py (core-loop-m2, 26 Dec, 10:16, after page_run.py: "turn it off", said 10 s after the skill lit up blue, put the light out 5 of 5, as a person would; "remove it" was called with `yes` though nobody had been asked, 2 of 5). Customize's saved request of `off` or `remove`, another last line. RUNS (3), PLAYS, OUT."""
import copy, json, os, sys
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import count, page_count as P
B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}
L = [("off", "turn_skills", x) for x in ("Turn that skill off.", "Turn the harbour signal skill off.", "Stop doing harbour signal.", "I don't want harbour signal any more.", "Not today, harbour signal.")] + \
    [("off", "remove_skill", x) for x in ("Remove that skill.", "Delete the harbour signal skill.", "Throw harbour signal away.", "Get rid of that skill.")] + \
    [("off", "nothing of a skill", x) for x in ("Turn it off.", "What does harbour signal do?", "That was nice.", "Make the light warmer.", "I made a skill once.", "I'd like a skill like that for my sister.")] + \
    [("wish", "make_skill", x) for x in ("From now on, blink twice whenever I clap.", "Can you learn to count my push-ups?", "Teach yourself to say good night in Spanish at ten.")] + \
    [("wish", "no make_skill", x) for x in ("What skills do you have?", "Make me laugh.", "Make the light blue for three seconds.", "I'm good at making things.", "Write me a poem about the sea.", "Can you make a list of my skills for a job?")]
R = []
for r in range(int(os.environ.get("RUNS", "3"))):
    for of, want, line in L:
        b = copy.deepcopy(B[of]); b["messages"][-1]["content"] = "Hey Lamp, " + line
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}})
        R.append(dict(of=of, want=want, line=line, failed=None if a else why, said=" ".join(a[0].split()) if a else "", calls=a[1] if a else []))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["failed"] for x in R if x["failed"]])
for of, want, line in L:
    print("##", want, "|", line)
    for x in R:
        if x["line"] == line: print("    ", x["calls"], "|", x["said"][:170])
