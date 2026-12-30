"""make_alike.py DIR: 'lamb' ten times and 'the lamp' said of another lamp ten times, by eight of the Mac's voices, 160 files; for judge_ear.py --alike. Written before anybody here had seen the new model. A test set: for no training."""
import sys, json, subprocess, concurrent.futures as cf
D = sys.argv[1]; V = "Daniel Karen Moira Rishi Samantha Tessa Kathy Fred".split()
S = {"lamb": ["We're having lamb tonight.", "Lamb or chicken, what would you like?", "Did you take the lamb out of the freezer?", "Hey, lamb's on offer this week.", "Look at that little lamb over there.",
              "Mary had a little lamb.", "Lamb curry is my favourite.", "Hey, lamb chops again?", "The lamb needs another hour in the oven.", "Come here, my little lamb."],
     "the lamp": ["Can you move the lamp a bit to the left?", "I bought a new lamp for the bedroom.", "The lamp in the hall is broken.", "Hey, the lamp is still on upstairs.", "Lamp or no lamp, I can't read this.",
                  "Who left the lamp on last night?", "That old lamp was my grandmother's.", "Put it next to the lamp, please.", "Hey, lamp shop's closed on Sundays.", "We need a bulb for the desk lamp."]}
J = [dict(f=f"{i:03}.wav", v=v, n=k, t=t) for i, (k, t, v) in enumerate((k, t, v) for k in S for t in S[k] for v in V)]
def make(j): subprocess.run(["nice", "say", "-v", j["v"], "-o", f"{D}/{j['f']}", "--file-format=WAVE", "--data-format=LEI16@16000", j["t"]], check=True)
with cf.ThreadPoolExecutor(4) as e: list(e.map(make, J))
json.dump(J, open(D + "/m.json", "w")); print(len(J))
