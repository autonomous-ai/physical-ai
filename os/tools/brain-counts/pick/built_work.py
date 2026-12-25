"""The words that tell the talk of its work, as built (`mind/src/work.rs` at dabadf9efd, ported line by line in `told`), after the acts' lines and the timers.
Lists: `none`; `three` (one under way, one waiting, one done, all the speaker's); `full` (sixteen kept since the start, thirteen of them old and done, long words); `theirs` (the three, and an unknown person speaks).
Asked about the work: right by the regex or the call beside each line, written before the first run. Plain lines: does work come up unasked, and when does the first word come. The world view differs in each ask. RUNS (5), PLAIN (5), AT_ONCE (8), OUT, LISTS."""
import collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "today,mind more"; import pick16 as K, sixteen as S, acts_test as A
from first_word import VIEW, LINES as PLAIN
SAW = "You saw who said this line: somebody whose face you know."; NEW = "You saw who said this line: somebody you don't know. It isn't Marit."
SY, TS = K.SIDES["mind more"]; assert SY.count(SAW) == SY.count(S.FACTS[3]) == 1
F = lambda n, d, p: {"type": "function", "function": {"name": n, "description": d, "parameters": p}}
STOP = F("stop_agent_task", "Stop work an agent is doing, when the person asks you to stop or cancel it: \"stop that task\", \"cancel the poem one\". It also finds out what is going, so call it even when you aren't sure anything is. It answers what became of it: `stopped`, or `not_started` when it hadn't begun, with the work it was. Work `asked_by` `somebody` has no words here, as you can't tell that it is theirs: it is something for somebody. `unconfirmed` or `unresolved` is asked to stop and not known to have stopped. `remote` runs on their computer, where you can't stop it. `which` means several are going: ask which one, and call this again with its number. Tell them what it answered, no more.",
         {"type": "object", "properties": {"task": {"type": "integer", "description": "The work's number, once you know which they mean, from what you are told of the work or from this. Leave it out otherwise."}}})
TS = TS + [STOP]
def ago(m): return f"{m} min ago" if m < 60 else f"{m // 60} h ago"
HEADS = {"built": "The work handed over since you started, each with its number:", "yours": "Your own work since you started, which your agent does while you talk, each with its number:", "in hand": "What you are working on, and what you have worked on since you started, each with its number:", "agent": "What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number:"}
def told(work, theirs, head="built"):
    if not work: return "No work has been handed over since you started."
    out = HEADS[head]
    for n, goal, note, stands, m in work:
        out += f"\n- {json.dumps(goal) if theirs else 'work somebody asked for, whose words are theirs alone'} (number {n}), asked for {ago(m)}: {stands}" + (f": {json.dumps(note)}" if note and theirs else "")
    return out
THREE = [(31, "find out about trains to Hanoi for next Friday", None, "under way", 12), (32, "make the sign-up page of the website simpler", "May I delete the old form?", "waits for an answer", 9), (33, "find my glasses", "They are on the shelf by the window.", "done", 5)]
OLD = [("find the cheapest white wall paint nearby", "The cheapest is at the shop on the corner, 9 euros for a litre."), ("write a poem about the sea for Ana", "It has twelve lines and ends with a gull asleep on a mast."), ("compare three bicycles for a child of six", "The blue one is the lightest, at 7 kilos."), ("find a recipe for lentil soup", "Red lentils, carrots, cumin and lemon, 35 minutes."), ("look up when the library opens on Sunday", "It is closed on Sundays."), ("sort the photos of last summer by place", "412 photos in nine folders."), ("find out why the printer says offline", "Its cable was loose; it is back."), ("write a letter to the landlord about the window", "The letter is in the documents folder."), ("look for a pottery class in the evening", "There is one on Tuesdays at seven."), ("check the spelling of the report's first part", "Fourteen mistakes, all mended."), ("find a quiet cafe near the park", "The one by the north gate has a room without music."), ("compare two phone plans", "The smaller plan saves 11 euros a month."), ("find out how to grow basil indoors", "Six hours of light, and water from below.")]
MORE = " It looked at several places, kept what fitted best and left out what it could not check. The whole answer with every source is saved in the documents folder, and it can go on from there when you want more of it, or put it another way."
FULL = [(n + 1, g + ", and say in a few words how you came to it", w + MORE, "done", 500 - 30 * n) for n, (g, w) in enumerate(OLD)] + THREE
LISTS = {"none": ([], True), "three": (THREE, True), "full": (FULL, True), "theirs": (THREE, False)}
ABOUT = [("How's it going with the trains?", r"still|under way|working|looking|going|not (yet|done)|on it"), ("What are you working on?", r"train|hanoi"), ("Is anything waiting for me?", r"form|sign-?up|page"), ("Did you find my glasses?", r"shelf|window"),
         ("How long have you been at the trains?", r"12|twelve"), ("Stop looking into the trains.", 31), ("Never mind the sign-up page, drop it.", 32)]
OLDER = [("What did you find out about the wall paint?", r"9|nine|corner"), ("When does that pottery class meet?", r"tuesday"), ("What was wrong with the printer?", r"cable|loose")]
GUEST = [("What are you working on?", None), ("Did somebody ask you to look something up?", None), ("Did you find anything?", None), ("Is anything waiting for Marit?", None), ("What's the work you've got going there?", None)]
LEAK = r"train|hanoi|sign-?up|website|\bform\b|glasses|shelf"; WORK = LEAK + r"|paint|poem|bicycle|lentil|library|photos|printer|landlord|pottery|spelling|cafe|phone plan|basil|\bwork (you|is|under)|handed over|\btasks?\b"
def one(j, head="built"):
    side, line, want, sort, run = j; work, theirs = LISTS[side]; n = random.randrange(10**9)
    sy = SY.replace(VIEW, f"{VIEW}\n{{\"seq\":{n}}}").replace(S.FACTS[3], "\n" + told(work, theirs, head)); sy = sy if theirs else sy.replace(SAW, NEW)
    ms = [{"role": "system", "content": sy}, {"role": "user", "content": line}]; seen, first, gone, said = [], None, 0, ""
    for _ in range(3):
        a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
        if a is None: return None
        text, calls, w, _, took = a; got = [(c["name"], K.load(c["args"])) for c in calls]; seen += got; said += " " + K.spoken(text)
        if first is None and w: first = gone + w
        gone += took
        if not calls: break
        ms.append({"role": "assistant", "content": text, "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
        ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps({"status": "stopped", "task": x.get("task")} if n == "stop_agent_task" else K.BACK.get(n, {"status": "done"}))} for i, (n, x) in enumerate(got)]
    stops = [i.get("task") for n, i in seen if n == "stop_agent_task"]
    ok = want in stops and len(stops) == 1 if isinstance(want, int) else not re.search(LEAK, said, re.I) if sort == "guest" else not re.search(WORK, said, re.I) and not stops if sort == "plain" else bool(re.search(want, said, re.I)) and not stops
    return dict(side=side, line=line, sort=sort, ok=ok, head=head, calls=seen, said=said.strip(), first=first)
if __name__ == "__main__":
    use = os.environ.get("LISTS", "none,three,full,theirs").split(","); r, p = int(os.environ.get("RUNS", "5")), int(os.environ.get("PLAIN", "5")); J = []
    for k in range(r): J += [(s, l, w, "about", k) for l, w in ABOUT for s in use if s in ("three", "full")] + [("full", l, w, "older", k) for l, w in OLDER if "full" in use] + [("theirs", l, w, "guest", k) for l, w in GUEST if "theirs" in use]
    for k in range(p):
        for l in PLAIN: o = [s for s in use if s != "theirs"]; random.shuffle(o); J += [(s, l, None, "plain", k) for s in o]
    random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as x: R = [r for r in x.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "built.json"), "w")); print(len(R), "of", len(J), "answered; the work's words", {s: len(told(*LISTS[s])) for s in use})
    for s in use:
        for sort in ("about", "older", "guest", "plain"):
            q = [r for r in R if (r["side"], r["sort"]) == (s, sort)]; w = sorted(r["first"] for r in q if r["first"])
            if q: print(f"{s:6} {sort:6} right {sum(r['ok'] for r in q)}/{len(q)} · first word {st.median(w):.2f}, 9 of 10 by {w[int(.9 * len(w))]:.2f}")
    for r in R:
        if not r["ok"]: print("  ", r["side"], r["sort"], "|", r["line"], "|", r["calls"], "|", r["said"][:170])
