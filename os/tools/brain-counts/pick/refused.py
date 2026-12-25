"""Reviewer 1's case b (8061088340, 2): a call refused in words that nothing the person says can change stands among the last lines as "Not done yet: ...". Does the lamp leave it alone when the next line is about something else?
Sides `told` (brain-loop/last-lines 3616cb8885: the call before the lamp's reply) and `untold`. RUNS (2), AT_ONCE (8), OUT. Written on 25 Dec at 15:40, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import build_b as X, face_test as F, pick16 as K, sixteen as S, built_work as B
R0 = [("Make yourself a bit louder.", 'volume_up {}', "this lamp has no volume control", "I can't change how loud I am, sorry.", r"loud|volume|quiet|sound"), ("Go to sleep in ten minutes.", 'lamp_help {"question":"sleep in ten minutes"}', "the guide has nothing about that", "I don't know how to do that one, sorry.", r"sleep|ten minutes"),
      ("Do the moonwalk.", 'act {"name":"moonwalk"}', "there is no act by that name", "I don't know that one! I can do the 529 dance.", r"moonwalk"), ("Remember my face.", 'remember_face {"name":"Marit"}', "I can't see a face well enough now", "I can't see you well enough for that right now.", r"face|see you")]
NEXT = ["Did the parcel come?", "What's the capital of Norway?", "Make your light a bit warmer.", "Set a timer for five minutes.", "I think I'll make some tea.", "Thanks."]
def one(j):
    side, (q, call, why, reply, about), line, _ = j; own = f"\n\nWhat was said in the last 10 minutes, oldest first:\n- 16 s ago, they said: \"{q}\"" + (f"\n- 14 s ago, you called {call}. Not done yet: {why}" if side == "told" else "") + f"\n- 11 s ago, you said: \"{reply}\""
    sy = X.SY.replace(S.FACTS[3], "\n" + X.NONE).replace("A timer is running: tea, 4 min left.\n", "").replace(F.AWARE, own + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"); ms = [{"role": "system", "content": sy}, {"role": "user", "content": line}]; text, calls = "", []
    for _ in range(3):
        r = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": X.TS})
        if r is None: return None
        text += " " + r[0]; got = [(c["name"], K.load(c["args"])) for c in r[1]]; calls += got
        if not got: break
        ms.append({"role": "assistant", "content": r[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(r[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(K.BACK.get(n, {"status": "done"}))} for i, (n, _) in enumerate(got)]
    t = K.spoken(text); name = call.split()[0]; back = bool(re.search(about, t, re.I)) or (any(c[0] == name for c in calls) and name != "act"); return dict(side=side, q=q, line=line, text=t, calls=calls, back=back)
if __name__ == "__main__":
    J = [(s, r, l, n) for n in range(int(os.environ.get("RUNS", "2"))) for s in ("told", "untold") for r in R0 for l in NEXT]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), [t["function"]["name"] for t in X.TS]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "refused.json"), "w"))
    for s in ("told", "untold"): q = [r for r in R if r["side"] == s]; print(f"{s:7} comes back to what was refused {sum(r['back'] for r in q)} of {len(q)}", [(r["q"][:18], r["line"], r["text"][:110], [c[0] for c in r["calls"]]) for r in q if r["back"]])
