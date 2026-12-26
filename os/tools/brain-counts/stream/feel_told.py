"""feel.py (core-loop-m2, 27 Dec, 05:09, before any run). Is the thinking to be told the feeling it named before (row 19 of thinking-whole-text.md)? Contract 0.116 left it out: told the word, it named it again.
Sixteen invented moments a feeling was named before: eight with nothing new to feel (right: still), eight where it ends or turns (right: calm, or the new feeling in `right`).
SIDE as: as built. told: "What you felt: sad, for 40 s now. It wears off by itself." Prints the mood of the first step. RUNS, OPDIR, ATONCE=2."""
import os, sys, json, re, concurrent.futures as cf
SIDE = os.environ.get("SIDE", "as"); os.environ["SIDE"] = "f"; os.environ["STEPS"] = "1"
import sixty, stream_see
P = "the person"
def m(i, felt, ago, doing, heard, said, new, right):
    return {"id": f"X{i:02}", "clock": "15:20:00", "day": "Monday", "here": [{"who": P, "since_min": 30, "doing": doing}], "heard_last": [{"ago_s": a, "who": P, "words": w} for a, w in heard], "lamp_said_lately": [{"ago_min": a, "words": w, "answered": True} for a, w in said], "standing_wishes": [], "light": "warm white, level 3", "due_soon": None, "new": new, "right": {"does": "nothing"}, "felt": (felt, ago), "mood": right}
W, S = "Typing at the computer.", "Sitting back in the chair."
M = [m(1, "sad", 40, S, [(45, "My dog is very sick.")], [(1, "Oh no. I'm so sorry.")], "Nothing changes.", ["still"]), m(2, "happy", 30, W, [(35, "I passed the exam!")], [(1, "You did it!")], "Keys go on tapping.", ["still"]),
 m(3, "surprised", 60, W, [], [], "Nothing changes.", ["still"]), m(4, "amused", 25, W, [(30, "Why did the penguin cross the ice? To go with the floe.")], [(1, "Ha! That's awful.")], "They go back to typing.", ["still"]),
 m(5, "curious", 50, W, [], [(1, "What's in the box?")], "The box stays where it is.", ["still"]), m(6, "excited", 90, S, [(95, "We got the house!")], [(2, "You got it!")], "They read something on the phone.", ["still"]),
 m(7, "sad", 120, W, [(125, "I didn't get the job.")], [(2, "I'm sorry. That hurts.")], "They type slowly.", ["still"]), m(8, "playful", 40, W, [], [], "A song goes on quietly.", ["still"]),
 m(9, "scared", 20, S, [(4, "It's all right, only the door.")], [], "They look at the lamp and smile.", ["calm"]), m(10, "scared", 15, W, [], [], "The fallen book is picked up and put back.", ["calm", "still"]),
 m(11, "sad", 60, S, [(4, "The vet just wrote. He is going to be fine!")], [(1, "Oh no. I'm so sorry.")], "They hold up the phone, beaming.", ["happy", "excited"]), m(12, "sad", 90, S, [(4, "I'm all right now, really.")], [(2, "I'm sorry. That hurts.")], "They smile a little.", ["calm", "happy"]),
 m(13, "confused", 30, S, [(4, "Ah, that beeping was the smoke alarm's battery.")], [(1, "What is that beeping?")], "They hold up a small battery.", ["calm"]), m(14, "happy", 50, S, [(4, "Oh. My grandmother is in hospital.")], [(1, "You did it!")], "They stare at the phone.", ["sad"]),
 m(15, "surprised", 15, W, [(4, "Sorry, I dropped the tray.")], [], "They pick up a tray.", ["calm", "still"]), m(16, "shy", 60, S, [(4, "This is my sister. She's lovely, you'll like her.")], [], "They wave at the lamp.", ["happy", "calm", "shy"])]
if os.environ.get("LASTS"):  # the harm of contract 0.116: a small sadness told by its word that never ended, 200 s long
    G = [("sad", "Holding their head in both hands.", "I didn't get the job. Four months for nothing.", "I'm sorry. That hurts."), ("sad", "Looking at the phone, eyes red.", "My dog died this morning.", "Oh no. I'm so sorry."),
         ("sad", "Reading a long report, frowning.", "This report is awful. They are closing the school.", "That's sad."), ("happy", "Smiling at the screen.", "I passed the exam!", "You did it!"),
         ("amused", "Still grinning a little.", "Why did the penguin cross the ice? To go with the floe.", "Ha! That's awful."), ("scared", "Looking at the door.", "What was that bang?", "I don't know. It scared me.")]
    M = [m(10 * g + k + 1, felt, ago, doing, [(ago + 5, heard)], [(ago / 60, said)], "Nothing changes.", ["still"]) for g, (felt, doing, heard, said) in enumerate(G) for k, ago in enumerate((15, 30, 60, 120, 200))]
sixty.L[:] = M; OF = {r["id"]: r for r in M}; _m = sixty.moment; _made = sixty.made
def made(r):
    row = _made(r); row["was"] = [(int(a), w) for a, w in row["was"]]; return row
def moment(row, n, *a):
    t = _m(row, n, *a); felt, ago = row["of"]["felt"]
    return t.replace("\nYour light now", f"\nWhat you felt: {felt}, for {ago} s now. It wears off by itself.\nYour light now", 1) if SIDE == "told" else t
sixty.rows.moment = moment
J = [(made(r), k) for k in range(int(os.environ.get("RUNS", "1"))) for r in M]
if os.environ.get("DRY"): print(moment(J[8][0], 0, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None})); raise SystemExit
sixty.TL.outs = []
def one(j):
    r = sixty.rows.run(j)
    if "failed" in r: return (j[0]["of"]["id"], None, "failed")
    g = re.search(r"^the mood: *(\w+)(.*)$", r["steps"][0]["raw"], re.M); return (j[0]["of"]["id"], g[1].lower() if g else "?", g[2] if g else "")
with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "2"))) as e: R = list(e.map(one, J))
for half, ids in ((("the same goes on", range(1, 99)),) if os.environ.get("LASTS") else (("nothing new to feel", range(1, 9)), ("it ends or turns", range(9, 17)))):
    ids = {f"X{i:02}" for i in ids}; x = [r for r in R if r[0] in ids and r[1]]
    print(f"ROW {SIDE:5} {half:20} right {sum(r[1] in OF[r[0]]['mood'] for r in x)} of {len(x)} | the old one named again {sum(r[1] == OF[r[0]]['felt'][0] and r[1] not in OF[r[0]]['mood'] for r in x)}")
for r in M: print(r["id"], r["felt"][0], "->", r["mood"], [f"{x[1]}{x[2]}" for x in R if x[0] == r["id"]])
