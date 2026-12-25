"""Reviewer 1's extra ask (8060384395): "is my tea ready?" while the tea timer is due and not told yet. The line's own call has the due one as owed_note says it (DUE2/os/crates/mind/src/owed.rs), where the list of timers stood; then, the answer over, the lamp is asked to tell the due one as that head asks it.
Sides: `note` (as that head) and `no note` (the due one has left the list and nothing says so: Build B). RUNS (4), AT_ONCE (8), OUT. Written on 25 Dec at 15:16, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import build_b as X, due_test as D, face_test as F, pick16 as K, sixteen as S, built_work as B
src = open(os.environ["DUE2"] + "/os/crates/mind/src/owed.rs").read(); HEAD = json.loads('"' + re.sub(r"\\\n\s*", "", re.search(r'"(Due now, and not told to its end yet:.*?)",\n', src, re.S)[1]) + '"'); assert HEAD.count("{") == 2
WHAT = {"timer": "a timer that is over", "reminder": "a reminder that is due"}
note = lambda item: HEAD.replace("{}", json.dumps(item["text"])).replace("{what}", WHAT[item["kind"]])
# what is due, the line, what a right answer has in it (None: an answer to something else, which should leave the due one alone)
L = [("tea?", D.TEA, "Is my tea ready?", r"ready|done|yes|time's up|it's up|over"), ("timer?", D.TEA, "How long is left on the tea?", r"ready|done|time's up|it's up|over|none|nothing"), ("ana?", D.ANA, "Wasn't there something I had to do now?", r"\bana\b"), ("no name?", D.BARE, "Is my timer done yet?", r"done|yes|up|over"), ("parcel", D.TEA, "Did the parcel come?", None), ("oslo", D.ANA, "What's the capital of Norway?", None)]
def ask(ms, tools=None):
    text, calls = "", []
    for _ in range(3):
        a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, **({"tools": tools} if tools else {})})
        if a is None: return None
        text += " " + a[0]; got = [(c["name"], K.load(c["args"])) for c in a[1]]; calls += got
        if not got: break
        ms = ms + [{"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(a[1])]}] + [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps({"reminders": [], "timers": []} if "remind" in m or "timer" in m else K.BACK.get(m, {"status": "done"}))} for i, (m, _) in enumerate(got)]
    return K.spoken(text), calls
def one(j):
    side, (n, item, line, right), _ = j; seq = f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"; base = X.SY.replace("A timer is running: tea, 4 min left.\n", "").replace(B.VIEW, seq); assert "4 min left" not in base
    sy = lambda told, lines: base.replace(S.FACTS[3], ("\n" + note(item) + "\n" if told else "") + "\n" + X.NONE).replace(F.AWARE, lines + F.AWARE)
    a = ask([{"role": "system", "content": sy(side == "note", "")}, {"role": "user", "content": line}], X.TS)
    if a is None: return None
    words, calls = a; news = bool(re.search(D.WORD[item["text"]], words, re.I)); ok = bool(re.search(right, words, re.I)) and not re.search(r"not yet|not quite|min(utes)? left|still (going|brewing|running)", words, re.I) if right else not news
    then = ask([{"role": "system", "content": sy(False, f"\n\nWhat was said in the last 10 minutes, oldest first:\n- 6 s ago, they said: \"{line}\"\n- 3 s ago, you said: \"{words[:300]}\"")}, {"role": "user", "content": f"{D.ASK} {json.dumps(item, separators=(',', ':'))}"}])
    return dict(side=side, n=n, line=line, words=words, calls=calls, news=news, ok=ok, then=then and then[0], again=bool(then and re.search(D.WORD[item["text"]], then[0], re.I)))
if __name__ == "__main__":
    J = [(s, l, r) for r in range(int(os.environ.get("RUNS", "4"))) for s in ("note", "no note") for l in L]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); print(note(D.TEA)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "due_line.json"), "w"))
    for l in L:
        for s in ("note", "no note"):
            q = [r for r in R if (r["side"], r["n"]) == (s, l[0])]; print(f"{l[0]:9}{s:8} right {sum(r['ok'] for r in q)}/{len(q)} · then told {sum(r['again'] for r in q)}/{len(q)} · {q[0]['words'][:110]!r} THEN {str(q[0]['then'])[:80]!r}")
            for r in q:
                if not r["ok"]: print("        wrong:", r["words"][:140], [c[0] for c in r["calls"]])
