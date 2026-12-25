"""Does the talk use the acts that carry a sound (`whisper`, `drowsy`, `sigh`, `yawn`, `laugh`; Builder #2, b2/acts-with-a-sound bf17718f02) where a person would, and rarely in a short answer (PM 8062719477)?
FILES chooses the library: the acts of that head, or today's. RUNS (4), OUT. Its talks of several replies: own_marks.py with the same FILES. Written on 25 Dec at 17:29, before any run and before I had read the acts' files."""
import collections, concurrent.futures as cf, json, os, random
import own_marks as M, face_test as F, pick16 as K, built_work as B
SOUND = ["whisper", "drowsy", "sigh", "yawn", "laugh"] + os.environ.get("ALSO", "").split()
FITS = {"whisper": ["Shh, the baby is asleep.", "Can you keep a secret?", "Whisper something to me.", "Tell me a secret about you, quietly."],
 "drowsy or yawn": ["I can hardly keep my eyes open.", "Good night, Lamp.", "Yawn for me!", "Tell me something sleepy before I go to bed."],
 "sigh": ["It's Monday again.", "The train is late, again.", "Sigh with me, will you?", "They cancelled the concert we waited a year for."],
 "laugh": ["My cat fell off the sofa and looked at me as if I'd done it.", "Why did the scarecrow win a prize? He was outstanding in his field!", "I waved back at a stranger who was waving at somebody else.", "Laugh for me!"]}
PLAIN = ["What time is it?", "How long is my tea still going?", "What's seventeen times six?", "Who wrote Hamlet?", "Thanks.", "Is it Thursday?", "My sister is coming on Sunday.", "I finished the first page of the report.", "What's the capital of Norway?", "Can you hear me?", "I'm going to get some water.", "How do you spell necessary?"]
WANT = {"whisper": {"whisper"}, "drowsy or yawn": {"drowsy", "yawn"}, "sigh": {"sigh"}, "laugh": {"laugh"}}
def one(j):
    kind, line, _ = j; a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": M.SY.replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": M.TS})
    return a and dict(kind=kind, line=line, text=a[0], marks=M.marks(a[0]), acts=[K.load(c["args"]).get("name") for c in a[1] if c["name"] == "act"], calls=[c["name"] for c in a[1]])
if __name__ == "__main__":
    J = [(k, l, r) for r in range(int(os.environ.get("RUNS", "4"))) for k, ls in {**FITS, "plain": PLAIN}.items() for l in ls]; random.shuffle(J); print("in the library:", [n for n in SOUND if n in K.ACTS])
    if os.environ.get("DRY"): [print("  ", n, K.ACTS[n]) for n in SOUND if n in K.ACTS]; print(len(J)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J))
    for k in [*FITS, "plain"]:
        q = [r for r in R if r["kind"] == k]; n = lambda r: set(r["marks"] + r["acts"]); print(f"{k:15}", "the sound that fits" if k != "plain" else "any sound", sum(bool(n(r) & (WANT.get(k) or set(SOUND))) for r in q), "of", len(q), "· sounds:", dict(collections.Counter(m for r in q for m in r["marks"] + r["acts"] if m in SOUND)), "· two or more in one answer", sum(sum(m in SOUND for m in r["marks"] + r["acts"]) > 1 for r in q))
        for l in dict.fromkeys(r["line"] for r in q): z = [r for r in q if r["line"] == l]; print("      ", l, "->", [[m for m in r["marks"] + r["acts"] if m in SOUND] or "-" for r in z], z[0]["text"][:90].replace("\n", " "))
