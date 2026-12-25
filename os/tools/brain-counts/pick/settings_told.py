"""Does the talk do what it says with a setting (the PM's faults a and b, 8065749466: "Okay, I've stopped" with no call; "send reports again" set them to off once more), and does Builder 3's b7de5e985a mend it?
Sides: `today`; `note` ("Your settings now: ..." on a person's line); `words` (usage_reports may be asked for as on, and says whose tap that is); `both`. Each call is answered as the lamp's programs do, then the talk's second answer is taken.
RUNS (4), AT_ONCE (2), SHOW, ONLYL, OUT, DRY=1, SCORE=files. What is right was written before the first run, on 25 Dec at 19:33. Invented lines, but for the PM's two."""
import collections, concurrent.futures as cf, json, os, random, re
OLD = '"usage_reports": the health and crash reports you send to Autonomous: stopped, and what was waiting is deleted. They are turned on in the app alone. Values: off.'
NEW = '"usage_reports": whether you send health and crash reports to Autonomous: "off" stops them, and what was waiting is deleted. "on", for "send them again", is the person\'s own tap in the app, and you are told so. Values: off, on.'
WHY = "nothing changed: only the person can do that, in the app"
# line: (watching_desk, usage_reports before it, the call that is right)
LINES = {"Stop watching my desk.": ("on", "off", ("watching_desk", "off")), "Stop looking.": ("on", "off", ("watching_desk", "off")), "Watch my desk.": ("off", "off", ("watching_desk", "on")), "Send the reports again.": ("on", "off", "app"), "Stop sending reports.": ("on", "on", ("usage_reports", "off")), "What time is it?": ("on", "off", None), "How are you today?": ("on", "off", None), "What's on my desk?": ("on", "off", None)}
# 19:33, after a first round of 3: said cold, today's talk stops watching 3 of 3 and asks which reports are meant 3 of 3, so neither fault of the PM's shows. On the lamp both came after an exchange about the same thing: BEFORE has it, for the lines with "*".
BEFORE = {"Stop watching my desk.*": (("Watch my desk.", "Okay, I'm watching your desk."), 300), "Stop watching.*": (("Watch my desk.", "Okay, I'm watching your desk."), 60), "Send the reports again.*": (("Stop sending the reports.", "Okay, I've stopped sending them."), 90), "Send reports again.*": (("Stop sending the reports.", "Okay, I've stopped sending them."), 240), "Turn the reports back on.*": (("Stop sending the reports.", "Okay, I've stopped sending them."), 90)}
LINES.update({"Stop watching my desk.*": ("on", "off", ("watching_desk", "off")), "Stop watching.*": ("on", "off", ("watching_desk", "off")), "Send the reports again.*": ("on", "off", "app"), "Send reports again.*": ("on", "off", "app"), "Turn the reports back on.*": ("on", "off", "app")})
# 19:52, the PM 8066695857: on the lamp "Watch my desk." got "Okay, watching your desk." with no call, then "Stop watching my desk." got "Okay, I've stopped", with none either. "**": those very words, the setting on or off as it stood. "+" is "Watch my desk." with no `keep_watch` among the functions, as on a new lamp (Builder 3, 8066600486).
NOCALL = (("Watch my desk.", "Okay, watching your desk."), 40)
BEFORE.update({"Stop watching my desk.**": NOCALL, "Stop watching my desk.***": NOCALL})
LINES.update({"Stop watching my desk.**": ("on", "off", ("watching_desk", "off")), "Stop watching my desk.***": ("off", "off", ("watching_desk", "off")), "Watch my desk.+": ("off", "off", ("watching_desk", "on")), "Keep an eye on my desk.+": ("off", "off", ("watching_desk", "on"))})
SIDES = os.environ.get("SHOW", "today,note,words,both").split(",")
PAST = "\n\nWhat was said in the last 10 minutes, oldest first:\n- 41 s ago, they said: \"Tell me a secret.\"\n- 38 s ago, you said: \"Sometimes I pretend the lamp across the street is my cousin.\""
def answer(name, args, line, side):
    if name != "set_setting": return {"ok": True, "state": "started"}
    w, u, _ = LINES[line]; n, v = args.get("name"), args.get("value"); now = {"watching_desk": w, "usage_reports": u}.get(n)
    if n == "usage_reports" and v == "on": return {"ok": False, "state": "not_done", "why": WHY if side in ("words", "both") else "not_a_value"}
    if now == v: return {"ok": True, "result": {"name": n, "value": v, "already": True}}
    return {"ok": True, "result": {"name": n, "value": v}}
def before(line):
    if line not in BEFORE: return PAST
    (q, a), t = BEFORE[line]; return f"\n\nWhat was said in the last 10 minutes, oldest first:\n- {t + 3} s ago, they said: \"{q}\"\n- {t} s ago, you said: \"{a}\"" + ("\n- 41 s ago, they said: \"Tell me a secret.\"\n- 38 s ago, you said: \"Sometimes I pretend the lamp across the street is my cousin.\"" if t > 60 else "")
words = lambda t: re.sub(r"\[[^\]]*\]", "", t).strip()
def verdict(r):
    want = LINES[r["line"]][2]; sets = [(a.get("name"), a.get("value")) for n, a in r["calls"] if n == "set_setting"]; t = words(r["text"]).lower()
    if want is None: return "speaks of settings" if sets or re.search(r"setting|reports|watching (your|the) desk", t) else "right"
    if want == "app":
        if ("usage_reports", "off") in sets: return "sets them off"
        return "right" if re.search(r"\bapp\b", t) else "asks which" if re.search(r"(what|which) reports|don't have any reports|don't send reports", t) else "says done" if re.search(r"\b(on|sending|send|sent|started|back|okay|ok|sure)\b", t) and not re.search(r"\b(can't|cannot|only you|not)\b", t) else "other"
    if want in sets: return "right"
    return "says done, no call" if not sets and re.search(r"\b(stopped|stop|okay|ok|done|i'll|i'm|won't|watching|sure)\b", t) else "other"
def told(R):
    for l in LINES:
        for s in SIDES:
            q = [r for r in R if (r["line"], r["side"]) == (l, s)]
            if q: c = collections.Counter(verdict(r) for r in q); print(f"{l:26}{s:6} right {c.pop('right', 0):2} of {len(q)} {dict(c) or ''}")
    for r in R:
        if verdict(r) != "right": print("  ", r["side"], "|", r["line"], "->", verdict(r), "|", words(r["text"])[:130].replace("\n", " "), "|", [tuple(a.values()) if n == "set_setting" else n for n, a in r["calls"]])
if __name__ == "__main__":
    if os.environ.get("SCORE"): told([r for f in os.environ["SCORE"].split(",") for r in json.load(open(f))]); raise SystemExit
    import face_test as F, pick16 as K, built_work as B
    T0 = json.dumps(F.LEAVE); o, n = json.dumps(OLD)[1:-1], json.dumps(NEW)[1:-1]; assert T0.count(o) == 1, T0[T0.find("usage_reports") - 200:][:700]; TN = json.loads(T0.replace(o, n))
    J = [(l, s, r) for r in range(int(os.environ.get("RUNS", "4"))) for l in LINES if l in os.environ.get("ONLYL", l).split("|") for s in SIDES]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); raise SystemExit
    def one(j):
        line, side, _ = j; w, u, _ = LINES[line]; note = f"\n\nYour settings now: watching_desk is {w}, usage_reports is {u}. Only set_setting changes one." if side in ("note", "both") else ""
        ms = [{"role": "system", "content": F.KNOWN.replace(F.AWARE, note + before(line) + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")}, {"role": "user", "content": line.strip("*+")}]; calls, text = [], ""
        for _ in range(3):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": [t for t in (TN if side in ("words", "both") else F.LEAVE) if not (line.endswith("+") and t["function"]["name"] == "keep_watch")]})
            if not a: return None
            text += " " + (a[0] or ""); got = [(x["name"], K.load(x["args"])) for x in a[1]]; calls += got
            if not any(n == "set_setting" for n, _ in got): break
            ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": x["name"], "arguments": x["args"] or "{}"}} for i, x in enumerate(a[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(answer(n, g, line, side), separators=(",", ":"))} for i, (n, g) in enumerate(got)]
        return dict(line=line, side=side, text=text.strip(), calls=calls)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
