#!/usr/bin/env python3
"""The robot's acts, twelve of them, for the test of which way costs least (the PM, #12831 c8051287008): the same acts for a skill's script,
for a program an agent writes, and for an agent that calls tools. Off the lamp: on the virtual lamp's bus alone.

    robot.py TOOL [JSON]          one act, and what came of it
    robot.py times [N]            how long the acts of the three asks take, with no model
    robot.py serve                the twelve as an MCP server on stdin and stdout
    from robot import Robot       in a script or a program: Robot().move(move="nod")

ROBOT is the virtual lamp's folder (`pai-sim run DIR --kit --full --brain`), BIN where `pai-bus` is.

Every act is asked of `pai-act` (`act/ask`), the lamp's one place that gives each part its turn, and is over when the part itself says
so (`robot/outcome`): so two moves asked one after the other are two moves, and a stop ends either. `tools.json` is what an agent is
told, the names after Reviewer 5's dozen (c8051445844)."""
import glob, json, os, socket, subprocess, sys, threading, time, uuid

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = json.load(open(os.path.join(HERE, "tools.json")))
OVER_S = 30          # the longest act here is a long dance


def now_us():
    """The lamp's own clock. Python's `monotonic` can be another one: on one Mac it was 11 s ahead, and each ask was refused as not yet asked."""
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000


class NotDone(Exception):
    """The robot didn't do it; the reason is its own word for it."""


class Bus:
    """The virtual lamp's bus, by its own command."""

    def __init__(self, folder=None):
        self.folder = folder or os.environ["ROBOT"]
        self.command = [os.path.join(os.environ["BIN"], "pai-bus"), "--root", os.path.join(self.folder, "bus")]

    def call(self, service, kind, value):
        ran = subprocess.run([*self.command, "call", service, kind, json.dumps(value), "--private", "on"], capture_output=True, text=True)
        if ran.returncode:
            raise NotDone(ran.stderr.strip().splitlines()[-1] if ran.stderr.strip() else "no answer")
        return json.loads(ran.stdout)

    def latest(self, topic):
        ran = subprocess.run([*self.command, "latest", topic], capture_output=True, text=True)
        return json.loads(ran.stdout.split("} {", 1)[1].join("{\n")) if "} {" in ran.stdout else None

    def follow(self, topic, each):
        """`each` gets every message of `topic` from now on, in a thread of its own."""
        tap = subprocess.Popen([*self.command, "tap", topic], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)

        def read():
            for line in tap.stdout:
                head, _, body = line.partition("} {")
                if body:
                    each(json.loads("{" + body))

        threading.Thread(target=read, daemon=True).start()
        # An end told before the tap listens would be missed: it does once its place on the topic is there.
        until = time.monotonic() + 10
        while not glob.glob(f"{glob.escape(self.folder)}/bus/{topic}/subs/*.{tap.pid}.*"):
            if tap.poll() is not None or time.monotonic() > until:
                raise NotDone(f"{topic} can't be listened to")
            time.sleep(0.002)
        return tap

    def say(self, text):
        with socket.socket(socket.AF_UNIX) as door:
            door.connect(os.path.join(self.folder, "say.sock"))
            door.sendall(json.dumps({"skill": "three", "text": text, "exact": True}).encode() + b"\n")
            for line in door.makefile():
                if "outcome" in (told := json.loads(line)):
                    return told
        raise NotDone("the voice closed before the words were over")


class Robot:
    """Each tool of `tools.json` is a method of the same name. One raises [`NotDone`] when the robot didn't do it."""

    def __init__(self, bus=None, sees=None):
        self.bus, self.ends, self.came, self.log = bus or Bus(), {}, threading.Condition(), []
        # What its eyes find each way: the virtual lamp has no camera here, so the test says it.
        self.sees = sees if sees is not None else json.loads(os.environ.get("SEES", "{}"))
        self.taps = [self.bus.follow("robot/outcome", self._ended)]

    def _ended(self, outcome):
        with self.came:
            self.ends[outcome["ask"]] = outcome
            self.came.notify_all()

    def _act(self, kind, what, args=None, wait=True):
        """Asks one act and waits until its part says that it is over."""
        ask, asked = f"three-{uuid.uuid4().hex[:12]}", time.monotonic()
        action = {"kind": kind, "what": what, **({"args": args} if args else {})}
        told = self.bus.call("act/ask", "pai_msgs/ActAsk", {"id": ask, "at_us": now_us(), "cause": None, "from": "talk", "action": action})
        given = time.monotonic()
        if told["turn"] == "refused":
            raise NotDone((told.get("result") or {}).get("error") or told.get("why") or "refused")
        if wait:
            with self.came:
                self.came.wait_for(lambda: ask in self.ends, OVER_S)
                end = self.ends.pop(ask, None)
            if end is None:
                raise NotDone(f"nothing told that it was over in {OVER_S} s")
            if end["outcome"] != "did":
                raise NotDone(end["outcome"] + (f": {end['why']}" if end.get("why") else ""))
        self.log.append({"act": f"{kind} {what}", "asked_s": round(given - asked, 3), "over_s": round(time.monotonic() - asked, 3)})
        return (told.get("result") or {}).get("result") or "done"

    # The twelve.
    def look(self, where):
        self._act("body", {"person": "aim_user", "ahead": "aim_wall"}.get(where, "aim_" + where))
        return {"you_see": self.sees.get(where, "nothing much")}

    def move(self, move):
        return self._act("body", move)

    def dance(self, moves):
        for move in moves:
            self._act("body", move)
        return f"danced {len(moves)} moves"

    def light(self, to):
        if to in ("on", "off", "brighter", "dimmer", "warmer", "cooler"):
            return self._act("call", "light_" + to)
        return self._act("call", "light_colour", {"colour": to})

    def say(self, text):
        told = self.bus.say(text)
        if told["outcome"] != "spoken":
            raise NotDone(told.get("why") or told["outcome"])
        return "said"

    def volume(self, to):
        return self._act("call", "volume_" + to)

    def height(self, to):
        self._act("skill", "pose", {"pose": to})
        return "on the way: the body is there in a few seconds"  # `robot/outcome` says `did` as it begins to move

    def state(self):
        world = self.bus.latest("world/state") or {}
        keep = ("local_time", "people", "self", "doing", "sound", "desk")
        return {**{k: world[k] for k in keep if k in world}, "someone_here": (world.get("here") or {}).get("someone")}

    def wait_for(self, event, at_most_s=30):
        came = threading.Event()
        tap = self.bus.follow("world/events", lambda told: came.set() if told.get("kind") == event else None)
        try:
            return "it came" if came.wait(at_most_s) else f"it didn't come in {at_most_s} s"
        finally:
            tap.terminate()

    def reminder(self, text, in_seconds=None, time=None, day=None):
        if (in_seconds is None) == (time is None):
            raise NotDone("give either in_seconds or time")
        if in_seconds is not None:
            return self._act("call", "set_timer", {"text": text, "seconds": in_seconds})
        return self._act("call", "set_reminder", {"text": text, "time": time, **({"day": day} if day else {})})

    def run_skill(self, skill):
        return self._act("skill", skill)

    def stop(self):
        told = self.bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": f"three-{uuid.uuid4().hex[:12]}", "said_us": now_us()})
        return "stopped" if told["said"] else "it had stopped already"

    def close(self):
        for tap in self.taps:
            tap.terminate()


def called(robot, name, args):
    """A tool by its name, checked as an agent's call is: (its answer, whether it failed)."""
    tool = next((t for t in TOOLS if t["name"] == name), None)
    if tool is None:
        return f"no tool {name!r}: there are {', '.join(t['name'] for t in TOOLS)}", True
    told = tool["inputSchema"]
    unknown, missing = set(args) - set(told["properties"]), set(told.get("required", [])) - set(args)
    wrong = [f"{k}: one of {', '.join(p['enum'])}" for k, p in told["properties"].items() if "enum" in p and k in args and args[k] not in p["enum"]]
    wrong += [f"{k}: each one of {', '.join(p['items']['enum'])}" for k, p in told["properties"].items()
              if "enum" in p.get("items", {}) and k in args and not (isinstance(args[k], list) and set(map(str, args[k])) <= set(p["items"]["enum"]))]
    if unknown or missing or wrong:
        return "; ".join([*(f"no {k}" for k in sorted(unknown)), *(f"{k} is missing" for k in sorted(missing)), *wrong]), True
    try:
        answer = getattr(robot, name)(**args)
        return answer if isinstance(answer, str) else json.dumps(answer, ensure_ascii=False), False
    except NotDone as why:
        return f"not done: {why}", True


def serve(robot, lines=sys.stdin, out=sys.stdout):
    """MCP over stdin and stdout, as much of it as listing and calling tools takes."""
    for line in lines:
        asked = json.loads(line)
        if "id" not in asked:
            continue
        method, told = asked.get("method"), asked.get("params") or {}
        if method == "initialize":
            result = {"protocolVersion": told.get("protocolVersion", "2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "robot", "version": "0"}}
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "tools/call":
            text, failed = called(robot, told.get("name"), told.get("arguments") or {})
            result = {"content": [{"type": "text", "text": text}], "isError": failed}
        elif method == "ping":
            result = {}
        else:
            print(json.dumps({"jsonrpc": "2.0", "id": asked["id"], "error": {"code": -32601, "message": f"no method {method}"}}), file=out, flush=True)
            continue
        print(json.dumps({"jsonrpc": "2.0", "id": asked["id"], "result": result}), file=out, flush=True)


def times(robot, runs):
    """The three asks' acts alone, by this door: from the ask to `pai-act`'s answer, and to the end."""
    asks = {"make the light warm": lambda: (robot.light("orange"), robot.light("warm")), "look left and right": lambda: (robot.look("left"), robot.look("right")),
            "nod": lambda: robot.move("nod")}
    print("| Ask | Act | Times | Asked, median | slowest | Over, median | slowest |\n|---|---|---:|---:|---:|---:|---:|")
    for ask, do in asks.items():
        robot.log.clear()
        failed = 0
        for _ in range(runs):
            try:
                do()
            except NotDone as why:
                failed += 1
                print(f"not done: {ask}: {why}", file=sys.stderr)
        for act in sorted({row["act"] for row in robot.log}):
            rows = [row for row in robot.log if row["act"] == act]
            asked, over = (sorted(row[k] for row in rows) for k in ("asked_s", "over_s"))
            print(f"| {ask} | {act} | {len(rows)} | {asked[len(asked) // 2] * 1000:.0f} ms | {asked[-1] * 1000:.0f} ms | {over[len(over) // 2]:.2f} s | {over[-1]:.2f} s |")
        if failed:
            print(f"| {ask} | not done, {failed} time(s) | | | | | |")


def main(words):
    if not words:
        sys.exit(__doc__)
    robot = Robot()
    try:
        if words[0] == "serve":
            return serve(robot)
        if words[0] == "times":
            return times(robot, int(words[1]) if len(words) > 1 else 10)
        text, failed = called(robot, words[0], json.loads(words[1]) if len(words) > 1 else {})
        print(text)
        return int(failed)
    finally:
        robot.close()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
