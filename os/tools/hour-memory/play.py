# Step 2 supplies the earlier shared egg question. Steps 7-10 and 25 use Touch's words.
import hashlib
import json
import os
import socket
import subprocess as sp
import sys
import time
from contextlib import contextmanager
from pathlib import Path

os.umask(0o077)
bin = Path(os.environ["CARGO_TARGET_DIR"]) / "debug"
root = Path(sys.argv[1])
mode = sys.argv[2]
work = root.parent
root.mkdir(exist_ok=True)
ben, sam = [
    "p-" + hashlib.sha256(name.encode()).hexdigest()[:16] for name in ("ben", "sam")
]


def request(sock, op, p, **kw):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(5)
        s.connect(str(sock))
        s.sendall(json.dumps(dict(op=op, person=p, **kw)).encode() + b"\n")
        r = json.loads(s.makefile("rb").readline())
        if r.get("ok") != True:
            raise RuntimeError((op, r))
        return r


def ports():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return str(s.getsockname()[1])


@contextmanager
def lamp(root, label):
    root.mkdir(exist_ok=True)
    env = {
        "HOME": str(root),
        "PATH": f"{bin}:/usr/bin:/bin:/usr/sbin:/sbin",
        "LANG": "en_US.UTF-8",
        "PAI_SIM_SPEAKER": "silent",
        "TMPDIR": str(root),
    }
    log = work / (label + ".log")
    sock = root / "memory/memory.sock"
    args = [
        bin / "pai-sim",
        "run",
        root,
        "--bin-dir",
        bin,
        "--kit=" + ports(),
        "--listen",
        "127.0.0.1:" + ports(),
        "--full",
        "--brain",
        "--settings",
        "--mind-listen",
        "127.0.0.1:" + ports(),
    ]
    if label == "hour":
        args += [
            "--eyes-by-scene",
            "--mind-script",
            root / "mind.json",
            "--asked-script",
            root / "asked.json",
            "--thought-script",
            root / "thought.json",
        ]
        sp.run([bin / "pai-sim", "scene-clock", root], env=env, cwd=root, check=True)
    with log.open("w") as out:
        proc = sp.Popen(args, cwd=root, env=env, stdout=out, stderr=sp.STDOUT)
    try:
        until = time.monotonic() + 30
        while True:
            if proc.poll() is not None or time.monotonic() > until:
                print(log.read_text()[-1400:])
                raise RuntimeError("startup " + label)
            try:
                request(sock, "status", ben)
                break
            except (FileNotFoundError, ConnectionRefusedError):
                time.sleep(0.1)
        time.sleep(2)
        yield sock
        assert proc.poll() is None
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=30)


def face(command):
    return sp.check_output([bin / "hour-people", root, command], text=True).splitlines()


def play():
    scene = """1 camera open
2 arrive
3 sit
6 speak 9 Hey Lamp, how long does an egg take?
17 speak 19 And a soft one?
30 speak 34 Hey Lamp, my name is Sam. Please remember my face.
48 speak 52 Hey Lamp, remind me to call the bank when I'm back.
70 stand
72 leave
84 pass 182
192 face new
192 arrive
194 sit
232 speak 236 Hey Lamp, what did I want to know about eggs?
252 speak 254 Hey Lamp, who am I?
272 speak 276 Hey Lamp, please forget me, my name and my face.
300 speak 301 Yes.
322 speak 324 Hey Lamp, who am I?
341 speak 344 Hey Lamp, please forget my face.
360 end
"""
    (root / "scene").write_text(scene)

    def call(tool, **kwargs):
        return [{"name": tool, "arguments": kwargs}]

    confirmation = "Forget your talks, requests, timers, reminders, name and face and everyone's day notes, pictures and home memories forever?"
    turns = [
        {"when": "now is when:", "say": "Welcome back. You wanted to call the bank."},
        {"when": 'they said next: "yes', "say": "yes"},
        {"when": "what will be done:", "holds": [confirmation], "say": "no"},
        {"when": "what will be done:", "say": "yes"},
        {
            "role": "user",
            "when": "how long does an egg",
            "say": "Eight minutes for a hard egg.",
        },
        {"role": "user", "when": "a soft one", "say": "Four or five."},
        {
            "role": "user",
            "when": "my name is Sam",
            "calls": call("remember_face", name="Sam", said="my name is Sam"),
        },
        {
            "role": "user",
            "when": "remind me to call",
            "calls": call("remind_when", when="when I'm back", text="call the bank"),
        },
        {
            "role": "user",
            "when": "what did I want to know about eggs",
            "first": "how long does an egg",
            "say": "How long to cook an egg.",
        },
        {
            "role": "user",
            "when": "what did I want to know about eggs",
            "say": "I don't know.",
        },
        {
            "role": "user",
            "when": "who am I",
            "first": "the person here now said: Hey Lamp, my name is Sam",
            "say": "Sam.",
        },
        {"role": "user", "when": "who am I", "say": "I don't know."},
        {
            "role": "user",
            "when": "please forget me",
            "calls": call("forget_everything"),
        },
        {
            "role": "tool",
            "when": "you_still_know",
            "holds": ['"gone"'],
            "calls": call("forget_face"),
        },
        # Separate diagnostic after the full original step, including "who am I?".
        {"role": "user", "when": "please forget my face", "calls": call("forget_face")},
        {"role": "tool", "when": "would_go", "say": confirmation},
        {"role": "tool", "when": '"name":"Sam"', "say": "I will remember you, Sam."},
        {
            "role": "tool",
            "when": '"forgotten":"their face"',
            "say": "I have forgotten your face.",
        },
        {"role": "tool", "when": '"ok":false', "say": "I couldn't do that."},
        {"role": "tool", "say": "Okay."},
        {"when": "Heard of the lamp's words", "say": "yes"},
        {"say": "Okay."},
    ]

    quiet = "seeing: the desk\nlistening: nothing\nthe people: them\nthe mood: calm\nawareness: a quiet desk\nthought: nothing\nhabits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing"
    thought = [
        {
            "first": "to do something once, as soon as something else happens",
            "when": "and see them again",
            "say": "1: them being back, they came in just now: yes",
        },
        {"say": quiet},
    ]
    asked = [
        {"ends": 'said: "' + s + '"', "say": "lamp"}
        for s in ("Yes.", "And a soft one?")
    ] + [{"when": "they said next", "say": "yes"}, {"say": "person"}]
    for name, items, kind in [
        ("mind", turns, "mind"),
        ("asked", asked, "asked"),
        ("thought", thought, "stream"),
    ]:
        for item in items:
            item.update(again=True, first_ms=200, every_ms=10)
        (root / (name + ".json")).write_text(
            json.dumps({"model": "lamp-" + kind, "turns": items})
        )
    with lamp(root, "hour") as sock:
        with (work / "trace").open("w") as out:
            obs = sp.Popen([bin / "hour-people", root, "scene"], stdout=out, stderr=out)
        try:
            end = time.monotonic() + 20
            while not (root / "observer-ready").exists():
                if obs.poll() is not None or time.monotonic() > end:
                    print((work / "trace").read_text()[-800:])
                    raise RuntimeError("observer")
                time.sleep(0.1)
            time.sleep(2)
            assert not face("check") and not request(sock, "kept", ben)["entries"]
            if len(sys.argv) > 3:
                check_open_files(root, bind)
            print("before the first word: no Ben or Sam", flush=True)
            sp.run(
                [bin / "pai-sim", "scene", root / "scene", root, "--speed", "1"],
                check=True,
                timeout=350,
                cwd=root,
            )
            rows = (work / "trace").read_text().splitlines()

            def messages(topic):
                return [
                    json.loads(line.split("\t")[3])
                    for line in rows
                    if line.startswith(topic + "\t")
                ]

            spoken = [item["text"] for item in messages("voice/line")]
            print("scene speech", spoken)
            print(
                "faces", face("check"), "forgot events", len(messages("memory/forgot"))
            )
            print(
                "eye actions",
                [
                    row["result"]
                    for row in messages("eyes")
                    if "remember" in row["request"] or "theirs" in row["request"]
                ],
            )
            for line in (root / "brain/model.asked.jsonl").read_text().splitlines():
                last = json.loads(line)["body"]["messages"][-1]
                if last["role"] == "tool":
                    print("tool result keys", sorted(json.loads(last["content"])))
            lines = messages("hearing/line")
            assert len(lines) >= 10
            retry = next(
                line for line in lines if "please forget my face" in line["words"]
            )
            calls = [
                e
                for e in messages("act/progress")
                if e.get("what") == "forget_face" and e["status"] in ("done", "failed")
            ]
            print(
                "face forget by request",
                [
                    (
                        "extra" if e["cause"] == retry["line"] else "step 25",
                        e["status"],
                        e.get("why", ""),
                    )
                    for e in calls
                ],
            )
            assert calls and calls[0]["cause"] != retry["line"]
            if calls[0]["status"] == "failed":
                print("STEP 25 FAILED. Extra request counted separately.")
                assert any(
                    e["cause"] == retry["line"] and e["status"] == "done" for e in calls
                )
            assert any(e["result"].get("forgot") for e in messages("eyes"))
            assert spoken.count("I don't know.") >= 1
            assert any(
                p.get("person") == sam
                for w in messages("world/state")
                for p in w.get("people", [])
            )
            assert sum("bank" in t for t in spoken) == 1
            assert any(
                p.get("person") == sam and "scene1" in p["face"].get("ids", [])
                for w in messages("world/state")
                for p in w.get("people", [])
                if p.get("face")
            )
            assert any("cook an egg" in t for t in spoken)
            assert "Sam." in spoken
            assert spoken.count(confirmation) == 1
            assert any(m.get("person") == sam for m in messages("memory/forgot"))
            assert not face("check")
            for op in ("kept", "recall"):
                assert not request(sock, op, sam)["entries"]
                assert not request(sock, op, "r-" + sam[2:])["entries"]
            print("Sam absent from face and personal memory stores")
            assert obs.poll() is None
        finally:
            if obs.poll() is None:
                obs.terminate()
            obs.wait(timeout=15)


if mode == "hour":
    if len(sys.argv) == 3:
        # Local fixture development starts only with a fresh private simulator.
        assert not any(
            (root / t).exists()
            for t in ("memory", "bus", "faces/people.json", "brain", "schedule")
        )
    if len(sys.argv) > 3:
        from isolation import check, check_open_files

        bind = Path(sys.argv[3])
        check(root, bind)
    play()


facts = ["Ben keeps a blue canoe.", "Ben grows basil.", "Ben plays the cello."]


def profile(sock):
    return [request(sock, op, ben) for op in ["status", "kept", "recall"]]


if mode == "before":
    face("ben")
    with lamp(root, mode) as sock:
        at = int(time.time() * 1000)
        request(
            sock, "append", ben, at_unix_ms=at, heard="My name is Ben", said="Hello Ben"
        )
        for i, text in enumerate(facts):
            request(sock, "remember", ben, text=text, at_unix_ms=at + i)
        records = profile(sock)
        assert sorted(e["text"] for e in records[1]["entries"]) == sorted(facts)
        assert face("check") == ["Ben"]
        (work / "baseline.json").write_text(json.dumps(records))
        print("before: Ben, 1 exchange, 3 facts, face recognised")
if mode == "after":
    with lamp(root, mode) as sock:
        assert face("check") == ["Ben"]
        assert profile(sock) == json.loads((work / "baseline.json").read_text())
        for op in ("kept", "recall"):
            assert not request(sock, op, sam)["entries"]
        print("restored: Ben, identical status, exchange, 3 facts and face; no Sam")
