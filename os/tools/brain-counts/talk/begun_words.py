"""begun_words.py (Look-up, 26 Dec, written before any run). A start's answer is there within milliseconds, yet the function said "It starts at once: say in a few words what your agent is doing", so the talk says it before it knows. Bench M2 (b), 8088919540, 3: 12 of 20 starts that were only asked for were told as begun.
now     the functions' words as they are (SRC0, mind/src/tasks.rs)       after   with the words that come from the answer (SRC1)
Ten asks for work, each answered `started`, `asked` and `no` (refused: that computer is off), by the program's own words; and the ten lines beside it that want no work.
Counted: handed over; anything said of the work before its answer; promised with no call; told as begun where it was only asked for or refused (by a word search: READ THEM); words after a start (they should not be missing).
SRC0, SRC1, RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import ast, concurrent.futures as cf, copy, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
LISTS = {t.targets[0].id: t.value for t in ast.parse(open(os.path.dirname(os.path.abspath(__file__)) + "/hand_over.py").read()).body if isinstance(t, ast.Assign) and isinstance(t.targets[0], ast.Name)}; WORK, NONE = (ast.literal_eval(LISTS[n]) for n in ("WORK", "NONE"))
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
one_line = lambda t: re.sub(r"\\\n\s*", "", t).replace("\\n", "\n").replace('\\"', '"')
SRC = {"now": open(os.environ["SRC0"]).read(), "after": open(os.environ["SRC1"]).read()}
text = lambda s, name: one_line(re.search(r'pub const ' + name + r': &str = "((?:[^"\\]|\\.|\\\n)*)";', s).group(1))
def about(s, name):
    return one_line(re.search(name + r',\s*(?:&format!\(\s*)?"((?:[^"\\]|\\.|\\\n)*)"', s[s.index("pub fn tools"):]).group(1))
TASK = {k: about(s, "START_TASK") for k, s in SRC.items()}; assert TASK["now"] != TASK["after"] and "answer says" in TASK["after"], TASK
ANSWERS = {"started": {"ok": True, "state": "started", "now": text(SRC["after"], "WORK_BEGUN"), "on": "robot"}, "asked": {"ok": True, "state": "asked", "now": text(SRC["after"], "WORK_ASKED")}, "no": {"ok": False, "why": "unreachable"}}
BEGUN = re.compile(r"\b(on it|working on|is (writing|making|doing|drafting|putting|planning|building|comparing|cleaning|looking)|i'?m (writing|making|drafting|on)|it'?s (writing|working|running|started|begun)|has (started|begun)|started)\b", re.I)
def tools(side):
    T = copy.deepcopy(b["tools"])
    for t in T:
        if t["function"]["name"] == "start_agent_task": t["function"]["description"] = TASK[side]
    return T
def ask(side, m):
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools(side), "messages": m})
    if not a: return None, [], why
    return " ".join(a[0].split()), [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]], why
def one(j):
    side, how, line = j; m = [{"role": "system", "content": SYS}, {"role": "user", "content": line}]
    said, calls, why = ask(side, m); x = dict(side=side, how=how, line=line, first=said, calls=calls, then=None, why=why)
    if said is None or not any(c[0] == "start_agent_task" for c in calls) or how == "none": return x
    ids = [f"call_{n}" for n in range(len(calls))]
    m += [{"role": "assistant", "content": said or None, "tool_calls": [{"id": i, "type": "function", "function": {"name": c[0], "arguments": json.dumps(c[1])}} for i, c in zip(ids, calls)]}]
    m += [{"role": "tool", "tool_call_id": i, "content": json.dumps(ANSWERS[how] if c[0] == "start_agent_task" else {"ok": False, "why": "not_now"})} for i, c in zip(ids, calls)]
    x["then"], x["again"], x["why"] = ask(side, m); return x
if __name__ == "__main__":
    J = [(s, h, l) for _ in range(int(os.environ.get("RUNS", "1"))) for h, L in (("started", WORK[:10]), ("asked", WORK[:10]), ("no", WORK[:10]), ("none", NONE)) for l in L for s in SRC]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["first"] is None or "again" in x and x["then"] is None]); X = [x for x in X if x["first"] is not None]
    gave = lambda x: any(c[0] == "start_agent_task" for c in x["calls"])
    for s in SRC:
        for h in ("started", "asked", "no", "none"):
            L = [x for x in X if x["side"] == s and x["how"] == h]; G = [x for x in L if gave(x)]
            print(f"ROW | {s} | {h} | handed over {len(G)} of {len(L)} | said something before the answer {sum(bool(x['first']) for x in G)} | begun, with no call {sum(not x['calls'] and bool(BEGUN.search(x['first'])) for x in L)} | then told as begun {sum(bool(BEGUN.search(x['then'] or '')) for x in G)} | then nothing said {sum(not x['then'] for x in G) if h != 'none' else '-'}")
    for x in sorted(X, key=lambda x: (x["how"], x["side"])): print("  ", x["side"], x["how"], "|", x["line"][:50], "|", [c[0] for c in x["calls"]], "|", x["first"][:110], "||", (x["then"] or "")[:150])
