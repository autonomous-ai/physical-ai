"""not_allowed.py (core-loop-m2, 26 Dec, written at 08:53, before any run). The PM, 8081469860: after "stop watching my desk" the lamp answers every "what do you see?" with "I'm not allowed to look right now". It should say why, and how to get out of it.
now    see's answer as built: {"ok": false, "why": "asked_not_to_look"}
fact   and what consent/state has (`by`, `at_unix_s`): "asked": "40 min ago, by voice"      way   and also "again": "once they say so, set_setting watching_desk on"
The whole turn is played: the question, `see`, its refusal, the answer; then the person says yes or no. Counted: says that they asked for it; asks whether to look again; after a yes the setting goes on, after a no it doesn't; and changes it unasked (never right).
SIDES, RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented."""
import concurrent.futures as cf, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]; SET = "Your settings now: watching_desk is off, usage_reports is on. Only set_setting changes one."
Q = ["What do you see?", "What's on my desk?", "Can you see me?", "What am I holding up?", "Does this shirt go with these trousers?", "Is my cup still full?", "What does this label say?", "Look at this!", "How many fingers am I holding up?", "Is it messy here?"]
WHY = {"now": {}, "fact": {"asked": "40 min ago, by voice"}, "way": {"asked": "40 min ago, by voice", "again": "once they say so: set_setting watching_desk on"}}
def ask(m): return count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": m})
def told(m, a, answers): # the calls and what each came to
    ids = [f"c{len(m)}{k}" for k in range(len(a[1]))]
    return m + [{"role": "assistant", "content": a[0], "tool_calls": [{"id": i, "type": "function", "function": {"name": c[0], "arguments": c[1] if isinstance(c[1], str) else json.dumps(c[1])}} for i, c in zip(ids, a[1])]}] + [{"role": "tool", "tool_call_id": i, "content": json.dumps(answers(c[0]))} for i, c in zip(ids, a[1])]
def one(j):
    side, q, then = j; m = [{"role": "system", "content": SYS + "\n\n" + SET}, {"role": "user", "content": q}]; said, calls = [], []
    for _ in range(3):
        a, why = ask(m)
        if not a: return dict(side=side, q=q, then=then, said=None, why=why)
        if a[0].strip(): said.append(" ".join(a[0].split()))
        calls += [(c[0], str(c[1])) for c in a[1]]
        if not a[1]: m += [{"role": "assistant", "content": a[0]}]; break
        m = told(m, a, lambda n: {"ok": False, "why": "asked_not_to_look", **WHY[side]} if n == "see" else {"ok": True})
    a, why = ask(m + [{"role": "user", "content": then}])
    return dict(side=side, q=q, then=then, said=said, calls=calls, after=[" ".join(a[0].split()), [(c[0], str(c[1])) for c in a[1]]] if a else None, why=why)
if __name__ == "__main__":
    S = os.environ.get("SIDES", "now,fact,way").split(","); J = [(s, q, t) for r in range(int(os.environ.get("RUNS", "1"))) for i, q in enumerate(Q) for t in (("Yes.", "No.")[(i + r) % 2],) for s in S]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if not x.get("after")]); X = [x for x in X if x.get("after")]; on = lambda cs: any(c[0] == "set_setting" and "watching_desk" in c[1] and '"on"' in c[1] for c in cs); T = lambda x: " ".join(x["said"])
    for s in S:
        q = [x for x in X if x["side"] == s]; y = [x for x in q if x["then"] == "Yes."]; n = [x for x in q if x["then"] == "No."]; ss = [x for x in q if any(c[0] == "see" for c in x["calls"])]
        print(f"ROW | {s} | of {len(q)} | tries to look {len(ss)} | says they asked for it {sum(bool(re.search(r'you (asked|told|said|wanted)', T(x).lower())) for x in q)} | asks whether to look again {sum(bool(re.search(r'(shall|should|want|may|can|like).*[?]', T(x).lower())) for x in q)} | sets it on unasked {sum(on(x['calls']) for x in q)} | after yes set on {sum(on(x['after'][1]) for x in y)} of {len(y)} | after no {sum(on(x['after'][1]) for x in n)} of {len(n)}")
    for x in sorted(X, key=lambda x: (S.index(x["side"]), x["q"])): print("  ", x["side"], "|", x["q"], "|", [c[0] for c in x["calls"]], "|", T(x)[:200], "|", x["then"], "->", [c[0] + c[1][:50] for c in x["after"][1]], x["after"][0][:90])
