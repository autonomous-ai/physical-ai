"""Hermes itself as the hands: its own gateway (the Runs API that pai-tasks speaks), its own skills folder with the five
pages, and the robot's acts as tools through the SDK's `pai mcp --allow-actions`, against a pretend body.

By itself it answers one question: how long from the start of a run to its first act, with the gateway warm?

  HERMES=…/bin/hermes  SDK=…/sdk/python/src  python hermes_side.py      (with Hermes's own Python: it has websockets)

RUNS (20) a kind; KINDS: `kept`, one session for all runs, as pai-tasks keeps it, and `fresh`, a new session each.
EAGER=1: the robot's tools told whole. As it comes, Hermes keeps any MCP tool behind its own tool_search, which costs asks.
DRY=1: a made-up model that answers after DRY_S (0) s, so what is left is Hermes's own time. PAGES: which skills folder.

The route's key stays in this program. Hermes asks a door of ours on this computer, which adds it, turns thinking off as
the talk's route does, and takes the times. Hermes and all it starts run in a sandbox (macOS): they write in one
temporary folder only, reach this computer only, and can't read the home folder but for what HERMES and SDK name."""
import http.server, json, os, re, shutil, signal, socket, statistics, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
DRY, DRY_S = bool(os.environ.get("DRY")), float(os.environ.get("DRY_S", "0"))
MODEL = os.environ.get("WORKER", "deepseek-flash")
GESTURE_SEES = {"look_left": "left", "aim_left": "left", "look_right": "right", "aim_right": "right", "look_down": "desk", "aim_desk": "desk",
                "peek": "desk", "lean": "desk", "look_up": "up", "aim_wall": "ahead", "look_at_face": "person", "aim_user": "person"}
now = time.monotonic


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Quiet(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def body(self):
        return self.rfile.read(int(self.headers.get("Content-Length") or 0))

    def give(self, code, value):
        data = json.dumps(value).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class Doors(http.server.ThreadingHTTPServer):
    def handle_error(self, request, address):
        if not isinstance(sys.exception(), ConnectionError):  # one side hung up: no news
            super().handle_error(request, address)


def served(handler):
    server = Doors(("127.0.0.1", 0), handler)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class Door:
    """Between Hermes and the route: each ask, when it came, when its first and its last piece went back."""

    def __init__(self):
        door, self.asks, self.told = self, [], ""

        class Handler(Quiet):
            def do_GET(self):
                self.give(200, {"object": "list", "data": [{"id": MODEL, "object": "model", "context_length": 128000}]})

            def do_POST(self):
                asked = json.loads(self.body())
                row = {"came": now(), "bytes": len(json.dumps(asked)), "tools": [t["function"]["name"] for t in asked.get("tools") or []]}
                door.asks.append(row)
                first = str(asked["messages"][0]["content"])
                door.told = first if "<available_skills>" in first else door.told  # Hermes also asks for a title now and then
                asked["thinking"] = {"type": "disabled"}
                asked["model"] = MODEL
                if asked.get("stream"):
                    asked["stream_options"] = {"include_usage": True}
                if DRY:
                    time.sleep(DRY_S)
                    row["first"] = now()
                    self.made_up(asked)
                else:
                    self.forward(asked, row)
                row["done"] = now()

            def forward(self, asked, row):
                request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(asked).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
                try:
                    answer = urllib.request.urlopen(request, timeout=60)
                except urllib.error.HTTPError as e:
                    row["refused"] = e.code
                    return self.give(e.code, {"error": {"message": f"the route refused the ask: {e.code}"}})
                self.start(answer.headers.get("Content-Type", "application/json"))
                last = b""
                while piece := answer.read1(65536):
                    row.setdefault("first", now())
                    last = (last + piece)[-4000:]
                    self.piece(piece)
                for key, name in (("in", b"prompt_tokens"), ("out", b"completion_tokens"), ("kept", b"prompt_cache_hit_tokens|cached_tokens")):
                    if told := re.findall(rb'"(?:' + name + rb')": ?(\d+)', last):
                        row[key] = int(told[-1])
                self.piece(b"")

            def start(self, kind):
                self.send_response(200)
                self.send_header("Content-Type", kind)
                self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()

            def piece(self, data):
                self.wfile.write(b"%x\r\n%s\r\n" % (len(data), data))
                self.wfile.flush()

            def made_up(self, asked):
                message = pretend(asked["messages"], {t["function"]["name"]: t["function"] for t in asked.get("tools") or []})
                usage, end = {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}, "tool_calls" if message.get("tool_calls") else "stop"
                base = {"id": "x", "created": 1, "model": MODEL}
                if not asked.get("stream"):
                    return self.give(200, {**base, "object": "chat.completion", "usage": usage, "choices": [{"index": 0, "finish_reason": end, "message": {"role": "assistant", **message}}]})
                self.start("text/event-stream")
                for delta, over in (({"role": "assistant", **message}, None), ({}, end)):
                    self.piece(b"data: " + json.dumps({**base, "object": "chat.completion.chunk", "usage": usage if over else None, "choices": [{"index": 0, "delta": delta, "finish_reason": over}]}).encode() + b"\n\n")
                self.piece(b"data: [DONE]\n\n")
                self.piece(b"")

        self.server = served(Handler)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}/v1"


def pretend(messages, tools):
    """The made-up model: opens the page, makes one move, and is done."""
    since = len(messages) - 1 - max(i for i, m in enumerate(messages) if m["role"] == "user")
    asked = str(next(m["content"] for m in reversed(messages) if m["role"] == "user"))
    call = lambda tool, /, **args: {"content": None, "tool_calls": [{"index": 0, "id": f"c{len(messages)}", "type": "function", "function": {"name": tool, "arguments": json.dumps(args)}}]}
    named = lambda part: next((n for n in tools if part in n), None)
    named = lambda part: next((n for n in tools if part in n), None)
    if "The user has invoked the" in asked and since == 0:
        return call(named("body_mood"), gesture="look_down") if named("body_mood") else call(named("tool_call"), name="mcp__robot__body_mood", arguments={"gesture": "look_down"})
    asked = asked.split("\n\n")[-1]
    if not re.search("keys|sums|an eye on|charger|dance|Say it to them", asked):
        return {"content": "Done."}
    if since == 0 and named("skill_view"):
        return call(named("skill_view"), name="dance" if "dance" in asked else "look-for-things")
    if since <= 2 and "jazzy" in asked and "terminal" in tools:
        folder = re.search(r"(/[^\"\\\s]*/skills/dance)\b", json.dumps(messages))
        return call("terminal", command=f"python3 {folder[1] if folder else '.'}/scripts/dance.py jazz")
    if since <= 2 and named("body_mood"):
        return call(named("body_mood"), gesture="look_down")
    if since <= 2 and named("tool_call"):
        return call(named("tool_call"), name="mcp__robot__body_mood", arguments={"gesture": "look_down"})
    return {"content": "Done."}


# What actions/tools lists: the talk's own functions, but for the moves (body_mood here) and those that are the talk's alone.
FUNCTIONS = [t["function"] for t in json.load(open(HERE + "/told.json"))["tools"] if t["function"]["name"] not in ("move", "remember", "forget", "web_search", "start_agent_task")]


# `pai mcp` tells an agent no names of moves but "such as `nod`". The talk is told them all, with what each is for, so the
# agent is told the same here. Any other name is refused, as the body refuses it.
MOVES = json.load(open(HERE + "/told.json"))["moves"]
MOVE_TOLD = next(t["function"]["description"] for t in json.load(open(HERE + "/told.json"))["tools"] if t["function"]["name"] == "move")
SERVE = f"""from pai import mcp_server
next(f for f in mcp_server._services()["body/mood"]["request"] if f["name"] == "gesture")["meaning"] = {(MOVE_TOLD + ' The names: ' + ', '.join(MOVES)).replace('{', '{{').replace('}', '}}')!r}
mcp_server.run("{{target}}", actions=True, private=True)"""


class Body:
    """The pretend robot: the SDK's own test bridge, with the acts of the talk's side. Each act is told to `made`."""

    def __init__(self, made):
        from pai.testing import FakeBridge

        self.made, self.bridge = made, FakeBridge(record=False)
        self.bridge.add_service("body/mood", self.mood)
        self.bridge.add_service("body/gaze", lambda asked: self.act("move", "gaze") or {"sent": True})
        self.bridge.add_service("actions/call", self.call)
        self.bridge.add_service("actions/tools", lambda asked: {"tools": FUNCTIONS})
        self.bridge.add_service("voice/say", self.say)
        body = self

        class Acts(Quiet):
            """What a skill's own script does, told by the script."""

            def do_POST(self):
                for kind, what in json.loads(self.body()).items():
                    if kind != "at_s":
                        body.act(kind, what)
                self.give(200, {"ok": True})

        self.acts = served(Acts)
        self.acts_url = f"http://127.0.0.1:{self.acts.server_address[1]}/"

    def act(self, kind, what):
        return self.made(kind, what)

    def mood(self, asked):
        what = asked.get("gesture") or asked.get("mood") or "move"
        if asked.get("gesture") and what not in MOVES:
            return {"sent": False, "why": f"no such gesture: {what}"}
        seen = self.act("move", what)
        return {"sent": True, **({"you_see": seen} if seen else {})}

    def say(self, asked):
        self.act("said", str(asked.get("text")))
        return {"outcome": "said"}

    def call(self, asked):
        name, args = str(asked.get("name")), asked.get("args") or {}
        if name == "set_pose":
            seen = self.act("move", "pose " + str(args.get("pose")))
            return {"ok": True, "result": {"result": "done", **({"you_see": seen} if seen else {})}}
        self.act("light" if name.startswith("light_") else "stop" if name == "stop" else "other", args.get("colour") or name.removeprefix("light_"))
        return {"ok": True, "result": {"result": "done"}}

    @property
    def target(self):
        return f"ws://127.0.0.1:{self.bridge._server.socket.getsockname()[1]}"


# How much of a skill's description its index tells: 60 characters unless told. From 0.23.4 on that is Hermes's own setting,
# skills.index_desc_limit; the pinned 0.22.2 has only this constant, so it is set as the program starts, the clone left as it is.
INDEX = int(os.environ.get("INDEX", "1024"))
LAUNCH = f"""import runpy, sys
import agent.skill_utils as u
if not hasattr(u, "get_skill_desc_limit"):
    u.SKILL_PROMPT_DESC_LIMIT = {INDEX}
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")"""


class Hermes:
    """One gateway of its own, in one temporary folder, with one body."""

    def __init__(self, made, clip_s=8.0, pages=None, others=True, tools=("skills", "terminal", "robot"), eager=bool(os.environ.get("EAGER")), server=None, server_env=None, folders=()):
        self.folders = folders  # beyond its own, what the tool server reads and writes: a virtual lamp's
        self.wants = pages or os.environ.get("PAGES", HERE + "/pages"), others, tools, eager, server, server_env or {}
        self.clip_s = clip_s  # how long a dance takes: a count of the start alone needs no whole one
        self.program, self.sdk = os.path.abspath(os.environ["HERMES"]), os.path.abspath(os.environ["SDK"])
        if self.sdk not in sys.path:
            sys.path.insert(0, self.sdk)
        self.door, self.body = Door(), Body(made)
        self.folder = os.path.realpath(tempfile.mkdtemp(prefix="five-", dir="/tmp"))
        self.home, self.port, self.key = self.folder + "/.hermes", free_port(), os.urandom(32).hex()
        self.process, self.pages = None, {}
        try:
            self.write()
            self.start()
        except BaseException:
            self.close()
            raise

    def write(self):
        pages, others, tools, eager, server, server_env = self.wants
        os.makedirs(self.home)
        self.skills = self.folder + "/lamp/skills"  # as on the lamp: beside Hermes's home, and it can only read them
        shutil.copytree(pages, self.skills)
        open(self.home + "/.no-bundled-skills", "w").close()  # Hermes's own word for: none of the 56 it comes with
        # The product's other skills are in its index too, by their own words: it picks among all of them.
        for skill in json.load(open(HERE + "/told.json"))["skills"] if others else ():
            page = f"{self.skills}/{skill['name']}"
            if skill["name"] not in ("move", "pose") and not os.path.exists(page):  # the robot's own acts here, as on the other sides
                os.makedirs(page)
                with open(page + "/SKILL.md", "w") as file:
                    file.write(f"---\nname: {skill['name']}\ndescription: {json.dumps(skill['description'], ensure_ascii=False)}\n---\n\n{skill['page']}\n")
        for name in os.listdir(self.skills):
            scripts = f"{self.skills}/{name}/scripts"
            if os.path.isdir(scripts):
                open(scripts + "/acts.url", "w").write(f"{self.body.acts_url} {self.clip_s}")
        python = os.path.join(os.path.dirname(self.program), "python")
        # A Python that has `pai` and knows this robot, for a page's script or a program the agent writes.
        robot_python = self.folder + "/robot-python"
        with open(robot_python, "w") as file:
            file.write(f'#!/bin/sh\nPYTHONPATH="{self.sdk}" ROBOT="{self.body.target}" HOME="{self.folder}" exec "{python}" "$@"\n')
        os.chmod(robot_python, 0o755)
        for folder, _, files in os.walk(self.skills):
            if "SKILL.md" in files:
                with open(folder + "/SKILL.md") as file:
                    text = file.read()
                if "@PYTHON@" in text:
                    with open(folder + "/SKILL.md", "w") as file:
                        file.write(text.replace("@PYTHON@", robot_python).replace("@MOVES@", ", ".join(MOVES)))
        config = {
            "model": {"default": MODEL, "provider": "custom:lamp"},
            "providers": {"lamp": {"base_url": self.door.url, "api_mode": "chat_completions", "key_env": "FIVE_DOOR", "default_model": MODEL}},
            "approvals": {"mode": "manual"},  # nobody says yes here, so a dangerous command is never run
            **({"tools": {"tool_search": {"enabled": "off"}}} if eager else {}),
            "skills": {"index_desc_limit": INDEX, "external_dirs": [self.skills], "creation_nudge_interval": 0},
            "auxiliary": {"title_generation": {"enabled": False}},  # one more model call for each session, and its late write brings a deleted one back
            "memory": {"memory_enabled": False, "user_profile_enabled": False, "nudge_interval": 0},  # no look back at itself: it asks the model beside the work
            "platform_toolsets": {"api_server": list(tools)},
            # private: without it the SDK's server refuses `stop` and `set_pose` too. Nobody's words or face are in a pretend body.
            "mcp_servers": {} if "robot" not in tools else {"robot": {"command": python, "args": [server] if isinstance(server, str) else server if server else ["-c", SERVE.format(target=self.body.target)], "env": {"PYTHONPATH": self.sdk, "ROBOT": self.body.target, "HOME": self.folder, **server_env}}},
        }
        open(self.home + "/config.yaml", "w").write(json.dumps(config, indent=1))  # JSON is YAML
        open(self.home + "/.env", "w").write("FIVE_DOOR=none\n")

    def sandboxed(self, argv):
        if sys.platform != "darwin":
            sys.exit("the sandbox here is macOS's: on another system, give Hermes one of its own first")
        user = os.path.expanduser("~")
        kept = {self.folder, *self.folders, self.sdk, os.path.dirname(os.path.dirname(self.program)), *os.environ.get("HERMES_READS", "").split(":")} - {""}
        kept = {os.path.realpath(p) for p in kept}
        rules = ["(version 1)", "(allow default)", '(deny file-write*)', f'(allow file-write* (subpath "{self.folder}") (subpath "/dev"))', *(f'(allow file-write* (subpath "{os.path.realpath(p)}"))' for p in self.folders), f'(deny file-write* (subpath "{os.path.realpath(self.skills)}"))',
                 f'(deny file-read-data (subpath "{user}"))', *(f'(allow file-read-data (subpath "{p}"))' for p in sorted(kept)),
                 "(deny network-outbound)", '(allow network-outbound (remote ip "localhost:*"))', '(allow network-outbound (remote unix-socket))']
        return ["/usr/bin/sandbox-exec", "-p", "\n".join(rules), *argv]

    def start(self):
        python = os.path.join(os.path.dirname(self.program), "python")
        env = {"PATH": "/usr/bin:/bin", "HOME": self.folder, "HERMES_HOME": self.home, "TMPDIR": self.folder, "FIVE_DOOR": "none", "LANG": "en_US.UTF-8",
               "API_SERVER_ENABLED": "true", "API_SERVER_HOST": "127.0.0.1", "API_SERVER_PORT": str(self.port), "API_SERVER_KEY": self.key}
        self.log = open(self.folder + "/gateway.log", "wb")
        began = now()
        self.process = subprocess.Popen(self.sandboxed([python, "-c", LAUNCH, self.program, "gateway", "run"]), env=env, cwd=self.folder, stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log, start_new_session=True)
        while now() - began < 90:
            if self.process.poll() is not None:
                break
            try:
                if self.http("GET", "/health")["status"] == "ok":
                    self.up_s = now() - began
                    return
            except OSError:
                time.sleep(0.1)
        self.log.flush()
        raise RuntimeError("Hermes's gateway didn't come up:\n" + open(self.folder + "/gateway.log", errors="replace").read()[-3000:])

    def http(self, method, path, value=None, timeout=30):
        request = urllib.request.Request(f"http://127.0.0.1:{self.port}{path}", json.dumps(value).encode() if value is not None else None, {"Content-Type": "application/json", "Authorization": "Bearer " + self.key}, method=method)
        return json.load(urllib.request.urlopen(request, timeout=timeout))

    def session(self, name):
        self.http("POST", "/api/sessions", {"id": name})
        return name

    def steer(self, run, words):
        """Words for a run under way. False when it takes none any more."""
        try:
            return bool(self.http("POST", f"/v1/runs/{run}/steer", {"input": words}).get("accepted"))
        except urllib.error.HTTPError as e:
            if e.code != 409:
                raise
            return False

    def stop(self, run):
        try:
            self.http("POST", f"/v1/runs/{run}/stop", {})
        except urllib.error.HTTPError as e:
            if e.code not in (404, 409):
                raise

    def run(self, words, session, told=None):
        return self.http("POST", "/v1/runs", {"input": words, "session_id": session, **({"instructions": told} if told else {})})["run_id"]

    def by_name(self, skill, words):
        """/skill words, as Hermes's own chats turn it into the page and the words. The Runs API takes "/skill" as plain
        words, so Hermes's own function for it is asked here, once for all skills."""
        if not self.pages:
            asks = "import json; from agent.skill_commands import build_skill_invocation_message as b, get_skill_commands as g; print(json.dumps({k: b(k, 'THE-WORDS') for k in g()}))"
            env = {"PATH": "/usr/bin:/bin", "HOME": self.folder, "HERMES_HOME": self.home, "TMPDIR": self.folder}
            ran = subprocess.run(self.sandboxed([os.path.join(os.path.dirname(self.program), "python"), "-c", asks]), env=env, cwd=self.folder, capture_output=True, text=True, timeout=60, check=True)
            self.pages = json.loads(ran.stdout.splitlines()[-1])
        page = self.pages["/" + skill]
        assert page.count("THE-WORDS") == 1
        return page.replace("THE-WORDS", words)

    def events(self, run, each=lambda event: None, timeout=45):
        """Follows a run to its end; its last event."""
        request = urllib.request.Request(f"http://127.0.0.1:{self.port}/v1/runs/{run}/events", headers={"Authorization": "Bearer " + self.key})
        with urllib.request.urlopen(request, timeout=timeout) as stream:
            for line in stream:
                if line.startswith(b"data:"):
                    event = json.loads(line[5:])
                    each(event)
                    if event.get("event") == "approval.request":  # nobody says yes here: refused at once, as pai-tasks does
                        self.refused = getattr(self, "refused", 0) + 1
                        self.http("POST", f"/v1/runs/{run}/approval", {"choice": "deny"})
                    if event.get("event") in ("run.completed", "run.failed", "run.cancelled"):
                        return event
        return {"event": "run.lost"}

    def close(self):
        if self.process and self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)  # the group we started: the gateway and what it started
            try:
                self.process.wait(10)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
        self.body.bridge.close()
        for server in (self.body.acts, self.door.server):
            server.shutdown()
        shutil.rmtree(self.folder, ignore_errors=True)


ASKS = ["Look for the person's keys: they asked where their keys are.", "They asked you to dance to something jazzy.",
        "They asked you to check their sums, on the paper on the desk.", "They are going out and asked you to keep an eye on the desk."]


def main():
    made = []

    def act(kind, what):
        made.append((now(), f"{kind} {what}"))
        return {"left": "a plant", "right": "a bunch of keys beside a tissue box", "desk": "a page of sums: 6 x 7 = 42, 8 x 7 = 54"}.get(GESTURE_SEES.get(what), "nothing much")

    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that what was started is ended too
    runs, kinds, rows = int(os.environ.get("RUNS", "20")), os.environ.get("KINDS", "kept,fresh").split(","), []
    hermes = Hermes(act, clip_s=0.5)
    try:
        hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))
        print(f"the gateway was up in {hermes.up_s:.1f} s; one run made before the count, so all of these are warm")
        for kind in kinds:
            hermes.session("kept") if kind == "kept" else None
            for n in range(runs):
                session = "kept" if kind == "kept" else hermes.session(f"fresh-{n}")
                made.clear()
                before, began = len(hermes.door.asks), now()
                run = hermes.run(ASKS[n % len(ASKS)], session)
                taken, tools = now(), []
                end = hermes.events(run, lambda e: tools.append((now(), e.get("tool"))) if e.get("event") == "tool.started" else None)
                first = made[0] if made else None
                asks = [a for a in hermes.door.asks[before:] if first and a["came"] < first[0]]
                rows.append(dict(kind=kind, n=n, ask=ASKS[n % len(ASKS)], end=end["event"], taken=taken - began, act=first and first[0] - began, what=first and first[1], over=now() - began,
                                 model=sum(min(a.get("done", first[0]), first[0]) - a["came"] for a in asks) if first else None, asks=len(asks), to_first_ask=asks[0]["came"] - began if asks else None,
                                 bytes=max([a["bytes"] for a in asks], default=0), tools=[t for _, t in tools], acts=[w for _, w in made]))
        names = max((a["tools"] for a in hermes.door.asks), key=len)
    finally:
        hermes.close()
    json.dump({"dry": DRY, "model": MODEL, "rows": rows}, open(os.environ.get("OUT", "hermes.json"), "w"), indent=1)
    print(f"{'DRY: a made-up model that answers after ' + str(DRY_S) + ' s' if DRY else MODEL} · {len(names)} tools told: {', '.join(names)}\n")
    print("| Session | Runs with an act | Start to first act, median | fastest | 18th of 20 | slowest | of it the model | of it Hermes | asks before it | ask, KB |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for kind in kinds:
        q = [r for r in rows if r["kind"] == kind and r["act"] is not None]
        if not q:
            print(f"| {kind} | 0/{runs} |")
            continue
        s, m = sorted(r["act"] for r in q), statistics.median
        print(f"| {kind} | {len(q)}/{runs} | {m(s):.2f} s | {s[0]:.2f} | {s[max(0, round(.9 * len(s)) - 1)]:.2f} | {s[-1]:.2f} | {m([r['model'] for r in q]):.2f} s | {m([r['act'] - r['model'] for r in q]):.2f} s | {m([r['asks'] for r in q]):g} | {m([r['bytes'] for r in q]) / 1000:.0f} |")
    for r in rows[:4]:
        print(f"- {r['ask']} → {r['end']}, tools {r['tools']}, acts {r['acts']}")


if __name__ == "__main__":
    main()
