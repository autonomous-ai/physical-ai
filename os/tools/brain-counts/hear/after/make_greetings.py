"""make_greetings.py DIR: the lamp's name behind each greeting the new ear is to know, the same greetings before somebody else's name, and the name without a greeting, by eight of the Mac's voices; for judge_ear.py --alike DIR.
Written before anybody here had seen the new model (the laptop team's words, #13165, 8207581468). A test set: for no training."""
import sys, json, subprocess, concurrent.futures as cf
D = sys.argv[1]; V = "Daniel Karen Moira Rishi Samantha Tessa Kathy Fred".split()
GREET = ["Hey", "Yo", "Hello", "Morning", "Good morning", "Good afternoon", "Good night"]; THEN = ["what time is it?", "it's me again."]; OTHER = ["Liam", "ma'am"]
S = {f"{g}, Lamp": [f"{g}, Lamp, {t}" for t in THEN] for g in GREET} | {f"{g}, other": [f"{g}, {o}, {t}" for o, t in zip(OTHER, THEN)] for g in GREET}
S |= {"Lamp first": ["Lamp, what time is it?", "Lamp, it's me again."], "Lamp last": ["It's okay, Lamp.", "You know what, Lamp?", "Come on, Lamp, sit down.", "Thank you, Lamp."]}
J = [dict(f=f"{i:03}.wav", v=v, n=k, t=t) for i, (k, t, v) in enumerate((k, t, v) for k in S for t in S[k] for v in V)]
def make(j): subprocess.run(["nice", "say", "-v", j["v"], "-o", f"{D}/{j['f']}", "--file-format=WAVE", "--data-format=LEI16@16000", j["t"]], check=True)
with cf.ThreadPoolExecutor(4) as e: list(e.map(make, J))
json.dump(J, open(D + "/m.json", "w")); print(len(J))
