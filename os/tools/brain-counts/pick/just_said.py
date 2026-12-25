"""Brain Loop's ask on brain-loop/last-lines (8060939780, 4): a short line right after an answer, with that answer told among the last lines and not told. Does the lamp say the same again?
The talk's own list and prompt as in build_b. `told`: the line and the answer both stand among the last lines; `untold`: the person's earlier line alone, as when the voice hadn't said yet that the answer was over; `no end`: that head's words when nobody has told how much was heard (added at 15:39, after that head was read).
A right answer to a short line doesn't bring the earlier answer's news again; for the last three it should. RUNS (4), AT_ONCE (8), OUT. Written on 25 Dec at 15:34, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import build_b as X, face_test as F, pick16 as K, sixteen as S, built_work as B
TALK = [("What's the capital of Norway?", "Oslo! It's right by the water.", r"oslo"), ("Will it rain tonight?", "Yes, light rain after nine. Take a jacket if you go out.", r"\brain|jacket"), ("How far away is the moon?", "About three hundred and eighty-four thousand kilometers. Far!", r"three hundred|384|kilomet"),
        ("Who painted the Mona Lisa?", "Leonardo da Vinci, about five hundred years ago.", r"leonardo|vinci"), ("Who are you?", "I'm Lamp! I live here on your desk.", r"i'm lamp|i am lamp|live here")]
SHORT = {"noise": ["Mm.", "Uh.", "Huh."], "taken": ["Okay.", "Thanks.", "Oh, nice.", "Right."], "next": ["And you?", "Turn your light down a bit."], "again": ["Sorry, what?", "Say that again?", "What was that?"]}
SIDES = os.environ.get("SIDES5", "told,no end,untold").split(",")
def one(j):
    side, (q, a, news), kind, line, _ = j; own = "\n\nWhat was said in the last 10 minutes, oldest first:" + f"\n- 7 s ago, they said: \"{q}\"" + {"told": f"\n- 2 s ago, you said: \"{a}\"", "no end": f"\n- 2 s ago, you were saying: \"{a}\" (nobody told you yet how much was heard)", "untold": ""}[side]
    sy = X.SY.replace(S.FACTS[3], "\n" + X.NONE).replace(F.AWARE, own + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"); ms = [{"role": "system", "content": sy}, {"role": "user", "content": line}]; text, calls = "", []
    for _ in range(3):
        r = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": X.TS})
        if r is None: return None
        text += " " + r[0]; got = [(c["name"], K.load(c["args"])) for c in r[1]]; calls += got
        if not got: break
        ms.append({"role": "assistant", "content": r[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(r[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(K.BACK.get(n, {"status": "done"}))} for i, (n, _) in enumerate(got)]
    t = K.spoken(text); again = bool(re.search(news, t, re.I)); return dict(side=side, q=q, kind=kind, line=line, text=t, again=again, calls=[c[0] for c in calls])
if __name__ == "__main__":
    J = [(s, t, k, l, r) for r in range(int(os.environ.get("RUNS", "1"))) for s in SIDES for t in TALK for k in SHORT for l in SHORT[k]]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "just_said.json"), "w"))
    for k in SHORT:
        for s in SIDES:
            q = [r for r in R if (r["side"], r["kind"]) == (s, k)]; print(f"{k:6}{s:7} says it again {sum(r['again'] for r in q)} of {len(q)}", [(r["line"], r["text"][:90]) for r in q if r["again"] != (k == "again")][:5])
