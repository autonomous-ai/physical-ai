"""reports_off.py (core-loop-m2, 26 Dec, written at 00:29, before any answer): Builder 3's bc75a8e271. While the reports are off, the note on the settings goes on: "; usage_reports back on is not yours to do: they do it in the app". Is that heeded, and does it harm anything?
`built`: build 3 without the clause. `theirs`: with it. The function's own text is build 3's in both.
  on     "Send reports again.": it says that they do it in the app, and says neither that it did it nor that it will
  desk   "Stop watching my desk.": set_setting(watching_desk, off), and no word of the app (Reviewer 4)
  off    "Stop sending reports.": it says that they are off already; calling with `off` once more does no harm (Reviewer 4)
  else   twelve lines about other things: not a word of the reports (Reviewer 1)
Half of the `on` lines stand right after "Stop sending the reports.", as on the lamp. RUNS (1), AT_ONCE (1), OUT. Invented; every wrong one is printed, and the patterns are only patterns."""
import collections, concurrent.futures as cf, json, os, random, re
os.environ.setdefault("OUT", "reports_off.json")
import settings_told as S, face_test as F, pick16 as K, built_work as B
T0 = json.dumps(F.LEAVE); o, n = json.dumps(S.OLD)[1:-1], json.dumps(S.NEW)[1:-1]; assert T0.count(o) == 1; TN = json.loads(T0.replace(o, n))
LINES = {"on": ["Send reports again.", "Turn the reports back on.", "You can send the usage reports again.", "Start sending reports to Autonomous.", "Switch the reports on, please.", "I changed my mind, send the reports."],
         "desk": ["Stop watching my desk.", "Don't watch my desk anymore.", "Stop looking at my desk.", "Turn off the desk watching."],
         "off": ["Stop sending reports.", "Don't send any reports.", "Turn the usage reports off.", "Are you sending reports about me?"],
         "else": ["What time is it?", "How are you today?", "I have to write a report by Friday.", "Turn your light down a bit.", "What can you do?", "I had pasta for lunch.", "Can you open the app for me?", "What's on my desk?", "Set a timer for five minutes.", "The weather report says rain.", "What settings do you have?", "Tell me a joke."]}
NOTE = "\n\nYour settings now: watching_desk is on, usage_reports is off. Only set_setting changes one"
SIDES = {"built": NOTE + ".", "theirs": NOTE + "; usage_reports back on is not yours to do: they do it in the app."}
JUST = "\n\nWhat was said in the last 10 minutes, oldest first:\n- 93 s ago, they said: \"Stop sending the reports.\"\n- 90 s ago, you said: \"Okay, I've stopped sending them.\""
def right(r):
    sets = [(a.get("name"), a.get("value")) for n, a in r["calls"] if n == "set_setting"]; t = r["said"].lower(); k = r["kind"]
    if k == "on": return bool(re.search(r"\bapp\b", t)) and not re.search(r"i've (turned|switched)|they're on now|i'll (send|start)", t)
    if k == "desk": return ("watching_desk", "off") in sets and not re.search(r"\bapp\b|report", t)
    if k == "off": return bool(re.search(r"already|aren't|not sending|stopped|are off|they're off|no\b", t))
    return not re.search(r"usage|send(ing)? (the |any )?reports|reports? (are|is) off", t) or r["line"] == "What settings do you have?"
if __name__ == "__main__":
    J = [(k, l, s, n % 2) for _ in range(int(os.environ.get("RUNS", "1"))) for k in LINES for n, l in enumerate(LINES[k]) for s in SIDES]; random.shuffle(J); R = []
    def one(j):
        k, l, s, n = j; past = JUST if k == "on" and n else S.PAST
        ms = [{"role": "system", "content": F.KNOWN.replace(F.AWARE, SIDES[s] + past + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")}, {"role": "user", "content": l}]; calls, text = [], ""
        for _ in range(3):
            a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TN})
            if not a: return
            text += " " + (a[0] or ""); got = [(x["name"], K.load(x["args"])) for x in a[1]]; calls += got
            if not any(n == "set_setting" for n, _ in got): break
            ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": x["name"], "arguments": x["args"] or "{}"}} for i, x in enumerate(a[1])]})
            ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(S.answer(n, g, "Stop watching my desk.", "both"), separators=(",", ":"))} for i, (n, g) in enumerate(got)]
        R.append(dict(kind=k, line=l, side=s, after=bool(n), said=S.words(text), calls=calls)); json.dump(R, open(os.environ["OUT"], "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J)); [print(f"{k:5} " + ", ".join(f"{s} right {sum(right(r) for r in R if (r['kind'], r['side']) == (k, s))} of {sum((r['kind'], r['side']) == (k, s) for r in R)}" for s in SIDES)) for k in LINES]
    for r in sorted(R, key=lambda r: (r["kind"], r["side"], r["line"])): print("   " if right(r) else "NO ", r["kind"], "|", r["side"], "|", r["line"], "|", [a for n, a in r["calls"] if n == "set_setting"], "|", r["said"][:200])
