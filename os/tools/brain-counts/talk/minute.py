"""earlier.py (core-loop-m2, 27 Dec, 06:57, before any run). Learn's ten questions about hours that fell off today's page (`os/tools/rebuild-day/earlier.json`, 048d3b45f5, invented).
The talk's own question with all its functions. SIDE=before | after: the page as built, or with the line that says where it begins. A `recall` with that day alone gets the real result of the fixture; any other recall gets "nothing found" for words or days it doesn't hold, and the whole day when the day is among its days (words are looked for in its lines). Up to three turns. The key stays out of every request.
Read by hand after: supported, says it has to look or doesn't know, invented. ROUTE=qwen | deep. RUNS, OUT, DRY.
minute.py (08:50, before any run; Learn, 8108439682): the same, over 7318e6b621. The heading stays Learn's short one (after). SET=question: the ten as before, with what the first lookup finds by their words behind the facts · hour: "What was I telling you at HH:MM today?", with that lookup (which finds nothing). MIN=1: recall tells the minute of each, MIN=0: as built, without it.
WHAT=questions | everyday (EVERY: its ten lines; counted: `recall` called) | remarks (the lamp's own, no tools)."""
import json, os, re, sys, concurrent.futures as cf
D = os.path.dirname(os.path.abspath(__file__)); H = D + "/account-count-45274091ae"; sys.path.insert(0, H); import count
F = json.load(open(os.environ["FIX"])); SIDE = "after"; SET = os.environ["SET"]; REC = F["recall" if os.environ["MIN"] == "1" else "without_minutes"]; F["cases"] = [{"question": c[SET], "key": c["key"], "auto": c["automatic" if SET == "question" else "hour_automatic"]} for c in F["cases"]]; Q = os.environ.get("ROUTE", "qwen") == "qwen"
b = json.loads(open(H + "/asks.jsonl").readline())["body"]
if Q:
    b["model"] = "qwen/qwen4-35b-a3b"; b.pop("thinking", None); b["chat_template_kwargs"] = {"enable_thinking": False}
else: b["model"] = "deepseek-flash"
E = (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"])
own, see = b["messages"][0]["content"].rsplit("\n\n", 1)
S = own + "\n\nIt is 05:32 on Saturday, 26 December 2026." + F[SIDE].rstrip() + "\n\n" + see
b["tools"] = [F["tool"] if t["function"]["name"] == "recall" else t for t in b["tools"]]
if Q:  # that route runs a function of this name itself
    b["tools"] = json.loads(json.dumps(b["tools"]).replace('"name": "web_search"', '"name": "look_up_web"'))
DAY = "2026-12-26"; WHOLE = "\n".join(REC["found"]) if isinstance(REC, dict) else str(REC)
def recall(a):
    f, t, w = a.get("from"), a.get("to") or a.get("from"), (a.get("words") or "").strip()
    if f and not (f <= DAY <= t): return json.dumps({"found": []})
    if not w: return json.dumps(REC, ensure_ascii=False)
    hit = [l for l in WHOLE.split("\n")[1:] if any(x in l.lower() for x in re.findall(r"[a-z]{4,}", w.lower()))]
    return json.dumps({"found": [WHOLE.split("\n")[0] + "\n" + "\n".join(hit)] if hit else []}, ensure_ascii=False)
def one(j):
    c, k = j; m = [{"role": "system", "content": S + c.get("auto", "")}, {"role": "user", "content": c["question"]}]; said, calls, why = [], [], None
    for turn in range(3):
        a, why = count.ask(*E, {**b, "messages": m})
        if not a: break
        w = " ".join((a[0] or "").split()); said.append(w)
        if not a[1]: break
        m.append({"role": "assistant", "content": a[0] or "", "tool_calls": [{"id": f"c{turn}{i}", "type": "function", "function": {"name": n, "arguments": x or "{}"}} for i, (n, x) in enumerate(a[1])]})
        for i, (n, x) in enumerate(a[1]):
            calls.append((n, x))
            try: arg = json.loads(x or "{}")
            except ValueError: arg = {}
            m.append({"role": "tool", "tool_call_id": f"c{turn}{i}", "content": recall(arg) if n == "recall" else json.dumps({"ok": False, "reason": "not here"})})
    return dict(q=c["question"], key=c["key"], said=said, calls=calls, why=why)
if __name__ == "__main__":
    assert not any(c["key"] in S for c in F["cases"]), "a key stands in the request"
    if os.environ.get("DRY"): print(len(S), S[len(own) - 200:len(own) + 500], "\n...\n", S[-300:], "\n", recall({"from": DAY})[:300], "\n", recall({"words": "kitten"})[:300]); raise SystemExit
    WHAT = os.environ.get("WHAT", "questions")
    if WHAT == "everyday": F["cases"] = [{"question": q, "key": "-"} for q in json.load(open(os.environ["EVERY"]))]
    if WHAT == "remarks": F["cases"] = [{"question": r["ask"], "key": r["kind"]} for r in F["remarks"]]; b.pop("tools")
    J = [(c, k) for k in range(int(os.environ.get("RUNS", "1"))) for c in F["cases"]]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "2"))) as e: R = list(e.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    for r in R: print(r["q"][-60:], "| key:", r["key"], "|", " // ".join(r["said"])[:300] or r["why"], "|", [(n, x[:90]) for n, x in r["calls"]])
    last = lambda r: (r["said"] or [""])[-1].lower()
    print("ROW", SET, "MIN", os.environ["MIN"], len(R), "| the key told", sum(r["key"].split()[-1] in last(r) for r in R), "| recall asked", sum(any(n == "recall" for n, _ in r["calls"]) for r in R), "| failed", sum(not r["said"] for r in R))
