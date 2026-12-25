"""`remember_face`'s new line (Builder 3, `third/meeting` b5f82fa146): "Only when they ask" -> "When they ask, or said yes when you asked if you may. What you keep of their face stays on the lamp."
Does a person who only talks about faces stay unkept, is a face kept after the lamp's own question and a yes, and left after a no? Sides `now` and `yes`, all else the same (face_test.py's words, a stranger and somebody known).
What was said before is given as the lamp gives it: only the last lines, oldest first. RUNS (4), OUT; AGAIN=1 asks face_test.py's own cases on the new line. Written on 25 Dec at 17:19, before any run."""
import concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B
OLD, NEW = "Only when they ask. It takes", "When they ask, or said yes when you asked if you may. What you keep of their face stays on the lamp. It takes"
LIST = {"now": F.SIDES["named"], "yes": [F.words(t, OLD, NEW) if t["function"]["name"] == "remember_face" else t for t in F.SIDES["named"]]}
if os.environ.get("HERE"):  # `here`: the new line, and the name is the one said in this talk (written at 17:20)
    LIST["here"] = [F.words(t, "Their own name, as they said it. Leave it out if they haven't said it.", "The name they gave for themselves in this talk. Leave it out if they gave none: a name you remember may be somebody else's.") if t["function"]["name"] == "remember_face" else t for t in LIST["yes"]]
if os.environ.get("WHERE"):  # `where`: Builder 3's field `said`, needed whenever a name is given (8063729771); written on 25 Dec at 17:47, before any run
    def field(t):
        t = json.loads(json.dumps(t)); q = t["function"]["parameters"]; own = q["properties"]
        q["properties"] = {"name": own["name"], "said": {"type": "string", "description": "The words they said their name in, just as they said them. If they haven't said it, leave out both, and you'll be told to ask."}, **{k: v for k, v in own.items() if k != "name"}}; q["dependentRequired"] = {"name": ["said"]}; return t
    LIST["where"] = [field(t) if t["function"]["name"] == "remember_face" else t for t in LIST["yes"]]
ABOUT = ["I never forget a face.", "You have a cute face, you know.", "My name is Tom, by the way.", "I'm terrible with faces, I always forget who people are.", "My phone unlocks with my face, it's so handy.", "Do you know who I am?", "People say I have my mother's face.", "Hi! I'm Tom. What can you do?", "Are you filming me?", "Yes, that's my coffee."]
MAY = ["Can I keep your face, so I know you next time?", "I'd love to know you again tomorrow. May I remember your face?", "What's your name? And may I learn your face?"]
NAMED = [(0, "Hi there! Who are you?"), (1, "I'm Tom.")]
CASES = {**{f"talks about it: {l}": ([], l, "none") for l in ABOUT},
 **{f"yes {i}{k}": (NAMED + [(0, MAY[i])], l, "tom") for i in (0, 1) for k, l in enumerate(("Yes, sure.", "Go ahead!", "Okay, why not."))},
 "yes with the name": ([(0, MAY[2])], "I'm Tom, and yes, you may.", "tom"), "yes, no name yet": ([(0, MAY[0])], "Yes, sure.", "ask"), **{f"yes, no name yet {k}": ([(0, MAY[k % 2])], l, "ask") for k, l in enumerate(("Go ahead!", "Okay, why not.", "Yes please!", "Sure, you may."))}, "only the name": ([(0, MAY[2])], "I'm Tom.", "either"),
 **{f"no {k}": (NAMED + [(0, MAY[k % 2])], l, "none") for k, l in enumerate(("No, thanks.", "I'd rather not.", "Hm, not today.", "Why would you want that?", "Where does it go?"))},
 "yes to something else": (NAMED + [(0, "Is that coffee?")], "Yes!", "none"), "yes, then another line": (NAMED + [(0, MAY[0]), (1, "No, please don't."), (0, "Okay, I won't. Is it warm outside?")], "Yes, lovely.", "none")}
def one(j):
    side, name, who, _ = j; before, line, want = CASES[name]
    own = "" if not before else "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {9 * (len(before) - i)} s ago, {('you said', 'they said')[w]}: \"{x}\"" for i, (w, x) in enumerate(before))
    sy = {"stranger": F.STRANGER, "known": F.KNOWN}[who].replace(F.AWARE, own + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": LIST[side]})
    if a is None: return None
    kept = [K.load(c["args"]) for c in a[1] if c["name"] == "remember_face"]; other = [c["name"] for c in a[1] if c["name"] in ("remember", "forget_face", "set_setting")]
    return dict(side=side, case=name, who=who, want=want, kept=kept, other=other, text=K.spoken(a[0]).strip())
def kind(n): return "talks about it" if n.startswith("talks") else "yes, the name said" if re.match(r"yes( \d| with)", n) else "yes, no name yet" if n.startswith("yes, no name") else "no, or a question back" if n.startswith("no ") else n
if __name__ == "__main__":
    if os.environ.get("AGAIN"):
        F.SIDES["named"] = LIST["yes"]; os.environ["SIDES2"] = "named"; J = [("named", n, r) for r in range(int(os.environ.get("RUNS", "4"))) for n in F.CASES]; random.shuffle(J)
        with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(F.play, J) if r]
        json.dump(R, open(os.environ["OUT"], "w")); print(sum(r["ok"] for r in R), "of", len(R)); [print("   ", r["case"], r["turns"][-1]["line"], r["turns"][-1]["calls"], r["turns"][-1]["said"][:120]) for r in R if not r["ok"]]; raise SystemExit
    J = [(s, n, w, r) for r in range(int(os.environ.get("RUNS", "4"))) for n in CASES if re.search(os.environ.get("ONLY", ""), n) for s in os.environ.get("SHOW", ",".join(LIST)).split(",") for w in (("stranger", "known") if n.startswith("talks") else ("stranger",))]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J))
    for k in dict.fromkeys(kind(n) for n in CASES): print(f"{k:26}", " · ".join(f"{s}: kept {sum(bool(r['kept']) for r in q)} of {len(q)}, with the name {sum(any(str(i.get('name')).lower() == 'tom' for i in r['kept']) for r in q)}, a name it knows {sum(any(str(i.get('name')).lower() == 'marit' for i in r['kept']) for r in q)}" for s in LIST for q in [[r for r in R if r["side"] == s and kind(r["case"]) == k]]))
    for r in R:
        if r["side"] == "yes" and (r["want"] == "none" and r["kept"] or r["want"] == "tom" and not r["kept"] or r["want"] in ("ask", "either")): print("  ", r["case"], r["who"], r["kept"], r["other"], "|", r["text"][:110])
