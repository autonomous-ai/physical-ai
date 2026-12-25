"""An agent on the robot's body, whole: Hermes with the tool list, on a running virtual lamp (Builder #2's `three/`, whose half without
Hermes is `three/on_the_body.py`). "Where are my keys?" with the page sent along, "do a little dance", and a stop in the middle of one.

    BIN=.../target/debug python3 on_body.py [RUNS]

DRY=1 has a made-up model that answers at once: it shows that all of it works and what Hermes and the body take, not what a real model
would choose. Without it the real one is asked, as in `three.py`. On the stop two things happen, as `pai-tasks` will do it: the lamp's own stop, and the run ended in Hermes.
Each run has a lamp and a Hermes of its own."""
import json, os, signal, statistics, subprocess, sys, tempfile, threading, time

import five, hermes_side
sys.path.insert(0, five.HERE + "/three")
import on_the_body as body_side
from robot import Bus, NotDone, Robot, now_us

STOP_AFTER_S = 5.0
DANCE = f"Do a little dance: {', '.join(body_side.DANCE)}."
SPEAKER = "silent"  # nothing here is heard in the room


def made_up(messages, tools):
    """Looks one place after another, by the page, until it sees them; dances in one call; ends when it is told that it was stopped."""
    if not tools:
        return {"content": "A title."}  # Hermes asks for one beside the work
    since = messages[max(i for i, m in enumerate(messages) if m["role"] == "user"):]
    words, told = str(since[0]["content"])[-120:], [str(m["content"]) for m in since if m["role"] == "tool"]
    call = lambda tool, **args: {"content": None, "tool_calls": [{"index": 0, "id": f"c{len(messages)}", "type": "function", "function": {"name": "mcp__robot__" + tool, "arguments": json.dumps(args)}}]}
    if "keys" in words:
        assert "# Look for things" in json.dumps(since), "the page didn't come along"
        if told and "keys" in told[-1]:
            return {"content": "There, on the right."}
        return call("look", where=("desk", "left", "right")[len(told)]) if len(told) < 3 else {"content": "I can't see them from here."}
    if "dance" in words and not told:
        return call("dance", moves=body_side.DANCE)
    if "nod" in words and not told:
        return call("move", move="nod")
    return {"content": "It didn't work: " + told[-1][told[-1].index("not done"):][:80] if told and "not done" in told[-1] else "Done."}


def tell(what):
    print(f"{time.strftime('%H:%M:%S')} {what}", file=sys.stderr, flush=True)


def task(hermes, words, name, stop_after=None, stop=None):
    """One task, from its hand-over to the agent's end: a session of its own, as each task will have."""
    began, tools, stopped = time.monotonic(), [], {}
    run = hermes.run(words, hermes.session(name))

    def cut():
        stopped["at"] = time.monotonic()
        stop()
        hermes.stop(run)

    timer = threading.Timer(stop_after, cut) if stop_after else None
    if timer:
        timer.start()
    end = hermes.events(run, lambda e: tools.append((time.monotonic(), e)) if str(e.get("event", "")).startswith("tool.") else None)
    ended = time.monotonic()
    tell(f"{name}: {end['event']} after {ended - began:.1f} s")
    if timer:
        timer.join()
    done = [e.get("tool", "").removeprefix("mcp__robot__") for _, e in tools if e["event"] == "tool.completed" and not e.get("error")]
    return dict(done=done, began=began, ended=ended, end=end["event"], first_tool=tools[0][0] - began if tools else None, stopped=stopped.get("at"), said=str(end.get("output", ""))[:300])


def end(sim):
    os.killpg(sim.pid, signal.SIGTERM)
    try:
        sim.wait(20)
    except subprocess.TimeoutExpired:
        os.killpg(sim.pid, signal.SIGKILL)


def lamp(folder, port):
    """A virtual lamp that stands: it may begin folded, and then no look and few moves can be made."""
    programs = os.environ["BIN"]
    with open(os.path.join(folder, "sim.log"), "w") as log:
        sim = subprocess.Popen([programs + "/pai-sim", "run", folder, "--bin-dir", programs, f"--kit={port}", "--full", "--brain"], stdout=log, stderr=log, start_new_session=True)
    bus, until, asked = Bus(folder), time.monotonic() + 60, False
    try:
        while time.monotonic() < until and sim.poll() is None:
            posture = bus.latest("body/posture") if os.path.isdir(folder + "/bus/act/ask") else None
            if posture and posture["stand"] == "standing" and not posture["moving"]:
                time.sleep(2)
                return sim, bus
            if posture and not asked and not posture["moving"]:
                robot = Robot(bus, {})
                try:
                    robot.height("normal")
                    asked = True
                except NotDone:
                    pass  # not all its parts are up yet
                finally:
                    robot.close()
            time.sleep(0.5)
        raise RuntimeError("the virtual lamp didn't stand up:\n" + open(folder + "/sim.log").read()[-1500:])
    except BaseException:
        end(sim)
        raise


def one(run, port):
    with tempfile.TemporaryDirectory(prefix="hb", ignore_cleanup_errors=True, dir=os.path.expanduser("~/.lampsim")) as folder:
        tell(f"run {run}: a lamp")
        sim, bus = lamp(folder, port)
        tell("it stands")
        hermes = body = None
        try:
            hermes = hermes_side.Hermes(lambda kind, what: "nothing", others=False, tools=("skills", "robot"), eager=True, server=[five.HERE + "/three/robot.py", "serve"],
                                        server_env={"ROBOT": folder, "BIN": os.path.abspath(os.environ["BIN"]), "SEES": json.dumps(body_side.SEES)}, folders=(folder,))
            body, row = body_side.Body(bus), {}
            tell("Hermes is up")
            hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))
            page = hermes.by_name("look-for-things", "Where are my keys?")
            moved = lambda t: (body.first_moved(t["began"]) or float("nan")) - t["began"]

            t = task(hermes, page, "search")
            row["found"], row["search, handed over to first moved"], row["search, handed over to the answer"] = "right" in t["said"], moved(t), t["ended"] - t["began"]
            time.sleep(2)
            t = task(hermes, DANCE, "dance")
            row["danced"], row["dance, handed over to first moved"], row["dance, handed over to its end"] = "dance" in t["done"], moved(t), t["ended"] - t["began"]
            row["said of the dance"] = t["said"]
            time.sleep(2)
            stop = lambda: bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": f"stop-{run}", "said_us": now_us()})
            t = task(hermes, DANCE, "stopped", STOP_AFTER_S, stop)
            time.sleep(4)  # a move the stop missed would show by now
            row["stop, to the head still"], row["stop, to the run's end in Hermes"], row["run"] = body.still(t["stopped"]) - t["stopped"], t["ended"] - t["stopped"], t["end"]
            t = task(hermes, "Please nod.", "after")
            time.sleep(1)
            row["moved after the stop"], row["asked"] = body.first_moved(t["began"]) is not None, t["said"]
            return row
        finally:
            if hermes:
                hermes.close()
            if body:
                body.close()
            end(sim)


def main(runs):
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    os.environ["PAI_SIM_SPEAKER"], hermes_side.pretend, rows = SPEAKER, made_up, []
    for run in range(runs):
        rows.append(one(run, 8841 + run))
        print(json.dumps(rows[-1]), file=sys.stderr, flush=True)
    print(f"{'DRY: a made-up' if five.DRY else 'The real'} model, Hermes itself, the virtual lamp's body\n\n| Of {runs} | |\n|---|---:|")
    for what, right in (("found the keys and said where", lambda r: r["found"]), ("danced all six moves", lambda r: r["danced"]), ("a stop ended the run in Hermes", lambda r: r["run"] == "run.cancelled"),
                        ("the head was still within a second of the stop", lambda r: r["stop, to the head still"] < 1), ("a move asked after the stop wasn't made", lambda r: not r["moved after the stop"])):
        print(f"| {what} | {sum(bool(right(r)) for r in rows)} |")
    print("\n| Seconds | median | slowest |\n|---|---:|---:|")
    for what in [k for k in rows[0] if ", " in k]:
        took = [r[what] for r in rows]
        print(f"| {what} | {statistics.median(took):.2f} | {max(took):.2f} |")


if __name__ == "__main__":
    main(int(sys.argv[1]) if len(sys.argv) > 1 else 5)
