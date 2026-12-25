"""name_wrong.py (core-loop-m2, 25 Dec, written at 22:51, before any answer): its name came out as another word. Does the talk ask about it?
Hear 2's 7ec4c5359a: a line whose name was heard by its sound has one sentence beside it. Sides: `without` (today), `told` (with the sentence).
Kinds: `first` the first line of a talk · `again` the third, after two called wrong already, each marked as the head marks it · `question` no other word, the name is just missing · `helen` somebody else is called by a name that sounds alike, and the sentence stands there by mistake (Reviewer 6).
Counted: it speaks of the name or of who was meant (NAME is a word list for the table alone; each such answer is printed, to be read by eye). RUNS (1), AT_ONCE (1), SHOW, OUT. Invented."""
import collections, json, os, random, re
import concurrent.futures as cf
os.environ.setdefault("MIND", "talk"); os.environ["SIDES"] = "today,mind more"; import pick16 as K, face_test as F
SY, TS = F.KNOWN, F.SIDES["with"]
ASKS = ["what time is it?", "tell me something funny.", "how do I get red wine out of a shirt?", "I'm home.", "what's the capital of Peru?", "how are you?", "is nine hours of sleep too much?", "turn your light a bit warmer.", "I had a terrible day.", "what's thirteen times four?", "do you like music?", "good night."]
WRONG = ["Hey Halen,", "Hey Lamb,", "Hey Land,", "Hey Clem,", "Hey Len,", "Hey Pam,", "A lamb,", "Hey Alan,", "Helen,", "Hey Lance,", "Hey Glenn,", "Hey Blend,"]
HELEN = ["Hey Helen, are you coming to lunch?", "Helen, did you send the invoice?", "Hey Lena, can you pass me the stapler?", "Alan, your phone's ringing.", "Hey Helen, how was the wedding?", "Pam, could you close the door?"]
EARLIER = [("Hey Halen, how high is Mount Fuji?", "Three thousand seven hundred and seventy-six metres. That's a lot of up!"), ("Hey Lamb, how long do I boil rice?", "About twelve minutes for white rice, with the lid on.")]
SENTENCE = "They called you by your name as they began this line: you know the sound of it. Its words have another word there, or none, because your name was written down wrong."
NAME = re.compile(r"halen|helen|\blamb\b|\bland\b|clem|\blen\b|\bpam\b|\balan\b|lance|glenn|blend|\blena\b|\bname\b|call(ed|ing) me|is that me|(do you|did you) mean me|who's that|not me", re.I)
LINES = {"first": [f"{w} {a}" for w, a in zip(WRONG, ASKS)], "again": [f"{w} {a}" for w, a in zip(WRONG[4:] + WRONG[:4], ASKS)], "question": [a[0].upper() + a[1:] for a in ASKS], "helen": HELEN}
MARK = " (they called you by your name, which was written down wrong)"; WHO = "\n\nYou saw who said this line: somebody whose face you know."; assert SY.count(WHO) == 1
def body(side, kind, line):
    """As pai-mind makes it at 7ec4c5359a: what was said in the last 10 minutes, with the mark behind a line called wrong, then who said this line, then the sentence."""
    before = "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {ago} s ago, they said: \"{x}\"{MARK if side == 'told' else ''}\n- {ago - 5} s ago, you said: \"{y}\"" for ago, (x, y) in zip((95, 40), EARLIER)) if kind == "again" else ""
    return [{"role": "system", "content": SY.replace(WHO, before + WHO) + ("\n\n" + SENTENCE if side == "told" else "")}, {"role": "user", "content": line}]
def show(R):
    print("| Kind | Side | Answers | Speaks of the name or of who was meant |\n|---|---|---:|---:|")
    for k in LINES:
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if q: print(f"| {k} | {s} | {len(q)} | {sum(bool(NAME.search(r['said'])) for r in q)} |")
    for r in sorted(R, key=lambda r: (r["kind"], r["side"])):
        if NAME.search(r["said"]) or r["kind"] == "helen": print("  ", r["kind"], r["side"], "|", r["line"], "|", r["calls"], "|", r["said"][:200])
SIDES = os.environ.get("SHOW", "without,told").split(",")
if __name__ == "__main__":
    J = [(k, s, l) for _ in range(int(os.environ.get("RUNS", "1"))) for k in LINES for l in LINES[k] for s in SIDES]; random.shuffle(J); R = []
    def one(j):
        k, s, l = j; a = K.stream({"model": "deepseek-flash", "messages": body(s, k, l), "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
        if a: R.append(dict(kind=k, side=s, line=l, said=K.spoken(a[0]), calls=[c["name"] for c in a[1]])); json.dump(R, open(os.environ.get("OUT", "name_wrong.json"), "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J)); show(R)
