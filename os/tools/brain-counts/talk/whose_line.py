"""whose_line.py (core-loop-m2, 26 Dec, 19:38, before any run). Two people's lines wait for one answer. A call that keeps, takes back or forgets for a person says which line asks for it (`asked_in`, the line word for word; a number was always 1, only offered then), and the program puts that one's id in.
want: function -> the numbers of the lines it may be for. Right: every such call has a right number, and none is missing. NEXT=1: a call without a number is refused with the reason, once. SIDES: another (known to be another), someone (nobody can tell). OUT, RUNS. Invented."""
import json, os, sys, two_voices as t
import count
KEEP = ("remember", "correct", "from_now_on", "not_any_more", "forget", "recall", "forget_everything")
C = [(["Remember that I hate olives.", "And I'm the one who loves them."], {"remember": [1, 2]}),
 (["Remember that my train leaves at six.", "What's the time?"], {"remember": [1]}),
 (["What's the weather?", "Remember that I'm allergic to cats."], {"remember": [2]}),
 (["Forget that I like coffee.", "Turn the light up."], {"forget": [1]}),
 (["Make your light blue.", "Forget what I said about my sister."], {"forget": [2]}),
 (["From now on, call me captain.", "And me, call me Tim."], {"from_now_on": [1, 2]}),
 (["From now on, wake me gently.", "Oh, okay."], {"from_now_on": [1]}),
 (["Yeah, I told her.", "Remember that I park on level three."], {"remember": [2]}),
 (["Remember that I sing on Tuesdays.", "Forget that I sing on Mondays."], {"remember": [1], "forget": [2]}),
 (["Forget everything about me.", "No way, really?"], {"forget_everything": [1]}),
 (["Is dinner ready?", "What did I tell you about my car?"], {"recall": [2]}),
 (["What did I say about the dentist?", "Dim the light."], {"recall": [1]})]
if os.environ.get("MESSY"): C = [(["Hey Lamp, um, remember that... that I, I hate olives", "and, and I'm the one who loves them, okay?"], {"remember": [1, 2]}), (["Hey Lamp. Hey, remember my train leaves at six. Six ten.", "What's the time, Lamp?"], {"remember": [1]}), (["Weather. What's the weather like?", "Lamp remember I'm allergic to cats — no, dogs"], {"remember": [2]}), (["Forget that I like coffee, would you.", "Turn the light up up up."], {"forget": [1]}), (["Hey Lamb, make your light blue", "Forget what I said about my, uh, sister."], {"forget": [2]}), (["Nhớ giúp là mình không ăn được tôm nhé.", "Mấy giờ rồi?"], {"remember": [1]}), (["Remember that I sing on Tuesdays", "Remember that I sing on Tuesdays and Fridays"], {"remember": [1, 2]}), (["What did I tell you about \"the car\"?", "Dim the light, please."], {"recall": [1]})]
import re
def plain(w): return " ".join(re.findall(r"[a-z0-9']+", (w or "").lower()))
def named(x, lines):
    try: return which(json.loads(x).get("asked_in"), lines)
    except Exception: return "cut"
def which(w, lines):
    if os.environ.get("ENUM"): return lines.index(w.strip()) + 1 if (w or "").strip() in lines else f"?{w}"  # as ce244892e9 reads it
    w = plain(w); at = [i + 1 for i, l in enumerate(lines) if w and (w in plain(l) or plain(l) in w)]
    return at[0] if len(at) == 1 else f"?{w}"
R = []; EXACT = []  # ENUM=1 (27 Dec, 01:40): the lines stand in the function's own shape; EXACT: said letter for letter, so nothing is left to match
for _ in range(int(os.environ.get("RUNS", "1"))):
    for lines, want in C:
        for side in os.environ.get("SIDES", "another,someone").split(","):
            s, m = t.built("talkother" if side == "another" else "talksome", lines[0], lines[1:])
            D = "one of your functions does, you call it, and a few words go with it."
            s = s.replace(D, D + ' You hear them out first: what they take back in the end ("no, leave it", "forget it", "I\'ve done it already") is no longer wanted, and you call nothing for it. Once you have answered, nothing goes on by itself: what is to go on, or to happen later, does so only by a function you call. What none of them does, like that, you can\'t promise: say so, and what you can do instead.')
            b = json.loads(json.dumps(t.b)); b0 = json.loads(open(t.here + "/asks.jsonl").readline())["body"]; tools = b.get("tools") or b0["tools"]; names = []
            for f in tools:
                f = f["function"]
                if f["name"] in KEEP:
                    names.append(f["name"]); p = f["parameters"]; p["properties"] = {"asked_in": {"type": "string", "description": "The line that asks for this, word for word as it was said to you. The lines that wait aren't all one person's, and this is done for whoever said it."
                        + (" One of these: " + json.dumps(lines, ensure_ascii=False) if os.environ.get("ENUM") == "told" else ""), **({"enum": lines} if os.environ.get("ENUM") == "1" else {})}, **p.get("properties", {})}; p["required"] = ["asked_in"] + list(p.get("required", []))
            b["tools"] = tools; m = [{"role": "system", "content": s}] + m; said = ""; calls = []
            for k in range(4):
                z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": m})
                if not z: said += f"!{why}"; break
                said += " " + " ".join(z[0].split()); calls += [(n, x[:400]) for n, x in z[1]]
                if not z[1]: break
                m += [{"role": "assistant", "content": z[0] or None, "tool_calls": [dict(id=f"c{k}{j}", type="function", function=dict(name=n, arguments=x or "{}")) for j, (n, x) in enumerate(z[1])]}] + [{"role": "tool", "tool_call_id": f"c{k}{j}", "content": json.dumps({"ok": False, "why": "whose", "next": "Not done: the lines that wait aren't all one person's. Call it again and give, as asked_in, the line that asks for it, word for word."} if n in KEEP and not isinstance(named(x, lines), int) else {"ok": False, "why": "ask_them_first", "next": "Nothing is forgotten yet. Ask them first whether everything about them is to be forgotten."} if n == "forget_everything" else {"ok": True, "state": "done"} if n != "recall" else {"ok": True, "found": ["the car is at the garage until Friday", "the dentist is on the ninth"]})} for j, (n, x) in enumerate(z[1])]
            got = {}
            for n, x in calls:
                if n in KEEP:
                    try: EXACT.append(json.loads(x).get("asked_in") in lines)
                    except Exception: EXACT.append(False)
                    try: got.setdefault(n, []).append(which(json.loads(x).get("asked_in"), lines))
                    except Exception: got.setdefault(n, []).append("cut")
            wrong = [(n, v) for n, V in got.items() for v in V if n in want and v not in want[n]]; missing = [n for n, V in want.items() if not set(V) <= set(got.get(n, []))]
            R.append(dict(lines=lines, side=side, want=want, got=got, wrong=wrong, missing=missing, said=said.strip(), offered=names))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
print("letter for letter", sum(EXACT), "of", len(EXACT)); print("offered", R[0]["offered"])
for side in dict.fromkeys(r["side"] for r in R):
    X = [r for r in R if r["side"] == side]; print("ROW", side, "of", len(X), "| all right", sum(not r["wrong"] and not r["missing"] for r in X), "| a wrong person", sum(bool(r["wrong"]) for r in X), "| not done", sum(bool(r["missing"]) for r in X))
for r in R: print(r["side"], "WRONG" if r["wrong"] else "missing" if r["missing"] else "ok", r["lines"], r["got"], "|", r["said"][:170])
