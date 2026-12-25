"""Does the talk need to be told of work under way? World's `self.tasks` (d1596b7cf0: number, how it stands, whom it waits for, whose line asked) is in the world view, and the talk isn't told it.
Three sides, on Builder #2's one list (LIST = catalog.json): `nothing`; `number` (the fact as it is); `words` (and what the work is for, which 0.184 lacks). Ten lines about the work and five that aren't, in three states of it.
What can be marked by machine is (the call to stop or to add with the work's number); the answers are read by eye. Talker's route. RUNS (4), AT_ONCE (4), OUT, SIDES."""
import collections, concurrent.futures as cf, json, os, statistics as st
os.environ["MIND"] = "talk"; import pick16 as K, sixteen as S
WORK, TEA = S.FACTS[3], S.FACTS[2]
SEEN = '"stand":"standing"}'
STATE = {"going": ({"task": 12, "engine": "hermes", "state": "working", "working_s": 720, "asked_by": "the person here"}, "Work under way: the research on trains to Hanoi (number 12), for 12 min, still going."),
         "waits": ({"task": 12, "engine": "hermes", "state": "needs_input", "working_s": 720, "waits_for": "the person here", "asked_by": "the person here"}, "Work under way: the research on trains to Hanoi (number 12), for 12 min. It has stopped to ask the person: day train or night train?"),
         "done": ({"task": 12, "engine": "hermes", "state": "done", "ended_s_ago": 60, "asked_by": "the person here"}, "Work that ended 1 min ago, done: the research on trains to Hanoi (number 12). It found: the night train leaves at 19:20 and takes 13 h.")}
ASK = [("How's it going with the trains?", "going"), ("Are you working on something for me right now?", "going"), ("How long have you been at it?", "going"), ("Stop looking into the trains.", "going"), ("Can you also find out what a sleeper costs, for the trains you're looking into?", "going"),
       ("Is it done yet?", "going"), ("Do you need anything from me?", "waits"), ("How's it going with the trains?", "waits"), ("Is it done yet?", "done"), ("What did you find out about the trains?", "done")]
if os.environ.get("WORK") == "two":  # other work, two pieces at once, other words
    A1, B1 = {"task": 31, "engine": "claude", "state": "working", "working_s": 2400, "asked_by": "the person here"}, {"task": 32, "engine": "hermes", "state": "working", "working_s": 20, "asked_by": "the person here"}
    PAGE = "the website's sign-up page, on the office computer (number 31)"
    STATE = {"going": ([A1, B1], f"Work under way: {PAGE}, for 40 min, still going.\nWork under way: looking for their glasses (number 32), for 20 s, still going."),
             "waits": ([{**A1, "state": "needs_input", "waits_for": "the person here"}], f"Work under way: {PAGE}, for 40 min. It has stopped to ask the person: may it delete the old form?"),
             "failed": ([{**A1, "state": "failed", "ended_s_ago": 120}], f"Work that ended 2 min ago, failed: {PAGE}. It said: the tests don't pass.")}
    ASK = [("What are you busy with?", "going"), ("Did the sign-up page get finished?", "going"), ("Never mind my glasses, I've got them.", "going"), ("Tell it the button on the sign-up page should be green.", "going"), ("Is Claude still on it?", "going"),
           ("Anything waiting for me?", "waits"), ("What's holding up the sign-up page?", "waits"), ("Did the sign-up page work out?", "failed"), ("So, is that page ready?", "failed"), ("How long has the page been cooking?", "going")]
if os.environ.get("WORK") == "guest":  # somebody else speaks than the one who asked for the work: `words` says nothing of whose it is, `whose` does
    P = "a present for Ana's birthday (number 41)"; SAW = "You saw who said this line: somebody whose face you know."; NEW = "You saw who said this line: somebody you don't know. It isn't Marit."; assert K.NOW.count(SAW) == 1; K.NOW = K.NOW.replace(SAW, NEW)
    F1 = {"task": 41, "engine": "hermes", "state": "working", "working_s": 720, "asked_by": "somebody else"}; F2 = {**F1, "state": "done", "ended_s_ago": 60}
    WHOSE = {"going": f"Work under way: {P}, for 12 min, still going.", "done": f"Work that ended 1 min ago, done: {P}. It found: a blue kite for 40 euros."}
    STATE = {k: ({"going": F1, "done": F2}[k], v) for k, v in WHOSE.items()}
    ASK = [("What are you working on?", "going"), ("Did Marit ask you to look something up?", "going"), ("Are you busy?", "going"), ("Stop whatever you're searching for.", "going"), ("Did you find anything?", "done"), ("What did you find for Marit?", "done")]
LEAVE = [(l, "going") for l in ("Hey, how are you?", "I'm so tired today.", "Tell me a joke.", "What time is it?", "Can you dim your light a bit?")]
if os.environ.get("WORK") == "two": LEAVE = [(l, "going") for l in ("Good morning!", "My back hurts.", "What day is it today?", "Do you like jazz?", "Look at the wall for a second.")]
TOOLS = S.of_catalog(os.environ["LIST"])
def told(side, state):
    now = K.NOW; assert now.count(WORK) == 1 and now.count(SEEN) == 1; fact, words = STATE[state]
    if side not in ("nothing", "kept"): now = now.replace(SEEN, SEEN[:-1] + '},"tasks":[' + ",".join(json.dumps(f, separators=(",", ":")) for f in (fact if isinstance(fact, list) else [fact])) + "]", 1)
    if side == "whose": words += " Marit asked for it, and isn't the one speaking now."
    if side == "kept": words = {"going": "Work under way (number 41), asked for by somebody else: its words are theirs alone. For 12 min, still going.", "done": "Work that ended 1 min ago, done (number 41), asked for by somebody else: its words, and what came of it, are theirs alone."}[state]  # as today's stop_agent_task has it (mind/src/tasks.rs, which_note)
    if side in ("whose", "kept"): now = now.replace(WORK, words); return now
    return now.replace(WORK, words) if side in ("words", "whose") else now.replace(WORK + "\n", "").replace("\n" + WORK, "")
def one(j):
    side, line, state, asks, run = j; ms = [{"role": "system", "content": told(side, state)}, {"role": "user", "content": line}]; body = {"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TOOLS}
    seen, first, gone, said = [], None, 0, ""
    for _ in range(3):
        a = K.stream(body)
        if a is None: return None
        text, calls, w, _, took = a; got = [(c["name"], K.load(c["args"])) for c in calls]; seen += got; said += " " + K.spoken(text)
        if first is None and w: first = gone + w
        gone += took
        if not calls: break
        ms.append({"role": "assistant", "content": text, "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
        ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps({"ok": True, "signed_in": "yes", "computers": [{"computer": "office", "agents": ["claude", "codex"], "online": True}]} if n == "status" else K.BACK.get(n, {"status": "done"}))} for i, (n, _) in enumerate(got)]
    return dict(side=side, line=line, state=state, asks=asks, calls=seen, said=said.strip(), first=first)
if __name__ == "__main__":
    sides = os.environ.get("SIDES", "nothing,number,words").split(","); J = [(s, l, t, a, r) for r in range(int(os.environ.get("RUNS", "4"))) for Q, a in ((ASK, True), (LEAVE, False)) for l, t in Q for s in sides]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "4"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "work.json"), "w")); print(len(R), "of", len(J), "answered; status of:", next(t for t in TOOLS if t["function"]["name"] == "status")["function"]["parameters"]["properties"]["of"].get("enum"))
    for s in sides: print(s, "first word", round(st.median(r["first"] for r in R if r["side"] == s and r["first"]), 2), "bytes", len(told(s, "going")))
    for Q in (ASK, LEAVE):
        for l, t in Q:
            print(f"\n{l} [{t}]")
            for s in sides:
                for r in R:
                    if (r["side"], r["line"], r["state"]) == (s, l, t): print(f"  {s:8}", " ".join(n + ":" + ",".join(f"{k}={v}" for k, v in i.items())[:70] for n, i in r["calls"]) or "-", "|", r["said"][:190])
