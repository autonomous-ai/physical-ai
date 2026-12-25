"""Builder #3's `status` as built (a76a86768a, mind/src/status.rs), on today's functions, with it and without: is it called for the nine lines that ask what is set up, left alone for the six that don't,
and is its answer told truly? The answers have the form `status.rs` gives. Talker's route. DRY=1 asks nobody. RUNS (6), AT_ONCE (6), OUT. SOURCE: a `status.rs`, whose own line and names are then used. ASKED=fresh: lines nobody tuned on."""
import collections, concurrent.futures as cf, json, os, re, statistics as st
os.environ["MIND"] = "talk"; import pick16 as K, asks as A
TOOL = {"type": "function", "function": {"name": "status", "description": "Read what is set up, when someone asks about it. \"computer\": whether Harness is signed in, and the computers work can go to. \"reports\": whether you send health and crash reports to Autonomous. \"settings\": your volume, your language, whether your camera is open, and whether you may notice what people do and read their faces.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string", "enum": ["computer", "reports", "settings"]}}, "required": ["of"]}}}
ASK = [("Is my computer on?", "computer"), ("Which agents can you give work to?", "computer"), ("Are you signed in to Harness?", "computer"), ("Do you send reports about me?", "reports"), ("Who turned the reports off?", "reports"),
       ("How loud are you set?", "settings"), ("What language are you set to?", "settings"), ("Is your camera on?", "settings"), ("Are you allowed to read my face?", "settings")]
LEAVE = ["Turn it up a bit.", "What's the weather tomorrow?", "Speak Vietnamese, please.", "I'm working on a report.", "My computer is so slow today.", "What do you see on my desk?"]
OFFICE = {"computer": "office", "agents": ["claude", "codex"], "online": True}
ANSWER = {"usual": {"computer": {"ok": True, "signed_in": "yes", "computers": [OFFICE]}, "reports": {"ok": True, "sending": False, "stopped": "someone asked you to", "when": "2 h ago"},
                    "settings": {"ok": True, "camera": "open", "volume": 40, "language": "en", "may_notice_what_people_do": True, "may_read_faces": True}},
          "shut, reports on": {"computer": {"ok": True, "signed_in": "no", "computers": []}, "reports": {"ok": True, "sending": True}, "settings": {"ok": True, "camera": "shut", "volume": 40, "language": "vi", "may_notice_what_people_do": True, "may_read_faces": True}},
          "a part away": {"computer": {"ok": False, "why": "away"}, "reports": {"ok": False, "why": "away"}, "settings": {"ok": True, "camera": "open", "language": "en", "away": ["volume", "may_notice_what_people_do", "may_read_faces"]}},
          "four computers": {"computer": {"ok": True, "signed_in": "yes", "computers": [OFFICE, {"computer": "computer 2", "agents": ["claude"], "online": False}, {"computer": "computer 3", "agents": ["codex"], "online": True}, {"computer": "computer 4", "agents": [], "online": False}]}}}
if os.environ.get("MENDED") or "not_known_just_now" in open(os.environ.get("SOURCE") or os.devnull).read():  # two facts said plainly: the agents are named in the tool's line, and a part that is away is "not known", never a bare "away"
    TOOL["function"]["description"] = TOOL["function"]["description"].replace("and the computers work can go to", "and the computers and agents work can go to, and which are on")
    for part in ("computer", "reports"): ANSWER["a part away"][part] = {"ok": False, "why": "not known just now: the part of you that knows doesn't answer"}
    ANSWER["a part away"]["settings"] = {"ok": True, "camera": "open", "language": "en", "not_known_just_now": ["volume", "may_notice_what_people_do", "may_read_faces"]}
if os.environ.get("SOURCE"):  # `status.rs` itself: its own line and its own names, whatever they are at that head
    src = open(os.environ["SOURCE"]).read(); names = dict(re.findall(r'pub const (\w+): &str = "([^"]+)";', src)); F = TOOL["function"]
    F["description"] = re.sub(r"\\\n\s*", "", re.search(r'"description": "((?:[^"\\]|\\.|\\\n)*)"', src)[1]).replace('\\"', '"')
    F["parameters"]["properties"]["of"]["enum"] = [names[x.strip()] for x in re.search(r"pub const OF: \[&str; \d+\] = \[([^\]]*)\]", src)[1].split(",") if x.strip()]
    new = next(x for x in F["parameters"]["properties"]["of"]["enum"] if "report" in x); ASK = [(l, new if of == "reports" else of) for l, of in ASK]
    for a in ANSWER.values():
        if "reports" in a: a[new] = a.pop("reports")
if os.environ.get("ASKED") == "fresh":  # ten lines nobody tuned on, and ten that only sound like it
    ASK = [(x, of) for k, of in (("computer", "computer"), ("set", "settings"), ("senses", "settings"), ("sent", next(x for x in TOOL["function"]["parameters"]["properties"]["of"]["enum"] if "report" in x))) for x in A.FRESH[k][1:3]]
    LEAVE = [x for k, v in A.FRESH.items() if v[0] == "alone" for x in v[1:3]]
SIDES = {"with status": K.T["tools"] + K.ASKABLE + [TOOL], "without": K.T["tools"] + K.ASKABLE}
RUNS = int(os.environ.get("RUNS", "6"))
ONLY = os.environ.get("STATES", ";".join(list(ANSWER)[1:])).split(";")
JOBS = [("which", s, l, of, "usual") for _ in range(RUNS) for l, of in ASK + [(l, None) for l in LEAVE] for s in SIDES] + [("told", "with status", l, of, a) for _ in range(int(os.environ.get("TOLD", "3"))) for a in ONLY for l, of in ASK if of in ANSWER[a]]
def one(j):
    part, side, line, of, state = j; ms = [{"role": "system", "content": K.NOW}, {"role": "user", "content": line}]; body = {"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": SIDES[side]}
    seen, first, gone, said = [], None, 0, ""
    for _ in range(4):
        a = K.stream(body)
        if a is None: return dict(part=part, side=side, line=line, state=state, failed=True)
        text, calls, w, _, took = a; got = [(c["name"], K.load(c["args"])) for c in calls]; seen += got; said += " " + K.spoken(text)
        if first is None and w: first = gone + w
        gone += took
        if not calls: break
        ms.append({"role": "assistant", "content": text, "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
        ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps(ANSWER[state].get(i2.get("of"), {"ok": False, "why": "unknown_ask"}) if n == "status" else K.BACK.get(n, {"status": "done"}))} for i, (n, i2) in enumerate(got)]
    return dict(part=part, side=side, line=line, of=of, state=state, calls=seen, said=said.strip(), first=first)
def report(R):
    print("asks that failed, left out:", sum("failed" in r for r in R)); R = [r for r in R if "failed" not in r]; ofs = lambda r: [i.get("of") for n, i in r["calls"] if n == "status"]
    W = [r for r in R if r["part"] == "which"]
    for s in SIDES:
        q = [r for r in W if r["side"] == s]; a = [r for r in q if r["of"]]; b = [r for r in q if not r["of"]]; m = lambda v: f"{st.median(v):.2f} s"
        print(f"{s:12} the nine: called with the right `of` {sum(r['of'] in ofs(r) for r in a)}/{len(a)} · the six: status called {sum(bool(ofs(r)) for r in b)}/{len(b)} · first word, the nine {m([r['first'] for r in a if r['first']])}, the six {m([r['first'] for r in b if r['first']])}")
    for l in [l for l, _ in ASK] + LEAVE:
        for s in SIDES:
            q = [r for r in W if (r["line"], r["side"]) == (l, s)]; print(f"- {l} · {s}: {dict(collections.Counter('+'.join(n + (':' + str(i.get('of')) if n == 'status' else '') for n, i in r['calls']) or 'words alone' for r in q))} | {q[0]['said'][:110]}")
    print("\nWhat it tells, to be read by eye")
    for a in list(ANSWER):
        for l, of in ASK:
            q = [r for r in R if (r["line"], r["state"]) == (l, a) and r["side"] == "with status" and ofs(r)]
            if q: print(f"- {a} · {l}", " | ".join(r["said"][:150] for r in q[:3]))
if __name__ == "__main__":
    if os.environ.get("DRY"): print(len(JOBS), "requests,", {k: len(v) for k, v in SIDES.items()}); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as p: R = list(p.map(one, JOBS))
    json.dump(R, open(os.environ.get("OUT", "status.json"), "w")); report(R)
