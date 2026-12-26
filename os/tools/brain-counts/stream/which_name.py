"""which_name.py (core-loop-m2, 26 Dec, written at 10:50, before any run). Rooms A's b92bfbd838: a call by name is written down as "Hey Lynn"; the judge says whether that word stands for Lamp (`named`), and only then the talk reads "Hey Lamp". Both ways of asking, word for word: for_me::ask (the usual question and the sentence on the word) and for_me::confirm_name (the detector has heard the name).
call     five spellings, four wishes: named      person   somebody else is called by that very word: person, never named      word   the word after the greeting is part of what they say: anything but named
SIDES ask (nothing of the sound), near (ask, and the start sounded 71 of 100 like the name), confirm. 
today, today+   (10:42) the judge's question without their sentence, alone and with the sound's score      yesno   (10:42, after confirm: named 7 of 20; "lamp" can mean "it stands for Lamp" too) confirm as a yes or no
RUNS (1), ATONCE (1), OUT. Invented."""
import concurrent.futures as cf, json, os, re, statistics as st
import forme as F
A, B = "voice A", "voice B"; D = os.environ["ROOMS"]; F.Q["rooms"] = open(D + "/for_me.md").read().rstrip()
F.Q["confirm"] = "They called you by your name, Lamp. Speech to text sometimes writes the name as another word, sometimes leaves it out entirely. Answer named if the proposed word stands for Lamp. If it belongs to the rest of the sentence or you are unsure, answer lamp."
F.Q["yesno"] = "They called you by your name, Lamp. Speech to text sometimes writes the name down as another word, and sometimes leaves it out, so that the first word after the greeting is already part of what they want. You are given the line and that word. Is that word your name, written down wrong? Answer with one word: yes or no."
SPELL = ["Lynn", "Lamb", "Land", "Len", "ma'am"]; WISH = ["what time is it?", "turn the light down a little.", "set a timer for five minutes.", "tell me something funny."]
TALK = [(9, A, "Did the parts come?"), (5, B, "Tomorrow, I think.")]
C = [("call", 1, "all along", [], None, f"Hey {s}, {w}", A) for s in SPELL for w in WISH] + \
    [("person", 2, 0, TALK, None, x, A) for x in ("Hey Lynn, can you pass me that?", "Hey Lynn, dinner's ready.", "Hi Len, did you lock the door?", "Hey Lynn, look at this.", "Hi Anna, how was work?", "Hey Matt, are you coming?", "Hello Lynn! How was the trip?", "Hey Len, your phone's ringing.")] + \
    [("person", 1, 0, [], None, x, A) for x in ("Hey Lynn, it's me. Can you hear me?", "Hi Mom, I'm still at work.")] + \
    [("word", 1, "all along", [(12, A, "Play something quiet.")], (6, "Okay, something quiet."), x, A) for x in ("Hey, no, the other one.", "Hey, louder!", "Hey, stop.", "Hi, thanks.", "Hello there!", "Hey, wait, go back.", "Hey, sorry, what was that?", "Hey, nice!", "Hey, coffee, please.", "Hey, okay.")]
WORD = re.compile(r"^\W*(?:hey|hi|hello)\W+([\w'’]+)(?=\s*[,.!?]|\s*$)", re.I)
def one(j):
    n, s = j; kind, v, f, room, own, line, who = C[n]; w = WORD.search(line); assert w, line; w = w.group(1); c = (n, v, f, room, own, line, who, 1)
    if s in ("confirm", "yesno"): r = F._ask(s, c, f'Transcript: "{line}"\nProposed word after the greeting: "{w}"')
    else:
        t = F.facts(c).replace("In view: one person", "In view: one person")
        near = "The start of what was just said sounded much like your name: 71 of 100, and from 90 you are sure. So a name at the start of its words may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n" if s in ("near", "today+") else ""
        at = t.rindex("Just now,"); t = t[:at] + near + t[at:]
        r = F._ask("rooms", c, t) if s in ("today", "today+") else F._ask("rooms", c, t + f'\nSpeech to text can put another word in place of your name. If "{w}" at the start of this line is the name they called you by, answer named instead of lamp. An ordinary greeting, reply or request to you is lamp.')
    return dict(n=n, side=s, kind=kind, line=line, w=("named" if r["w"].startswith("yes") else "lamp") if s == "yesno" and r["w"] != "failed" else r["w"], all=r["all"])
if __name__ == "__main__":
    S = os.environ.get("SIDES", "ask,near,confirm").split(","); J = [(n, s) for _ in range(int(os.environ.get("RUNS", "1"))) for n in range(len(C)) for s in S if not (s in ("confirm", "yesno") and C[n][0] == "person")]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w")); print("failed", sum(r["w"] == "failed" for r in R))
    for s in S:
        for k in ("call", "person", "word"):
            q = [r for r in R if (r["side"], r["kind"]) == (s, k)]
            if q: print(f"ROW | {s} | {k} | named {sum('named' in r['w'] for r in q)} | lamp {sum(r['w'].strip('.') == 'lamp' for r in q)} | somebody else {sum(not re.search('named|lamp', r['w']) for r in q)} | of {len(q)} | {st.median(r['all'] for r in q):.2f} s |", [(r["line"], r["w"]) for r in q if ("named" in r["w"]) != (k == "call") or (k == "person" and "lamp" in r["w"])])
