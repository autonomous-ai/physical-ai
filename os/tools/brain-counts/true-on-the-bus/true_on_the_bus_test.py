"""python3 -B -I true_on_the_bus_test.py: a small true story trips no row, and one lie for each row trips that row."""
import contextlib, copy, importlib.util, io, os

spec = importlib.util.spec_from_file_location("tool", os.path.join(os.path.dirname(os.path.abspath(__file__)), "true_on_the_bus.py"))
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


def story():
    yes, no = {"open": True, "why": "name"}, {"open": False}
    def turn(at, line, state): return "hearing/turn", at, {"line": line, "state": state}
    def act(at, ask, status, kind, what, **more): return "act/progress", at, {"id": ask, "status": status, "kind": kind, "what": what, "took_ms": 900, **more}
    listed = [{"n": 1, "kind": "heard", "ref": "line-1", "heard": {"called": yes}}, {"n": 2, "kind": "said", "ref": "d-1-s1"},
              {"n": 3, "kind": "heard", "ref": "line-2", "heard": {"called": no}, "to_the_lamp": True}]
    def now(at, ask): return "act/now", at, {"head": {"now": ask and {"id": ask}, "waiting": []}}
    def world(at, doing, entries): return "world/state", at, {"self": {"doing": [{"who": "body", "what": w} for w in doing]}, "happened": {"entries": entries}}
    rows = [
        ("gate/senses", 0, {"open": True}), turn(10, "line-1", "speaking"), turn(11, "line-1", "ended"),
        ("hearing/line", 11.1, {"line": "line-1", "final": True}), ("call/verdict", 11.2, {"line": "line-1", "settled": True, "called": yes}),
        ("voice/state", 12, {"state": "speaking"}), ("voice/state", 14, {"state": "speaking"}), ("voice/state", 14.2, {"state": "resting"}),
        ("voice/saying", 12, {"of": "d-1-s1", "at": 0, "from": 0, "to": 48_000}),
        act(12.5, "m-1", "started", "move", "nod", asked_by="line-1"), now(12.6, "m-1"), world(12.7, ["nod"], listed[:1]),
        act(14, "m-1", "done", "move", "nod"), now(14.1, None), world(14.1, [], listed[:1]),
        act(14.1, "d-1-s1", "done", "speech", "say", heard=20),
        ("mind/decision", 14.2, {"id": "d-1", "cause": "line", "cause_id": "line-1", "said": True, "over": "whole", "acts": []}),
        act(20, "m-2", "started", "move", "dance"), turn(21, "line-2", "speaking"), turn(21.5, "line-2", "ended"),
        ("hearing/line", 21.6, {"line": "line-2", "final": True}), ("call/verdict", 21.6, {"line": "line-2", "settled": True, "called": no, "kind": "stop"}),
        ("act/request", 21.7, {"id": "line-2", "from": "gate", "action": {"kind": "stop", "what": "said"}, "at_us": 21_700_000, "said_us": 21_500_000}),
        act(21.9, "m-2", "stopped", "move", "dance", why="user_interrupted", by_ask="line-2"), world(22, [], listed), world(400, [], listed),
    ]
    return [(topic, 1.79e9 + at, body) for topic, at, body in rows]


def tripped(rows):
    with contextlib.redirect_stdout(io.StringIO()):
        out = tool.judge(sorted(rows, key=lambda row: row[1]), 3)
    return [says for _, says, _, wrong in out.rows if wrong], out.rows


def without(rows, pick): return [row for row in rows if not pick(*row)]
def is_act(ask, *status): return lambda topic, at, b: topic == "act/progress" and b["id"] == ask and b["status"] in status
def more(rows, *new): return rows + [(topic, 1.79e9 + at, body) for topic, at, body in new]


def changed(rows, pick, change):
    rows = copy.deepcopy(rows)
    for row in rows:
        if pick(*row):
            change(row[2])
    return rows


def shifted(rows, pick, by): return [(t, at + by * pick(t, at, b), b) for t, at, b in rows]
def topic(name, **has): return lambda t, at, b: t == name and all(b.get(k) == v for k, v in has.items())
def entry(n, **new): return lambda b: [e.update(new) for e in b["happened"]["entries"] if e["n"] == n]
def drop(n): return lambda b: b["happened"].update(entries=[e for e in b["happened"]["entries"] if e["n"] != n])


good = story()
assert tripped(good)[0] == [], tripped(good)[0]
end = lambda ask, status, **m: {"id": ask, "status": status, "kind": "move", "what": "nod", **m}
old = [("gate/stop", at, {"id": b["id"], "by": "said", "at_us": b["at_us"], "said_us": b["said_us"]}) if name == "act/request" else (name, at, b) for name, at, b in good]
assert tripped(old)[0] == [] and [n for _, says, n, _ in tripped(old)[1] if "within a second of a stop" in says] == [1]
lies = {
    "an act that began has its end": without(good, is_act("m-1", "done")),
    "one end, not two that differ": more(good, ("act/progress", 14.5, end("m-1", "failed", why="x"))),
    "nothing of an act after its end": more(good, ("act/progress", 14.5, end("m-1", "started"))),
    "what it is doing now hasn't ended a second ago": more(good, ("act/now", 16, {"head": {"now": {"id": "m-1"}}})),
    "an act it is doing hasn't ended a second ago": more(good, ("world/state", 16, {"self": {"doing": [{"what": "nod"}]}, "happened": {"entries": []}})),
    "it is `speaking` only with something to say": more(good, ("voice/state", 40, {"state": "speaking"}), ("voice/state", 42, {"state": "speaking"}), ("voice/state", 42.1, {"state": "resting"})),
    "it isn't `thinking` for more than 20 s in one go": more(good, *[("voice/state", 40 + s, {"state": "thinking"}) for s in range(25)]),
    "it doesn't hold a begun talk for more than 10 s": more(good, *[("voice/state", 40 + s, {"state": "listening", "holds": True}) for s in range(15)]),
    "a talk's last part has its end, but where it was cut": changed(good, topic("voice/saying"), lambda b: b.pop("to")),
    "a talk ends within 5 s of its last word": shifted(good, is_act("d-1-s1", "done"), 9),
    "a line that began has ended": more(good, ("hearing/turn", 50, {"line": "line-9", "state": "speaking"})),
    "a line that ended is settled": without(good, topic("call/verdict", line="line-1")),
    "a settled verdict stays": more(good, ("call/verdict", 13, {"line": "line-1", "settled": True, "called": {"open": False}})),
    "a line that ended has its reading": without(good, topic("hearing/line", line="line-1")),
    "a stop said is told as said to the lamp": changed(good, topic("world/state"), entry(3, to_the_lamp=False)),
    "a stop said is in its list": changed(good, topic("world/state"), drop(3)),
    "what it was at ends within a second of a stop": shifted(good, is_act("m-2", "stopped"), 3),
    "a line settled as a stop has stopped it": without(good, topic("act/request")),
    "a line is for the lamp exactly if it was settled so": changed(good, topic("world/state"), entry(1, heard={"called": {"open": False}})),
    "words that were heard are in its list": changed(good, topic("world/state"), drop(2)),
    "an answer that is over `whole` was heard": changed(good, is_act("d-1-s1", "done"), lambda b: b.update(heard=0)),
    "an answer that was said is told as over": changed(good, topic("mind/decision"), lambda b: b.pop("over")),
    "with the senses shut nobody is heard": more(good, ("gate/senses", 60, {"open": False}), *[("hearing/turn", 63, {"line": "line-1", "state": "speaking"})]),
    "the line it names was heard": more(good, ("act/progress", 200, end("m-7", "done", asked_by="line-77"))),
    "the ask that took its turn exists": more(good, ("act/progress", 200, end("m-7", "stopped", by_ask="m-99"))),
}
names = [says for _, says, _, _ in tripped(good)[1]]
assert sorted(names) == sorted(lies), set(names) ^ set(lies)
for says, rows in lies.items():
    assert says in tripped(rows)[0], (says, tripped(rows)[0])
print(f"ok: a true story trips none of {len(names)} rows, and each of {len(lies)} lies trips its own")
