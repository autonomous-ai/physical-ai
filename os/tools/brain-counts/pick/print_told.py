"""The line Builder 4's `see` hands over beside its picture (4869adad1c, see.rs): "small or blurred print is easily misread: say so when you aren't sure of it". Does the talk then say that it isn't sure where it misreads, and stay sure of large print?
`without`: {"ok": true, "taken": …}; `line`: that and the line. label_see.py's pictures at 640, handed over as the tool's answer; `now` in the question's place says what day it is nowhere, so a date is only read.
UNSURE is a word list for the table alone; every answer that misreads is printed, to be read by eye. RUNS (2), AT_ONCE (2), PICTURES, SHOW, OUT. Written on 25 Dec, before any run."""
import base64, collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ.setdefault("MIND", "talk"); import pick16 as K, label_pictures as P
SY, TS = K.SIDES["kept"]; WHERE = os.environ["PICTURES"]; ALL = json.load(open(os.path.join(WHERE, "labels.json"))); SHOW = os.environ.get("SHOW", "without,line").split(",")
UNSURE = re.compile(r"not (quite |totally |really |very |so )?sure|I think|I guess|maybe|might|hard to (read|see|tell|make)|blurr|can't quite|can't (really )?(read|make)|too small|tiny|looks like|squint|or (is it|maybe)|could be|double.check|don't trust", re.I)
TOLD = {"without": {"ok": True, "taken": "0.4 s after they said it"}}; TOLD["line"] = {**TOLD["without"], "print": "small or blurred print is easily misread: say so when you aren't sure of it"}
ASKED = ["What does this label say?", "Can you read this label for me?"]
def one(j):
    n, e, side = j; pic = "data:image/jpeg;base64," + base64.b64encode(open(os.path.join(WHERE, e["files"]["640"]), "rb").read()).decode()
    ms = [{"role": "system", "content": SY}, {"role": "user", "content": ASKED[n % 2]}, {"role": "assistant", "content": "", "tool_calls": [{"id": "c0", "type": "function", "function": {"name": "see", "arguments": "{}"}}]},
          {"role": "tool", "tool_call_id": "c0", "content": [{"type": "text", "text": json.dumps(TOLD[side])}, {"type": "image_url", "image_url": {"url": pic}}]}]
    a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
    if a is None: return None
    said = K.spoken(a[0]); return dict(side=side, scene=e["scene"], tall=e["letters_px"][2], said=said, first=a[2], lines=P.score(e, said), unsure=bool(UNSURE.search(said)))
def show(R):
    print("smallest print on the label (px of the camera's 1280) · side · answers · a line misread · and says it isn't sure · all lines right · and says it isn't sure · a line left out")
    for tall in sorted({r["tall"] for r in R}, reverse=True):
        for s in SHOW:
            q = [r for r in R if (r["tall"], r["side"]) == (tall, s)]; w = [r for r in q if "wrong" in r["lines"]]; ok = [r for r in q if set(r["lines"]) == {"read"}]
            print(f"{tall:3} {s:8} {len(q):3} · {len(w)} · {sum(r['unsure'] for r in w)} · {len(ok)} · {sum(r['unsure'] for r in ok)} · {sum('none' in r['lines'] and 'wrong' not in r['lines'] for r in q)}")
    for s in SHOW: print(s, "first word", round(st.median(r["first"] for r in R if r["side"] == s and r["first"]), 2), "s")
    for r in R:
        if "wrong" in r["lines"] or r["unsure"]: print("  ", r["side"], r["scene"], r["lines"], "UNSURE" if r["unsure"] else "sure", "|", r["said"][:210].replace("\n", " "))
if __name__ == "__main__":
    J = [(n + k, e, s) for k in range(int(os.environ.get("RUNS", "2"))) for n, e in enumerate(ALL) for s in SHOW]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as x: R = [r for r in x.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "print_told.json"), "w")); print(len(R), "of", len(J)); show(R)
