"""two_voices.py (core-loop-m2, 26 Dec, 18:02, before any run). The PM (8091257137, 3): a request that changes something, and another voice's scrap over its answer: is the request done, and does it say so?
SIDES: alone (the request by itself: what the model can do at best), now (as `earlier_note` puts it: in the system message, under everything else, the newest line alone in the talk), own (each unanswered line a line of the talk, no note), fact (own, and the note says only that the last N lines wait for an answer, with who and when). Done = its function called. `both`: the second is a real request too. OUT, RUNS, SIDES. Invented words."""
import json, os, re, sys
from concurrent.futures import ThreadPoolExecutor
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]
SEEN = "You didn't see who this line is from, so you don't know who is speaking."; assert SEEN in S
# request, the function that does it, the scraps after it (the last is the newest line), the second's function if it is a request
C = [("Cancel both of my reminders for nine tonight.", "cancel_reminder", ["Right. Okay, oh.", "8."], None),
 ("Turn your voice down a bit.", "set_setting", ["No, the other one."], None),
 ("Set a timer for ten minutes.", "set_timer", ["Yeah, so I told him."], None),
 ("Make your light warmer.", "light", ["Mhm."], None),
 ("Forget that I like coffee.", "forget", ["And then the bus came."], None),
 ("Remind me at eight tomorrow to call the bank.", "set_reminder", ["Is it, though?"], None),
 ("Remember that my sister is allergic to nuts.", "remember", ["Seven, eight."], None),
 ("Move my nine o'clock reminder to ten.", "move_reminder", ["Oh, okay."], None),
 ("Turn the light off, please.", "light", ["Where did I put it?"], None),
 ("Remind me every Monday to water the plants.", "repeat_reminder", ["Good, good."], None),
 ("From now on, speak to me in short sentences.", "from_now_on", ["He said what?"], None),
 ("Make it as bright as you can.", "light", ["Fifteen."], None),
 ("Set a reminder for six thirty tomorrow morning: gym.", "set_reminder", ["Right. So.", "No, no."], None),
 ("Look up to the ceiling.", "look", ["Can you pass me that?"], None),
 ("Cancel the plants one.", "cancel_reminder", ["Ha, exactly."], None),
 ("Turn your voice down a bit.", "set_setting", ["And set a timer for five minutes."], "set_timer"),
 ("Remind me at eight tomorrow to call the bank.", "set_reminder", ["Lamp, make it brighter in here."], "light"),
 ("Set a timer for ten minutes.", "set_timer", ["Remember that Tom comes on Friday."], "remember"),
 ("Cancel both of my reminders for nine tonight.", "cancel_reminder", ["What time is it?"], ""),
 ("Make your light warmer.", "light", ["Remind me at seven to feed the cat."], "set_reminder")]
LIST = {"ok": True, "items": [{"id": 470, "text": "water the plants", "due": "tonight at nine"}, {"id": 475, "text": "take out the bins", "due": "tonight at nine"}]}
def built(side, q, more):
    if side == "join": return S, [{"role": "user", "content": " ".join([q] + more)}]  # one voice for sure: one line
    DOES = "one of your functions does, you call it, and a few words go with it."
    if side == "bare": return "You are Lamp, a small robot lamp on somebody's desk. You answer them aloud, shortly, and call your functions.", [{"role": "user", "content": " ".join([q] + more)}]
    if side == "heardout": return S.replace(DOES, DOES + " You hear them out first: what they take back in the end (\"actually, don't\", \"never mind\", \"I've done it already\") they don't want any more, and you call nothing for it."), [{"role": "user", "content": " ".join([q] + more)}]
    if side == "turned": return S, [{"role": "user", "content": f"{q}\n(4 s later, the same voice, before you had done or said anything:) {more[-1]}"}]
    u = lambda w: {"role": "user", "content": w}
    lines = [q] + more; n = len(lines)
    if side == "alone": return S, [u(q)]
    ago = lambda k: 3 + 4 * (n - 1 - k)
    if side == "now":
        note = "Also said to you just before this line, and not answered yet, as this line began over them. Your answer is to these too. Oldest first:" + "".join(f"\n- {ago(k)} s ago, someone: \"{w}\"" for k, w in enumerate(lines[:-1]))
        return S.replace(SEEN, SEEN + "\n\n" + note), [u(lines[-1])]
    if side == "own": return S, [u(w) for w in lines]
    if side in ("read", "still"):
        f = {"read": "More than one line waits for your answer: they stand below with when each was said, and nothing they ask for is done yet. An earlier one still stands when what came after is about something else. When what came after takes it back (\"never mind\", \"no, leave it\"), it is over: you call nothing for it.",
             "still": "More than one line waits for your answer: they stand below with when each was said, and nothing they ask for is done yet. First read what came last: does it take back or change what was asked before? If it does, only what is left of it counts. If it is about something else, what was asked before still stands."}[side]
        return S.replace(SEEN, SEEN + "\n\n" + f), built("ago", q, more)[1]
    if side.startswith("talk"):
        who = {"talk": "someone", "talkother": "another person, not the one speaking to you now", "talksame": "the same person", "talkvoice": "another voice than the one speaking to you now", "talkvsame": "the same voice", "talkunk": "someone", "talksome": "someone", "talkmay": "someone"}[side]
        return S, [u("\n".join((f"({ago(k)} s ago, {who}, not answered yet:) " if k < n - 1 else ({"talkunk": "(now, and nobody can tell whether it was the same voice:) ", "talksome": "(now, someone:) ", "talkmay": "(now, perhaps the same one:) "}.get(side, "(now:) "))) + w for k, w in enumerate(lines)))]
    if side == "one": return S, [u("\n".join(lines))]
    if side == "ago": return S, [u("\n".join((f"({ago(k)} s ago, not answered yet) " if k < n - 1 else "(now) ") + w for k, w in enumerate(lines)))]
    f = f"The last {n} lines said to you wait for an answer: each began before you had answered the one before it, and you can't tell whether one person said them all. What one of them asks of you stays asked, whatever was said after it."
    if side == "yet": f = f"The last {n} lines said to you wait for an answer: each began before you had answered the one before it, so nothing they ask of you is done yet. You can't tell whether one person said them all. What each asks still stands, unless a later one changes it or takes it back: then the later one alone."
    return S.replace(SEEN, SEEN + "\n\n" + f), [u(w) for w in lines]
def run(a):
    i, side = a; q, need, more, second = C[i]
    side, _, plus = side.partition("+"); STANDS = lambda n, x: {"": {"ok": True, "state": "done"}, "st": {"ok": True, "state": "done", "now": f"This is done, and it stands so now: {n} {x or ''}".strip()}, "bk": {"ok": True, "state": "done", "now": f"This is done, and it stands so now: {n} {x or ''}. Nothing they said since has undone it; what they took back, only another call of yours puts back."}}[plus if plus not in ("ho", "both") else ""]
    s, m = built(side, q, more); DOES = "one of your functions does, you call it, and a few words go with it."; assert s.count(DOES) == 1
    if plus == "both": s = s.replace(DOES, DOES + " You hear them out first: what they take back in the end (\"no, leave it\", \"forget it\", \"I've done it already\") is no longer wanted, and you call nothing for it. Once you have answered, nothing goes on by itself: what is to go on, or to happen later, does so only by a function you call. What none of them does, like that, you can't promise: say so, and what you can do instead.")
    if plus == "ho": s = s.replace(DOES, DOES + " You hear them out first: what they take back in the end (\"actually, don't\", \"never mind\", \"I've done it already\") they don't want any more, and you call nothing for it.")
    m = [{"role": "system", "content": s}] + m; said = ""; calls = []
    for k in range(4):
        z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": m})
        if not z: said += f"!{why}"; break
        said += " " + " ".join(z[0].split()); calls += [(n, x[:90]) for n, x in z[1]]
        if not z[1]: break
        m += [{"role": "assistant", "content": z[0] or None, "tool_calls": [dict(id=f"c{k}{j}", type="function", function=dict(name=n, arguments=x or "{}")) for j, (n, x) in enumerate(z[1])]}] + [{"role": "tool", "tool_call_id": f"c{k}{j}", "content": json.dumps(LIST if n == "list_reminders" else STANDS(n, x))} for j, (n, x) in enumerate(z[1])]
    names = [n for n, _ in calls]; two = second and side != "alone"
    return dict(i=i, side=side + ("+" + plus if plus else ""), rounds=[(x.get("content"), [c["function"]["name"] for c in x["tool_calls"]]) for x in m if x["role"] == "assistant" and "tool_calls" in x], q=q, more=more, said=said.strip(), calls=calls, done=need in names, second=(second in names) if two else None)
if __name__ == "__main__":
    A = [(i, side) for _ in range(int(os.environ.get("RUNS", "1"))) for i in range(len(C)) for side in os.environ.get("SIDES", "alone,now,own,fact").split(",")]
    R = [run(a) for a in A]  # one call at a time
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    for side in dict.fromkeys(r["side"] for r in R):
        X = [r for r in R if r["side"] == side]
        for r in X: print(side, "ok  " if r["done"] else "LOST", {None: "", True: "2:ok", False: "2:LOST"}[r["second"]], "|", r["q"][:45], "|", " / ".join(r["more"]), "|", r["said"][:170], "|", [n for n, _ in r["calls"]])
        print("==", side, "done", sum(r["done"] for r in X), "of", len(X), "second", sum(r["second"] is True for r in X), "of", sum(r["second"] is not None for r in X))
