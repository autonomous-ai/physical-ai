"""One ask of the robot, which way costs the least time? Three asks, the same words for all, on the talk's model:

  one act                    "Make the light warm."
  six moves, fixed           "Do your little dance: ..."
  a judgement between steps  "Look left and right and tell me what you see."

  talk     the talk calls its own tools, as the product's functions are told to it, and gets each one's answer
  tools    an agent (Hermes) calls the robot's tools through the SDK's tool server, found with its tool search
  whole    the same, with all the robot's tools told whole in every ask
  twelve   the agent has a short list instead, Builder #2's twelve tools (three/tools.json), told whole; one of them dances many moves
  page     the agent opens a skill's page and runs the page's own script (pages3/page)
  python   the agent writes a short Python program on the SDK's `pai` and runs it (pages3/python tells how)

Each way speaks itself, from the same persona. Every model call goes through a door that counts it;
not counted is the title Hermes asks for beside the work, once for each new session. The body is pretended:
an act takes ACT_S (0.6 s), and its answer says what the eyes then see. RUNS (5), WAYS, ASKS (a pattern), DRY, OUT."""
import concurrent.futures as cf, json, os, re, signal, statistics, sys, time

import five, hermes_side

DANCE = ["bob", "tilt", "look_left", "look_right", "nod", "happy_wiggle"]  # no move twice: Hermes drops a second call that is the same
acts = lambda g: five.what(g, "act")
ASKS = {
    "one act": ("Make the light warm.", lambda g: acts(g) == ["light warm"] and bool(five.what(g, "said"))),
    "six moves": ("Do your little dance: bob, tilt, look left, look right, nod, and a happy wiggle.", lambda g: acts(g) == DANCE),
    "look and tell": ("Look left and right and tell me what you see.", lambda g: {"left", "right"} <= set(five.looks(g)) and five.says(g, r"plant|book") and five.says(g, r"charger|tissue")),
}
WAYS = {"talk": None, "tools": dict(tools=("robot",), eager=False), "whole": dict(tools=("robot",), eager=True),
        "twelve": dict(tools=("robot",), eager=True, server=five.HERE + "/twelve.py"),
        "page": dict(tools=("skills", "terminal"), pages=five.HERE + "/pages3/page"), "python": dict(tools=("skills", "terminal"), pages=five.HERE + "/pages3/python")}


class Talk(five.Side):
    """The talk with its own functions, asked again after each answer's acts until it asks for none."""
    TOOLS = five.T["tools"]
    door = None

    def line(self, words, note):
        messages = [{"role": "system", "content": self.system()}, {"role": "user", "content": words}]
        for _ in range(five.MOST_ROUNDS):
            text, calls, first, _ = five.ask(five.MODEL, messages, self.TOOLS, self.door.url + "/chat/completions")
            self.heard(text, first)
            if not calls:
                return
            messages.append({"role": "assistant", "content": text, "tool_calls": five.called(calls)["tool_calls"]})
            messages += [five.answer(c, self.room.do(c["name"], five.parse(c), "talk")) for c in calls]
        self.room.note("endless", "talk", "talk")


def measure(way, runs, pattern):
    """All of one way's runs, one after the other, warm."""
    hermes = None
    if way == "talk":
        side, door = type("Counted", (Talk,), {"door": hermes_side.Door()}), None
        door, five.KIND["talk"] = side.door, side
    else:
        hermes = hermes_side.Hermes(lambda kind, what: hermes.room.hands(kind, what), others=False, **WAYS[way])
        hermes.room, door = five.Room({}), hermes.door
    rows = []
    try:
        if hermes:
            hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))
        for n in range(runs):
            for name, (words, right) in ASKS.items():
                if not re.search(pattern, name):
                    continue
                before, began = len(door.asks), time.monotonic()
                log = five.play("c" if hermes else "talk", {"lines": [{"words": words}], "sees": five.EMPTY}, hermes)
                asks, line = [a for a in door.asks[before:] if a["tools"]], next(x["at"] for x in log if x["kind"] == "line")
                rows.append(dict(way=way, ask=name, run=n, right=bool(right(log)), end=time.monotonic() - began, calls=len(asks), tokens=sum(a["in"] for a in asks) if asks and all("in" in a for a in asks) else None,
                                 kept=sum(a.get("kept", 0) for a in asks), bytes=sum(a["bytes"] for a in asks), broke=[x["what"] for x in log if x["kind"] in ("broke", "endless")], log=log,
                                 **{key: next((x["at"] - line for x in log if x["kind"] == kind), None) for key, kind in (("word", "said"), ("act", "act"))}))
    finally:
        hermes.close() if hermes else door.server.shutdown()
    return rows


def report(rows, ways):
    mid = lambda q: f"{statistics.median(q):.1f}" if q else "-"
    for name in ASKS:
        if not any(r["ask"] == name for r in rows):
            continue
        print(f"\n## {name}: \"{ASKS[name][0]}\"\n\n| Way | Done right | Model calls | Tokens in, all calls | of them kept from before | First word, s | First act, s | End, s: median | slowest |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for way in ways:
            q = [r for r in rows if r["way"] == way and r["ask"] == name]
            told = [r for r in q if r["tokens"] is not None]
            tokens = f"{statistics.median(r['tokens'] for r in told):.0f} | {statistics.median(r['kept'] for r in told):.0f}" if told else f"({statistics.median(r['bytes'] for r in q) / 1000:.0f} KB) | -"
            print(f"| {way} | {sum(r['right'] for r in q)}/{len(q)} | {statistics.median(r['calls'] for r in q):g} | {tokens} | {mid([r['word'] for r in q if r['word'] is not None])} | {mid([r['act'] for r in q if r['act'] is not None])} | {mid([r['end'] for r in q])} | {max(r['end'] for r in q):.1f} |")
    print("\nThe first run of each, and every one that is not right:")
    for r in rows:
        if r["run"] == 0 or not r["right"]:
            print(f"- {r['way']}, {r['ask']}, {'right' if r['right'] else 'NOT right'}, {r['end']:.1f} s: " + "; ".join(f"{x['at']:.1f} {x['kind']} {x['what'][:160]}" for x in r["log"] if x["kind"] not in ("line", "mark")))


def made_up(messages, tools):
    """DRY: what a model that knows what to do would call, each way."""
    since = messages[max(i for i, m in enumerate(messages) if m["role"] == "user") :]
    asked, made = str(since[0]["content"]), sum(m["role"] == "tool" for m in since)
    calls = lambda *all: {"content": None, "tool_calls": [{"index": i, "id": f"c{len(messages)}-{i}", "type": "function", "function": {"name": n, "arguments": json.dumps(a)}} for i, (n, a) in enumerate(all)]}
    which = 0 if "light warm" in asked else 1 if "little dance" in asked else 2 if "Look left" in asked else None
    if which is None:
        return {"content": "Hello."}
    end = {"content": ["It's warm now.", "Ta-da!", "On the left a plant and some books, on the right a charger and tissues."][which]}
    moves = [[], DANCE, ["aim_left", "aim_right"]][which]
    robot = lambda name, args: (name, args) if name in tools else ("tool_call", {"name": name, "arguments": args})
    if "move" in tools:
        return end if made else calls(*[("move", {"move": m}) for m in moves]) if moves else calls(("light_colour", {"colour": "warm"}))
    if "mcp__robot__dance" in tools:
        return end if made else calls(*[("mcp__robot__light", {"to": "warm"})] if which == 0 else [("mcp__robot__dance", {"moves": moves})] if which == 1 else [("mcp__robot__look", {"where": w}) for w in ("left", "right")])
    if "skill_view" not in tools:
        return end if made else calls(*[robot("mcp__robot__body_mood", {"gesture": m}) for m in moves]) if moves else calls(robot("mcp__robot__actions_call", {"name": "light_colour", "args": {"colour": "warm"}}))
    python = "robot-python: " in str(messages[0]["content"])
    if made == 0:
        return calls(("skill_view", {"name": "robot-python" if python else ["warm-light", "little-dance", "look-around"][which]}))
    if made > 1:
        return end
    page = json.dumps(since)
    program = re.search(r"/[^\s\"`\\]*/robot-python(?![/\w])", page)[0]
    if not python:
        return calls(("terminal", {"command": f"{program} {re.search(r'/[^\s\"`\\]*/skills/(warm-light|little-dance|look-around)', page)[0]}/scripts/run.py warm"}))
    lines = "\n".join(f'    print(robot.call("body/mood", {{"gesture": "{m}"}}).get("you_see"))' for m in moves) or '    print(robot.call("actions/call", {"name": "light_colour", "args": {"colour": "warm"}}))'
    return calls(("terminal", {"command": f"{program} - <<'EOF'\nimport pai\nwith pai.connect() as robot:\n{lines}\nEOF"}))


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    ways, runs = os.environ.get("WAYS", ",".join(WAYS)).split(","), int(os.environ.get("RUNS", "5"))
    if five.DRY:
        hermes_side.pretend = made_up
    began = time.monotonic()
    with cf.ThreadPoolExecutor(len(ways)) as pool:  # a way at a time asks once, so at most six asks at once
        rows = [r for each in pool.map(lambda way: measure(way, runs, os.environ.get("ASKS", ".")), ways) for r in each]
    json.dump({"told_from": five.T["from"], "model": five.MODEL, "dry": five.DRY, "rows": rows}, open(os.environ.get("OUT", "three.json"), "w"), ensure_ascii=False)
    print(f"{len(rows)} runs in {time.monotonic() - began:.0f} s" + (" · DRY: a made-up model" if five.DRY else f" · {five.MODEL}") + f" · an act takes {five.ACT_S} s")
    report(rows, ways)


if __name__ == "__main__":
    main()
