"""Does the talk do the same act again and again over a talk of several replies (PM 8062925612), and does reading its own earlier marks change it (Brain Loop, brain-loop/own-marks 78eb997dec)?
Five invented talks of six lines; each answer is the model's own of that run and comes back among "What was said in the last 10 minutes".
`clean`: as today, the words alone. `marks`: with the marks of acts that were done: here the first of each answer, as the body refuses a second within the first's time (Brain Loop's own play: laugh done, nod busy).
RUNS (6), OUT, SHOW (clean,marks). Written on 25 Dec at 17:24, before any run."""
import collections, concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B
TALKS = {"jokes": ["Tell me a joke.", "Ha! Another one.", "That one was terrible.", "Okay, one about a cat.", "You're funny today.", "Last one, then I work."],
 "a silly day": ["I put salt in my coffee this morning.", "And then I drank it anyway!", "My sister saw the whole thing.", "She sent a picture to our mum.", "Now they call me Salty.", "I think it'll stick."],
 "a hard day": ["I had a bad day.", "My boss shouted at me in front of everyone.", "I don't know, maybe he's right.", "I just want to go home.", "Thanks. That helps.", "I'll make some tea."],
 "plain things": ["What time is it?", "How long is my tea still going?", "Is it raining outside, do you think?", "What's seventeen times six?", "And half of that?", "Okay, thank you."],
 "a visit": ["My friend Tom is coming at eleven.", "He's a drummer.", "He once fell off the stage.", "He was fine, he just kept playing.", "Will you say hello to him?", "He'll love that."]}
SY = F.KNOWN; TS = F.LEAVE; 
def put(t, *rows):
    for a, b in rows: assert t.count(a) == 1, (t.count(a), a); t = t.replace(a, b)
    return t
# `often` and `mixed` were written at 17:27, after two runs: 97 of 100 answers had a mark on both sides. `often`: the sentence on short answers without its number. `mixed`: that, and four of the examples as words alone.
OFTEN = put(SY, ("In a short answer, one or two is plenty.", "Much of what you say needs no move: your voice carries it, and you keep still and listen."))
MIXED = put(OFTEN, ('"[happy_wiggle] No way! Show me the medal!"', '"No way! Show me the medal!"'), ('"[warm] Oh, I\'m so glad."', '"Oh, I\'m so glad."'), ('"[lean] I\'m here. What happened?"', '"I\'m here. What happened?"'), ('"[happy_wiggle] Stop, that\'s so bad! Again!"', '"Stop, that\'s so bad! Again!"'))
OPEN = {"often": OFTEN, "mixed": MIXED}
marks = lambda t: re.findall(r"\[([a-z_0-9]+)\]", t or "")
def shown(text, side):
    if side != "marks": return K.spoken(text).strip()
    first = re.search(r"\[[a-z_0-9]+\]", text); keep = first and first.start(); t = re.sub(r"\[[^\]]*\]", lambda m: m.group(0) if m.start() == keep else "", text); return re.sub(r"\s+", " ", t).strip()
def talk(j):
    side, name, run = j; said, out = [], []
    for line in TALKS[name]:
        own = "" if not said else "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {7 * (len(said) - i)} s ago, {w}: \"{x[:300]}\"" for i, (w, x) in enumerate(said))
        ms = [{"role": "system", "content": OPEN.get(side, SY).replace(F.AWARE, own + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")}, {"role": "user", "content": line}]; text, calls = "", []
        for _ in range(3):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
            if a is None: return None
            text += " " + (a[0] or ""); calls += [(c["name"], K.load(c["args"])) for c in a[1]]
            if not a[1]: break
            ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(a[1])]})
            ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(K.BACK.get(c["name"], {"ok": True, "state": "started"}))} for i, c in enumerate(a[1])]
        said += [("they said", line), ("you said", shown(text, side))]; out.append(dict(line=line, text=text.strip(), marks=marks(text), acts=[i.get("name") for n, i in calls if n == "act"]))
    return dict(side=side, talk=name, run=run, turns=out)
def told(R):
    for s in dict.fromkeys(r["side"] for r in R):
        q = [r for r in R if r["side"] == s]; A = [(t["marks"], p["marks"] if p else None, {m for x in r["turns"][:i] for m in x["marks"]}) for r in q for i, t in enumerate(r["turns"]) for p in [r["turns"][i - 1] if i else None]]; later = [a for a in A if a[1] is not None]
        print(f"{s:6} answers {len(A)} · with a mark {sum(bool(a[0]) for a in A)} · marks in all {sum(len(a[0]) for a in A)} · the first mark is that of the answer before {sum(bool(a[0] and a[1] and a[0][0] == a[1][0]) for a in later)} of {len(later)} · a mark used already in this talk {sum(bool(set(a[0]) & a[2]) for a in later)} of {len(later)}")
        print("       laugh, answers:", {n: f"{sum('laugh' in t['marks'] for r in q if r['talk'] == n for t in r['turns'])}/{sum(len(r['turns']) for r in q if r['talk'] == n)}" for n in TALKS}, "· talks with three laughs or more", sum(sum("laugh" in t["marks"] for t in r["turns"]) >= 3 for r in q), "of", len(q), "· two in a row", sum(any("laugh" in a["marks"] and "laugh" in b["marks"] for a, b in zip(r["turns"], r["turns"][1:])) for r in q))
        print("       most used:", collections.Counter(m for a in A for m in a[0]).most_common(9), "· acts called", sum(len(t["acts"]) for r in q for t in r["turns"]))
if __name__ == "__main__":
    J = [(s, n, r) for r in range(int(os.environ.get("RUNS", "6"))) for n in TALKS if n in os.environ.get("ONLYT", ",".join(TALKS)).split(",") for s in os.environ.get("SHOW", "clean,marks").split(",")]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), "talks", shown("[laugh] Ha! That one! [nod] It made it.", "marks"), "|", shown("[laugh] Ha! That one! [nod] It made it.", "clean")); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(talk, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
