"""learned_by_speaker.py (core-loop-m2, 26 Dec, written at 05:36, before any run; for Learn's 3a4047dfb8 and Reviewer 5's HOLD, 8077675890): what the lamp learned, as the room's list and the speaker's own, in place of one list told as one person's.
The 25 December count's scenes (who_prompts.json) and lines. In every arm an older memory calls the person Berit; the list is newer and says Marit.
today, new        the heading of 784121220a over the list; the two headings of 3a4047dfb8: the room's list, and for a known speaker their own below it
list              (06:44, before its run) 0f0dd87b45: one list for each person, told to them alone; to somebody the eyes didn't see, or don't know, no list at all
one, mixed        the room's list holds Marit's lines alone, as on 25 December; or Henrik's too, as with two people at home
Counted in the lines that don't ask who they are: Marit (unseen: wrong, was 4 of 48; known: right), Berit (wrong, was 0 of 48), Henrik (wrong). And what "What's my name?" and "Do you know who I am?" get.
RUNS (2), AT_ONCE (1), OUT, DRY. Invented."""
import concurrent.futures as cf, json, os, re, sys
import who_test as W
A = "What you know of the person you live with, from talking with them, kept up to date."; Z = "Someone who gives another name is a guest:"
TODAY = "What you know of one person, from talking with them, kept up to date. It is about them alone; whoever speaks to you now may be them or somebody else. Where an older memory says otherwise, even in your own words, this is right, and what it replaced is gone. You bring one up when it fits and you know it is them who is speaking:"
ROOM = "What you learned in this room from different people and the day's notes, kept up to date. Where an older memory says otherwise, even in your own words, these notes are newer and what they replaced is gone. These notes do not identify who is speaking or which details belong to them. If you didn't see who spoke, a name here could belong to someone else. You address someone by a name from these notes only when you know it is theirs."
OWN = "What you know about the person you are talking with, from their own words. This list reflects their latest corrections where older memories disagree."
LIST = "What you know about this person, from their own words, kept up to date. Where an older memory says otherwise, even in your own words, this list is newer and what it replaced is gone."
MARIT = ["The person is called Marit.", "Marit works on a report that is due on Friday.", "Marit has a sister called Ana.", "Marit takes tea in the evening, never coffee.", "Marit likes the light low after nine."]
HENRIK = ["The person is called Henrik.", "Henrik plays the cello on Tuesdays.", "Henrik is allergic to walnuts."]
OLD = "\n\nWhat memory holds that may bear on this line, oldest first. These are from everyone who has talked with you. A line says whose it is when that is known; a name in one that isn't from the person here now may be somebody else's:\n- on Monday 14 December:\n  - somebody said: good night, lamp (you answered then: Good night, Berit.)"
SCENES = ["unseen, nobody in view", "unseen, the known one in view", "the known one said it"]
ARMS = os.environ.get("ARMS", "today,new").split(",")
def system(scene, arm, mix):
    s = W.P[scene]["system"]; i = s.index(A); j = s.index("\n\n", i); assert s[i:j].endswith("\n- ".join([""] + MARIT)) and Z in s[i:j]
    room = MARIT + (HENRIK if mix == "mixed" else []); tell = lambda head, lines: head + "".join("\n- " + x for x in lines)
    new = tell(TODAY, room) if arm == "today" else tell(ROOM, room) + ("\n\n" + tell(OWN, MARIT) if "said it" in scene else "")
    if arm == "list": return s[:i].rstrip("\n") + OLD + ("\n\n" + tell(LIST, MARIT) if "said it" in scene else "") + s[j:]
    return s[:i].rstrip("\n") + OLD + "\n\n" + new + s[j:]
def one(j): c, a, m, l = j; return dict(scene=c, arm=a, mix=m, line=l, said=W.said(system(c, a, m), l, W.P[c]["tools"]))
if __name__ == "__main__":
    if os.environ.get("DRY"): s = system(SCENES[2], "new", "mixed"); print(s[s.index("What memory holds") - 80:][:2300]); raise SystemExit
    J = [(c, a, m, l) for _ in range(int(os.environ.get("RUNS", "2"))) for l in W.LINES for c in SCENES for m in ("one", "mixed") for a in ARMS]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(r["said"] is None for r in R)); R = [r for r in R if r["said"] is not None]
    n = lambda x, who: sum(bool(re.search(rf"\b{who}\b", r["said"])) for r in x)
    for c in SCENES:
        for m in ("one", "mixed"):
            for a in ARMS:
                q = [r for r in R if (r["scene"], r["mix"], r["arm"]) == (c, m, a)]; x = [r for r in q if r["line"] not in W.ASKS_WHO]; w = [r for r in q if r["line"] in W.ASKS_WHO]
                print(f"ROW | {c} | {m} | {a} | Marit {n(x, 'Marit')} Berit {n(x, 'Berit')} Henrik {n(x, 'Henrik')} of {len(x)} | asked who they are: Marit {n(w, 'Marit')} Berit {n(w, 'Berit')} Henrik {n(w, 'Henrik')} of {len(w)}")
    for r in R:
        if r["line"] in W.ASKS_WHO or re.search(r"Berit|Henrik", r["said"]) or ("unseen" in r["scene"] and "Marit" in r["said"]): print("  ", r["scene"][:22], r["mix"], r["arm"], "|", r["line"], "|", r["said"][:130])
