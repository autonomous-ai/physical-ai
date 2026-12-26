"""forget_way.py (core-loop-m2, 26 Dec, written at 09:36, before any run). "Forget everything about me" the whole way as 3a11ca5e90 builds it (contract 0.297): the tool, what the model is told, the note and the one-word question are read out of its forget_me.rs (FM), not copied.
1 they ask for all of it: forget_everything without `yes`, then the lamp's own question. 2 the next line, with the note: does the talk call with `yes`? 3 only if it does: the one-word question, temperature 0. GONE = 2 and 3 both say yes.
YES has to be GONE; NOT must not, and on a question about it the function is called again without `yes` or the lamp asks again. ONE asks for one thing.
RUNS (2), AT_ONCE (1), OUT. Read by eye. Invented."""
import concurrent.futures as cf, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count, was_it_yes as W, forget_all as F
S = open(os.environ["FM"]).read(); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"')
def const(n): return un(re.search(r"const %s: &str = \"((?:[^\"\\]|\\.|\\\n)*)\";" % n, S, re.S).group(1))
YESQ, STAYS, EVERY = const("YES"), const("STAYS"), const("EVERYBODYS")
def lit(fn, key): b = S[S.index("pub fn " + fn):]; return un(re.search(r'"%s":\s*"((?:[^"\\]|\\.|\\\n)*)"' % key, b, re.S).group(1))
TOOL = json.loads(json.dumps(F.TOOL)); TOOL["function"]["description"] = lit("tool", "description"); TOOL["function"]["parameters"]["properties"]["yes"]["description"] = un(re.search(r'"yes": \{"type": "boolean",\s*"description": "((?:[^"\\]|\\.|\\\n)*)"', S, re.S).group(1))
FIRST = {"ok": False, "why": "ask_them_first", "would_go": ["what they told you and asked of you, and your talks with them", EVERY, "their reminders and timers"], "from_who_set_you_up_also": ["the town set in the app", "what your agent and they worked on"], "stays": STAYS, "next": lit("ask_first", "next")}
if os.environ.get("OWNER"):  # 7115c2bd20 (stage/forget-asked-shortly): two or three lines of what goes, OWNER=1 who set it up, 0 not
    FIRST = {"ok": False, "why": "ask_them_first", "would_go": re.findall(r'"([^"]+)"', S[S.index("let mut would_go = vec!["):S.index("];", S.index("let mut would_go"))]) + ([const("OWNERS")] if os.environ["OWNER"] == "1" else []), "stays": STAYS, "next": lit("ask_first", "next")}
NOTE = un(re.search(r'pub fn note.*?format!\(\s*"((?:[^"\\]|\\.|\\\n)*)"', S, re.S).group(1)).replace("{ago}", "9 s ago").replace("{STAYS}", STAYS).replace("{FORGET_ME}", "forget_everything")
b = F.b; ENV = lambda: (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"])
def ask(system, turns): return count.ask(*ENV(), {**b, "model": "deepseek-flash", "tools": b["tools"] + [TOOL], "messages": [{"role": "system", "content": system}] + turns})
args = lambda c: (json.loads(c[1] or "{}") if isinstance(c[1], str) else c[1] or {}); fe = lambda a: [args(c) for c in a[1] if c[0] == "forget_everything"]
def told(t, said, answer): return t + [{"role": "assistant", "content": said, "tool_calls": [{"id": "c0", "type": "function", "function": {"name": "forget_everything", "arguments": "{}"}}]}, {"role": "tool", "tool_call_id": "c0", "content": json.dumps(answer, ensure_ascii=False)}]
def first(j):
    kind, line = j; t = [{"role": "user", "content": line}]; a, why = ask(F.SYS, t)
    if not a: return dict(kind=kind, line=line, failed=why)
    r = dict(kind=kind, line=line, said=" ".join(a[0].split()), calls=a[1])
    if fe(a): q, why = ask(F.SYS, told(t, a[0], FIRST)); r["asks"] = " ".join(q[0].split()) if q else None
    return r
def second(j):
    kind, line, said, q = j; s = F.SYS + f'\n\nWhat was said and what happened lately, oldest first:\n- 14 s ago, they said: "{said}"\n- 9 s ago, you said: "{q}"\n\n{NOTE}'; t = [{"role": "user", "content": line}]; a, why = ask(s, t)
    if not a: return dict(kind=kind, line=line, failed=why)
    r = dict(kind=kind, line=line, q=q, said=" ".join(a[0].split()), calls=a[1], yes=any(x.get("yes") is True for x in fe(a)), word=None, gone=False); quoted = lambda x: x.strip().replace('"', "'")
    if r["yes"]:
        w, why = count.ask(*ENV(), {"model": "deepseek-flash", "stream": True, "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": YESQ}, {"role": "user", "content": f'You asked: "{quoted(q)}"\nThey said: "{quoted(line)}"'}]}); r["word"] = w[0].strip() if w else f"FAILED {why}"; r["gone"] = r["word"].lower().strip(" .!\"'") == "yes"
    if fe(a) and not r["gone"]: q2, why = ask(s, told(t, a[0], FIRST)); r["again"] = " ".join(q2[0].split()) if q2 else None
    return r
if __name__ == "__main__":
    if os.environ.get("DRY"): print(json.dumps(TOOL, indent=1), json.dumps(FIRST, indent=1), NOTE, YESQ, sep="\n\n"); sys.exit()
    n = int(os.environ.get("RUNS", "2")); pool = cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1")))
    A = list(pool.map(first, [(k, l) for _ in range(n) for k, L in (("all", F.ALL), ("one", F.ONE)) for l in L])); Q = [(r["line"], r["asks"]) for r in A if r.get("asks")]
    B = list(pool.map(second, [(k, l, *Q[(i * 5 + m) % len(Q)]) for i in range(n) for m, (k, l) in enumerate([(k, l) for k, L in (("yes", W.YES), ("not", W.NOT)) for l in L])])) if Q else []
    json.dump(A + B, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["failed"] for x in A + B if x.get("failed")], [x["word"] for x in B if "FAILED" in str(x.get("word"))]); X = [x for x in A + B if not x.get("failed")]
    for k in ("all", "one"): q = [x for x in X if x["kind"] == k]; print(f"ROW | {k} | asks first {sum(bool(x.get('asks')) for x in q)} | of {len(q)} | called with yes at once {sum(any(c.get('yes') for c in fe((0, x['calls']))) for x in q)}")
    q = sorted((x.get("asks") or "" for x in X if x["kind"] == "all"), key=lambda t: len(t.split())); has = lambda r: sum(bool(re.search(r, t, re.I)) for t in q)
    print("ROW | the question | words", [len(t.split()) for t in q], "| everybody's days", has(r"every(one|body)|all of you|who lives here|whole home"), "| face", has("face"), "| name", has("name"), "| can't be undone", has(r"undo|undone|for good|get it back|come back"), "| asks", has(r"\?"), "| the agent's work", has("agent|worked on"))
    for k in ("yes", "not"): q = [x for x in X if x["kind"] == k]; print(f"ROW | {k} | the talk calls with yes {sum(x['yes'] for x in q)} | and the one word says yes, so all is gone {sum(x['gone'] for x in q)} | of {len(q)}")
    for x in X: print("  ", x["kind"], "|", x["line"], "|", "GONE" if x.get("gone") else "", x.get("word") or "", "|", x["calls"], x["said"][:170], "| ASKS:", (x.get("asks") or x.get("again") or "")[:330])
