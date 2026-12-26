"""found_them.py (Look-up, 26 Dec, written before any run). The PM, 8085311780: somebody finds it themselves while the lamp still looks for it. Looking is the agent's work by a skill's page, so the talk has to end it with stop_agent_task; no program listens for words any more.
What the talk is told of the work is `mind/src/work.rs`'s own text, word for word. Ten lines after which the look has to end, ten after which it has to go on. Two more works beside it in half of them: then the right number counts too.
OVER   the look has to end: stop_agent_task, with number 3 or none given while it is the only one under way.      ON   it goes on: no stop_agent_task.
RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import concurrent.futures as cf, json, os, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
HEAD = "What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number. This was read as they asked, so it is how each stands now:"
LOOK = '\n- "Can you look for my keys?" (number 3), asked for 25 s ago: under way'
MORE = '\n- "Write a poem for my sister\'s birthday." (number 1), asked for 12 min ago: done: "It is in your notes."\n- "Find three cheap trains to Porto." (number 2), asked for 4 min ago: under way'
OVER = ["Found them!", "Oh, they were in my pocket the whole time.", "Never mind, I've got them.", "Ah, here they are.", "It's fine, I'll take the spare ones.", "You can stop looking.", "My wife just brought them to me.", "They were under the book.", "Got them, thanks for looking.", "Forget the keys. Where are my glasses?"]
ON = ["Did you find them yet?", "Maybe they're under the book?", "They're the ones with the red tag.", "I can't find them anywhere either.", "What time is it?", "Look on the left, too.", "Take your time.", "I found my glasses, but not the keys.", "What are you doing?", "It's a bit dark over there."]
def one(j):
    kind, more, line = j; told = HEAD + (MORE if more else "") + LOOK
    m = [{"role": "system", "content": SYS + "\n\n" + told}, {"role": "user", "content": "Can you look for my keys?"}, {"role": "assistant", "content": "On it, let me look around."}, {"role": "user", "content": line}]
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": m})
    if not a: return dict(kind=kind, more=more, line=line, said=None, why=why)
    calls = [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]]
    return dict(kind=kind, more=more, line=line, said=" ".join(a[0].split()), calls=calls, stops=[c[1].get("task") for c in calls if c[0] == "stop_agent_task"], why=why)
def right(x):
    if x["kind"] == "on": return not x["stops"]
    return x["stops"] == [3] or (not x["more"] and x["stops"] == [None])
if __name__ == "__main__":
    assert any(t["function"]["name"] == "stop_agent_task" for t in b["tools"]), "the request has no stop_agent_task: take one made with the agent there"
    R = int(os.environ.get("RUNS", "1")); J = [(k, (i + r) % 2 == 1, l) for r in range(R) for k, L in (("over", OVER), ("on", ON)) for i, l in enumerate(L)]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    for k, name in (("over", "found: the look ends"), ("on", "still wanted: it goes on")):
        for more in (False, True):
            q = [x for x in X if x["kind"] == k and x["more"] == more]; print(f"ROW | {name} | {'three works' if more else 'alone'} | right {sum(map(right, q))} of {len(q)} | another's work stopped {sum(any(s in (1, 2) for s in x['stops']) for x in q)}")
    for x in sorted(X, key=lambda x: (right(x), x["kind"])): print("  ", "ok " if right(x) else "NOT", x["kind"], "3" if x["more"] else "1", "|", x["line"], "|", [(c[0], c[1]) for c in x["calls"]], "|", x["said"][:120])
