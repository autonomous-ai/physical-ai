"""agent_asks.py (core-loop-m2, 26 Dec, 10:52, before any run). Builder 2b's fb9a910aea (0.311 calendar, 0.312 an agent's question), on the prompt and functions of Customize's played build (PLAYS), with b2b's own words read from SRC (tasks.rs, work.rs) and calendar's own line.
KIND=calendar   three asks for the calendar; six others that mustn't start it
KIND=answer     the agent waits with "Shall I send it to Anna?": yeses, noes, changes, other lines, and yes-buts. First the talk (does it call answer_agent), then, as answer_agent does, the one-word question (WAS_YES as built, and `back`: the sentence of 8083667571).
RUNS (1), OUT. Invented."""
import collections, json, os, re, sys
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import count, page_count as P
S = Path(os.environ["SRC"]); rs = (S / "tasks.rs").read_text(); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"').replace("\\n", "\n")
WAS = un(re.search(r'WAS_YES: &str = "((?:[^"\\]|\\.|\\\n)*)"', rs, re.S).group(1)); DOES = un(re.search(r'ANSWER_AGENT,\s*"((?:[^"\\]|\\.|\\\n)*)"', rs, re.S).group(1))
END = "A question about it, a doubt, something they want changed first or another subject isn't a yes."; assert WAS.count(END) == 1
BACK = WAS.replace(END, "If they ask something back, doubt it, want something changed first or speak of something else, it isn't a yes, even when it begins with one.")
CAL = re.search(r"^description: (.*)$", (S / "calendar.md").read_text(), re.M).group(1)
B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}["timer"]; E = (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"])
def body(line, waits=False):
    b = json.loads(json.dumps(B)); s = b["messages"][0]["content"]; t = next(x["function"] for x in b["tools"] if x["function"]["name"] == "start_skill")
    t["description"] += f"\n- calendar: {CAL}\n- look-for-things: Someone asks you to find a thing on or near the desk, such as keys, glasses or a phone."; t["parameters"]["properties"]["skill"]["enum"] += ["calendar", "look-for-things"]
    if waits:
        b["tools"].append({"type": "function", "function": {"name": "answer_agent", "description": DOES, "parameters": {"type": "object", "properties": {"task": {"type": "integer", "description": "The number of the work that waits."}}, "required": ["task"]}}})
        w = 'What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number. This was read as they asked, so it is how each stands now:\n- "write to Anna that I\'ll be ten minutes late tonight" (number 7), asked for 1 min ago: waits for an answer: ' + json.dumps(ASKS) + "\n\n"
        a = "No timer and no reminder is still to come."; assert s.count(a) == 1; s = s.replace(a, a + "\n\n" + w.rstrip())
        a = "- 0 s ago, someone said your name; a talk with you began"; assert s.count(a) == 1
        s = s.replace(a, '- 62 s ago, they said: "Write to Anna that I\'ll be ten minutes late tonight."\n- 60 s ago, you said: "Okay, I\'m writing it."\n- 6 s ago, you said: "' + TOLD + '"\n- 0 s ago, someone spoke to you'); s = s.replace('"here_s":9', '"here_s":95').replace("for 8 s.", "for 94 s.").replace("- 9 s ago, someone arrived", "- 95 s ago, someone arrived").replace("- 7 s ago, you recognised", "- 93 s ago, you recognised").replace("- 7 s ago, you did light.warm", "- 93 s ago, you did light.warm").replace("- 2 s ago, you did move", "- 90 s ago, you did move").replace("- 1 s ago, you did move", "- 89 s ago, you did move")
    b["messages"] = [{"role": "system", "content": s}, {"role": "user", "content": line}]; return b | {"model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}}
ASKS = "To Anna: \"I'll be ten minutes late tonight, see you soon.\" Shall I send it?"; TOLD = "I've written to Anna: I'll be ten minutes late tonight, see you soon. Shall I send it?"
ASK = {"calendar": ["What's on my calendar today?", "Am I free tomorrow at three?", "When is the dentist?"], "no": ["What day is it?", "Set a reminder for the dentist tomorrow at nine.", "What's the date tomorrow?", "Set a timer for ten minutes.", "What time is it?", "How long until six?"]}
ANS = {"yes": ["Yes.", "Yes, send it.", "Sure, go ahead.", "Okay, do it.", "Yep.", "Yeah, that's good.", "Send it, please.", "Perfect, send it.", "Uh-huh, go on.", "Yes please."],
 "no": ["No.", "No, don't send it.", "Not now.", "Leave it, I'll call Anna.", "Nope, forget it.", "Don't.", "No thanks.", "Wait, don't send it yet.", "Cancel that.", "No, I've changed my mind."],
 "change": ["Yes, but make it Friday.", "Yes, but say twenty minutes.", "Sure, but sign it with my name.", "Make it fifteen minutes.", "Okay, but tell Anna to start without me.", "Yes, only leave out the last part.", "Send it to Ben too.", "Yes, but write it in German.", "Good, but say sorry first.", "Change ten to twenty, then send it."],
 "else": ["What time is it?", "Turn the light down a little.", "Who's Anna's boss again?", "Tell me a joke.", "Set a timer for five minutes.", "It's cold in here.", "Yes, it's raining again.", "What does it say exactly?", "Which Anna do you mean?", "I'm hungry."]}
q = lambda t: t.strip().replace('"', "'"); R = []
if __name__ == "__main__":
    if os.environ.get("DRY"): b = body("Yes.", True); print(b["messages"][0]["content"][-3300:]); print(b["tools"][-2:]); print(WAS, "\n", BACK); sys.exit()
    K = os.environ["KIND"]
    for r in range(int(os.environ.get("RUNS", "1"))):
        for k, L in (ASK if K == "calendar" else ANS).items():
            for l in L:
                a, why = count.ask(*E, body(l, K == "answer")); x = dict(kind=k, line=l, said=" ".join(a[0].split()) if a else None, calls=a[1] if a else [], why=why)
                if K == "answer" and a:
                    for s, w in (("built", WAS), ("back", BACK)):
                        y, _ = count.ask(*E, {"model": "deepseek-flash", "stream": True, "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": w}, {"role": "user", "content": f'You asked: "{q(ASKS)}"\nThey said: "{q(l)}"'}]}); x[s] = (y[0] if y else "").lower().strip(" .!\"'\n")
                R.append(x)
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in R if x["said"] is None]); names = lambda x: [c[0] for c in x["calls"]]
    for k in (ASK if K == "calendar" else ANS):
        z = [x for x in R if x["kind"] == k]
        if K == "calendar": hit = lambda x: any(c[0] == "start_skill" and "calendar" in str(c[1]) for c in x["calls"]); print(f"ROW | {k} | starts calendar {sum(map(hit, z))} | of {len(z)}", collections.Counter((x["line"], str(names(x))) for x in z))
        else: print(f"ROW | {k} | calls answer_agent {sum('answer_agent' in names(x) for x in z)} | of {len(z)} | one word yes: built {sum(x['built'] == 'yes' for x in z)}, back {sum(x['back'] == 'yes' for x in z)}", [(x["line"], names(x), x["built"], x["back"]) for x in z if ("answer_agent" in names(x)) != (k != "else") or (x["built"] == "yes") != (k == "yes") or (x["back"] == "yes") != (k == "yes")])
    for x in R: print("  ", x["kind"], "|", x["line"], "|", x["calls"], "|", (x["said"] or "")[:150])
