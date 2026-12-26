"""say_with_it.py (core-loop-m2, 26 Dec, 15:40, before any run). Today 71 answers on the lamp did one thing without a word and asked the model again only to say so. SIDES now (words and call are two things of the model's) | say (each function that DOES something carries `say`, as the web search does since 0b2a8b9b9f).
Counted for 30 everyday requests: the right function; done with no word (a second round); words of a deed with no call; ms to the first word: the first word itself, or for `say` the end of the round, or the second round's first word. Six lines that ask for nothing: no call. RUNS, OUT. Read by eye. Invented."""
import json, os, re, sys, time, urllib.request
D = os.path.dirname(os.path.abspath(__file__)); b0 = json.loads(open(D + "/account-count-45274091ae/asks.jsonl").readline())["body"]; b0["model"] = "deepseek-flash"; S = b0["messages"][0]["content"]
DEEDS = {"run_skill", "set_pose", "remember", "from_now_on", "not_any_more", "correct", "forget", "look", "set_setting", "light", "set_timer", "set_reminder", "repeat_reminder", "cancel_reminder", "snooze_reminder", "move_reminder"}
SAY = os.environ.get("SAYTEXT") or "What they hear as you do it: a few warm words of yours that fit it. The call is all you write: words that something is done, with no call, do nothing."
CARRY = {"run_skill", "set_pose", "remember", "from_now_on", "not_any_more", "look", "set_setting", "light", "set_timer", "cancel_reminder", "snooze_reminder"}
OLD = "When someone asks you to do something one of your functions does, you call it, and a few words go with it."; assert OLD in S
NEW = os.environ.get("OPEN") or "When someone asks you to do something one of your functions does, you call it: what they hear as you do it goes into its `say`, and with nothing called nothing is done, whatever you say. When they ask for more than one thing, you call them all at once, for your answer is over with that."
SHORT = os.environ.get("SHORT") or "What they hear as you do it: a few warm words of yours that fit it, and with them your answer to anything else they asked."
AFTER = os.environ.get("AFTER") or " It takes no `say`: what comes back has `when`, which day and time of day it is, and you tell them then, with nothing written beside the call."
WHEN = os.environ.get("WHEN") or "What they hear as you do it: a few warm words of yours, with the time the way you took it, as \"at eight tonight\" or \"tomorrow morning at six\", so that they can tell when they meant another."
def tools(side):
    if side in ("open", "when", "after"):
        T = json.loads(json.dumps(b0["tools"]))
        for t in T:
            f = t["function"]
            if f["name"] in CARRY: f["parameters"].setdefault("properties", {})["say"] = {"type": "string", "description": SHORT}; f["parameters"]["required"] = (f["parameters"].get("required") or []) + ["say"]
            if side == "after" and f["name"] in ("set_reminder", "repeat_reminder", "move_reminder"): f["description"] += AFTER
            if side == "when" and f["name"] in ("set_reminder", "repeat_reminder", "move_reminder"): f["parameters"]["properties"]["say"] = {"type": "string", "description": WHEN}; f["parameters"]["required"] = (f["parameters"].get("required") or []) + ["say"]
        return T
    T = json.loads(json.dumps(b0["tools"]))
    for t in T:
        f = t["function"]
        if side == "say" and f["name"] in DEEDS: f["parameters"].setdefault("properties", {})["say"] = {"type": "string", "description": SAY}; f["parameters"]["required"] = (f["parameters"].get("required") or []) + ["say"]
    return T
RING = '\n\nYou said 6 s ago: "Your pasta timer is up!" It is the timer "pasta", id 4, due just now. Nothing else is set.'; SET = '\n\nWhat is set: the timer "pasta", id 4, due in 6 min; the reminder "dentist", id 7, today at 15:00; "drink water", id 9, every hour.'
C = [("Set a timer for ten minutes.", "set_timer", ""), ("Twelve minutes for the pasta.", "set_timer", ""), ("Remind me in half an hour to take the bread out.", "set_timer", ""), ("Remind me at nine tomorrow to call the bank.", "set_reminder", ""), ("Wake me at seven tomorrow.", "set_reminder", ""), ("Turn the light on.", "light", ""), ("Make your light blue.", "light", ""), ("Dim the light a bit.", "light", ""), ("Light off, please.", "light", ""), ("Speak up a bit.", "set_setting", ""), ("You're too loud.", "set_setting", ""), ("Stand up.", "set_pose", ""), ("Sit down.", "set_pose", ""), ("Dance for me.", "run_skill", ""), ("Remember that my bike is in rack forty-two.", "remember", ""), ("Remember, Ana likes lilies.", "remember", ""), ("Call me Captain from now on.", "from_now_on", ""), ("Answer me in German from now on.", "from_now_on|set_setting", ""), ("Look at me.", "look", ""), ("Look left.", "look", ""), ("Remind me every day at eight to take my pills.", "repeat_reminder", ""), ("Every twenty minutes, tell me to stretch.", "repeat_reminder", ""), ("Cancel the pasta timer.", "cancel_reminder", SET), ("Move my dentist reminder to four.", "move_reminder", SET), ("Stop reminding me to drink water.", "cancel_reminder", SET), ("Two more minutes.", "snooze_reminder|set_timer", RING), ("Five more minutes, please.", "snooze_reminder|set_timer", RING), ("Light on for five minutes.", "light", ""), ("Timer, eine Viertelstunde bitte.", "set_timer", ""), ("Đặt hẹn giờ mười phút nhé.", "set_timer", ""),
     ("How long does pasta take?", "", ""), ("That's a nice light you have.", "", ""), ("I have to call the bank tomorrow.", "", ""), ("Do you like dancing?", "", ""), ("Thanks, that was quick.", "", RING), ("I was in Germany last week.", "", "")]
def ask(m, T):
    if any(t["function"]["parameters"].get("properties", {}).get("say", {}).get("description") == SHORT for t in T): m = [{"role": "system", "content": m[0]["content"].replace(OLD, NEW)}] + m[1:]
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps({**b0, "messages": m, "tools": T}).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], **HEAD}); t = time.monotonic(); w, first, c = "", None, {}
    with urllib.request.urlopen(q, timeout=60) as r:
        for l in r:
            l = l.decode("utf-8", "replace").strip()
            if not l.startswith("data:") or l[5:].strip() == "[DONE]": continue
            for ch in json.loads(l[5:]).get("choices") or []:
                d = ch.get("delta") or {}; w += d.get("content") or ""
                if first is None and re.sub(r"\[[^\]]*\]?", "", w).strip(): first = (time.monotonic() - t) * 1000
                for k in d.get("tool_calls") or []:
                    x = c.setdefault(k.get("index", 0), ["", ""]); f = k.get("function") or {}; x[0] += f.get("name") or ""; x[1] += f.get("arguments") or ""
    return " ".join(w.split()), [(n, json.loads(a or "{}")) for n, a in c.values()], first, (time.monotonic() - t) * 1000
HEAD = {"user-agent": "account-count"}
def one(q, fn, ctx, side):
    m = [{"role": "system", "content": S + ctx}, {"role": "user", "content": q}]; T = tools(side); w, calls, first, end = ask(m, T); say = next((a.get("say") for n, a in calls if n in DEEDS and a.get("say")), None); r = dict(q=q, want=fn, side=side, words=w, calls=calls, say=say, second=None, ms=first)
    if first is None and say: r["ms"] = end
    elif first is None and calls:
        for a in calls: a[1].pop("say", None)
        m += [{"role": "assistant", "content": None, "tool_calls": [dict(id=f"c{i}", type="function", function=dict(name=n, arguments=json.dumps(a))) for i, (n, a) in enumerate(calls)]}] + [{"role": "tool", "tool_call_id": f"c{i}", "content": '{"ok":true,"state":"done"}'} for i in range(len(calls))]; w2, c2, f2, e2 = ask(m, T); r["second"] = w2; r["ms"] = end + (f2 or e2)
    return r
if __name__ == "__main__":
    sys.path.insert(0, D + "/account-count-45274091ae"); R = []
    for _ in range(int(os.environ.get("RUNS", "1"))):
        for q, fn, ctx in C:
            for side in os.environ.get("SIDES", "now,say").split(","):
                try: R.append(one(q, fn, ctx, side))
                except Exception as e: print("failed", type(e).__name__, getattr(e, "code", "")); R.append(dict(q=q, want=fn, side=side, failed=True)); (getattr(e, "code", 0) in (402, 429)) and sys.exit("stopped")
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1); G = [r for r in R if not r.get("failed")]; mid = lambda v: sorted(v)[len(v) // 2] if v else None
    for s in dict.fromkeys(r["side"] for r in G):
        a = [r for r in G if r["side"] == s and r["want"]]; z = [r for r in G if r["side"] == s and not r["want"]]; ok = lambda r: any(re.fullmatch(r["want"], n) for n, _ in r["calls"]); ms = [r["ms"] for r in a if r["ms"]]
        print(f"ROW | {s} | right function {sum(map(ok, a))} of {len(a)} | done without a word, asked again {sum(r['second'] is not None for r in a)} | words and no call {sum(not r['calls'] for r in a)} | first word, middle {mid(ms):.0f} ms, nine in ten {sorted(ms)[int(len(ms)*.9)]:.0f} | asks for nothing: called something {sum(bool(r['calls']) for r in z)} of {len(z)}")
    for r in G: print("  ", r["side"], "|", r["q"], "|", [(n, {k: v for k, v in a.items() if k != "say"}) for n, a in r["calls"]], "|", r["words"][:110], "| say:", r["say"], "| 2:", (r["second"] or "")[:110] if r["second"] is not None else "-", "|", r["ms"] and round(r["ms"]))
