"""A trial, not to be merged: the examples that the comparer has no row for, or that came out differently twice, several times each on the
virtual lamp at ROBOT: what each prints, how it ends, and what the lamp did meanwhile (joints moved, the light's changes, lines said)."""
import json, os, signal, subprocess, sys, time
import pai

TIMES = int(sys.argv[1])
KNOCK = {"short": True, "peak_db": -20, "floor_db": -60}
P = [sys.executable, "-u"]
ROWS = {  # the command, how long it may run, and at which seconds somebody knocks
    "hello.mjs": (["node", "sdk/examples/hello.mjs"], 30, ()),
    "knock_thought": ([*P, "sdk/examples/knock_thought.py"], 32, (5,)),
    "clap_dance": ([*P, "sdk/examples/clap_dance.py"], 25, (5,)),
    "little-dance --": ([*P, "sdk/examples/little-dance/main.py"], 22, ()),
}


def once(name):
    command, most, knocks = ROWS[name]
    low, high, lights, lines, fates = {}, {}, [], [0], []

    def joints(m):
        for joint, at in zip(m.get("name", []), m.get("position", [])):
            low[joint], high[joint] = min(low.get(joint, at), at), max(high.get(joint, at), at)

    def light(m):
        now = [m.get(k) for k in ("on", "colour", "level")]
        if not lights or lights[-1] != now:
            lights.append(now)
    with pai.connect() as here:
        for topic, heard in (("body/joint_states", joints), ("light/state", light), ("voice/line", lambda m: lines.__setitem__(0, lines[0] + 1)),
                             ("body/gesture", lambda m: fates.append([m.get("name"), m.get("state"), m.get("why") or m.get("fate")]))):
            try:
                pai.subscribe(topic, heard)
            except pai.LampError as error:
                print(f"  {topic}: {error}")
        begun = time.monotonic()
        child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        left = list(knocks)
        while child.poll() is None and time.monotonic() - begun < most:
            if left and time.monotonic() - begun >= left[0]:
                left.pop(0)
                pai.publish("ears/sudden", KNOCK)
            if name.startswith("little") and time.monotonic() - begun > 2:
                pai.publish("ears/classes", {"scores": {"music": 0.9}})
            time.sleep(0.2)
        code = child.poll()
        if code is None:
            child.send_signal(signal.SIGINT)
        try:
            said, _ = child.communicate(timeout=8)
        except subprocess.TimeoutExpired:
            child.kill()
            said, _ = child.communicate()
        time.sleep(4)
    return dict(example=name, exit=code if code is not None else "ended by us", took_s=round(time.monotonic() - begun, 1),
                moved={j: round(high[j] - low[j], 2) for j in low if high[j] - low[j] > .02}, lights=lights, lines=lines[0], gestures=fates[:14],
                printed=said.splitlines()[-8:])


for turn in range(TIMES):
    for name in ROWS:
        try:
            print(json.dumps(dict(once(name), turn=turn + 1)), flush=True)
        except Exception as error:  # a row that can't be had says why, and the others go on
            print(json.dumps(dict(example=name, turn=turn + 1, failed=repr(error))), flush=True)
