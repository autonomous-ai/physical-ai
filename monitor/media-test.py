#!/usr/bin/env python3
"""media-test.py: the camera and audio panes' checks, with no lamp (media_loop.py's fields, media.py's state)."""
import base64
import subprocess
import tempfile
import importlib.util
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
FAILS = []


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def check(what, ok):
    print(("PASS " if ok else "FAIL ") + what)
    if not ok:
        FAILS.append(what)


loop = load("media_loop")
media = load("media")

# hearing/line: five fields, never the words, whatever else the message carries
line = loop.event_fields("hearing/line", {"line": "h-9", "final": True, "called": {"open": True, "why": "name"},
                                          "who": 1, "start_us": 5, "words": "something said", "text": "x"})
check("hearing/line keeps its five fields", line == {"line": "h-9", "final": True, "open": True, "why": "name",
                                                      "who": 1, "start_us": 5})
check("hearing/line never carries words", "something said" not in json.dumps(line))
bad = loop.event_fields("hearing/line", {"line": "a sentence with spaces", "called": {"open": True, "why": "a word"},
                                         "who": "Anna"})
check("a line id that isn't an id, an unknown why and a named who are dropped",
      bad["line"] is None and bad["why"] is None and bad["who"] is None)
score = loop.event_fields("name/heard", {"score": 0.93, "ago_ms": 410, "extra": "x"})
check("a score keeps score and ago_ms only", score == {"score": 0.93, "ago_ms": 410})
check("a score out of 0..1 is dropped", loop.event_fields("stop/heard", {"score": 3})["score"] is None)

face = loop.face_fields({"id": "t7", "xmin": 0.1, "ymin": 0.2, "xmax": 0.3, "ymax": 0.5, "confidence": 0.9,
                         "facing": True, "looking": False, "speaking": {"state": "yes", "score": 0.7},
                         "name": "someone"})
check("a face keeps its box, id and states, and nothing else",
      face == {"id": "t7", "box": [0.1, 0.2, 0.3, 0.5], "conf": 0.9, "facing": True, "looking": False,
               "speaking": "yes", "speaking_score": 0.7})
check("a face with a box outside the picture is dropped",
      loop.face_fields({"id": "t1", "xmin": -0.1, "ymin": 0, "xmax": 0.5, "ymax": 0.5}) is None)

# a JPEG's size from its own header: SOI, an APP0, then SOF0 for 640x480
jpg = (b"\xff\xd8" + b"\xff\xe0\x00\x10" + b"JFIF\x00" + b"\x00" * 9
       + b"\xff\xc0\x00\x11\x08" + (480).to_bytes(2, "big") + (640).to_bytes(2, "big") + b"\x03" + b"\x00" * 9)
check("a JPEG's size is read from its SOF", loop.jpeg_size(jpg) == (640, 480))

# media.py keeps the newest frame and the last 15 s, and serves no frame that is old or not a JPEG
m = media.Media()
now = int(time.time() * 1000)
m.line({"k": "cam", "t": now, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("a frame is kept", m.frame_bytes() == jpg)
m.line({"k": "cam", "t": now, "b": base64.b64encode(b"not a jpeg").decode()})
check("a frame that is not a JPEG is not taken", m.frame_bytes() == jpg)
m.line({"k": "cam", "t": now - 10000, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("a frame that came late is served with its own time, so the page can say its age",
      m.frame_bytes() == jpg and m.state()["now"] - m.state()["frame"]["t"] >= 10000)
m.line({"k": "st", "t": now, "cam": False, "subs": {}})
check("a shut camera takes the last frame with it", m.frame_bytes() is None and m.state()["frame"] is None)
m.line({"k": "lvl", "t": now - 20000, "db": -50, "floor": -60, "own": False})
m.line({"k": "lvl", "t": now, "db": -40, "floor": -60, "own": True})
check("levels older than 15 s are let go", [p[1] for p in m.state()["level"]] == [-40])
for i in range(200):
    m.line({"k": "ev", "topic": "name/heard", "t": now, "f": {"score": 0.5, "ago_ms": 1}})
check("at most 80 events are kept", len(m.state()["events"]) == 80)
check("without a lamp or a replay the session says so", (m.run() or m.state()["conn"]["state"]) == "none")

# the words heard and said: a line's pieces joined into one entry, timed by its first piece, until it finishes
piece = loop.event_fields("voice/heard", {"text": "hello ", "finished": False, "request": 4, "locale": "en_GB"})
check("a piece of words keeps text, finished and request", piece == {"text": "hello ", "finished": False, "request": 4})
check("a piece's words are cut at 2000", len(loop.event_fields("voice/said", {"text": "x" * 5000})["text"]) == 2000)
HEARS_FORGETS = {"k": "st", "t": now, "cam": True, "subs": {"memory/forgot": "ok"}}
m3 = media.Media()
m3.line(HEARS_FORGETS)
m3.line({"k": "ev", "topic": "voice/heard", "t": now - 500, "f": piece})
m3.line({"k": "ev", "topic": "voice/said", "t": now - 400, "f": {"text": "Hi", "finished": True, "request": 4}})
m3.line({"k": "ev", "topic": "voice/heard", "t": now - 300, "f": {"text": "lamp", "finished": False, "request": 4}})
m3.line({"k": "ev", "topic": "voice/heard", "t": now - 200, "f": {"text": "", "finished": True, "request": None}})
m3.line({"k": "ev", "topic": "voice/heard", "t": now - 100, "f": {"text": "", "finished": True, "request": None}})
m3.line({"k": "ev", "topic": "voice/heard", "t": now, "f": {"text": "next", "finished": False, "request": 5}})
ev = m3.state()["events"]
check("a heard line's pieces are one entry, a closing empty piece ends it, and the next line is its own",
      [(e["topic"], e["f"]["text"], e["f"]["finished"]) for e in ev] ==
      [("voice/heard", "hello lamp", True), ("voice/said", "Hi", True), ("voice/heard", "next", False)])
check("a joined line is timed by its first piece", ev[0]["t"] == m3.here(now - 500))

# a forget reaches the words: a forget clears every event and the line still coming; words go after 10 minutes;
# and no words are kept while the loop can't hear forgets
m3.line({"k": "forgot", "t": now})
m3.line({"k": "ev", "topic": "voice/heard", "t": now + 1, "f": {"text": " more", "finished": True, "request": 5}})
check("a forget clears the words kept, and the line still coming", [e["f"]["text"] for e in m3.state()["events"]]
      == [" more"])
m4 = media.Media()
m4.line(HEARS_FORGETS)
m4.line({"k": "ev", "topic": "voice/heard", "t": now - 11 * 60000, "f": {"text": "old", "finished": True}})
m4.line({"k": "ev", "topic": "name/heard", "t": now - 11 * 60000, "f": {"score": 0.9, "ago_ms": 1}})
m4.line({"k": "ev", "topic": "voice/said", "t": now - 60000, "f": {"text": "new", "finished": True}})
check("words over 10 minutes old go, and other events stay",
      [(e["topic"], e["f"].get("text")) for e in m4.state()["events"]] == [("name/heard", None), ("voice/said", "new")])
m5 = media.Media()
m5.line({"k": "st", "t": now, "cam": True, "subs": {"memory/forgot": "nobody_listens"}})
m5.line({"k": "ev", "topic": "voice/heard", "t": now, "f": {"text": "unheard", "finished": True}})
check("no words are kept while forgets can't be heard, and the state says so",
      m5.state()["events"] == [] and m5.state()["words"] == "not shown")

# touch and air
touch = loop.event_fields("controls/touch", {"source": "head", "gesture": "stroke", "active_names": ["left", "<b>"],
                                             "position": 0.4, "released_us": 9, "enabled": True, "session_id": "s"})
check("a touch keeps source, gesture, its pads' names, position, released and enabled",
      touch == {"source": "head", "gesture": "stroke", "pads": ["left"], "position": 0.4, "released": True,
                "enabled": True})
air = loop.air_fields({"co2_ppm": 950, "pm2_5": 3.5, "humidity": 140, "temperature": 24.5, "feel": "fine"})
check("air keeps its values, and one out of range is dropped",
      air["co2_ppm"] == 950 and air["pm2_5"] == 3.5 and air["humidity"] is None and air["feel"] == "fine")
m3.line({"k": "air", "t": now, "fresh": True, "f": air})
check("the air's newest reading is in the state", m3.state()["air"]["co2_ppm"] == 950)

# the loop's own read of a forget, on a bus folder of its own (Linux: the loop uses epoll): one subscriber socket on
# memory/forgot, whose subs/ some program made; a forget for a named person comes out as {"k", "t"} alone
if hasattr(__import__("select"), "epoll"):
    import io
    import socket
    with tempfile.TemporaryDirectory() as root:
        os.makedirs(os.path.join(root, "memory/forgot/subs"))
        loop.ROOT = root
        subs = loop.Subs()
        subs.sync()
        socks = os.listdir(os.path.join(root, "memory/forgot/subs"))
        tx = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        for name in socks:
            tx.sendto(b'{"source":"memory","seq":1}\n{"person":"p-anna"}', os.path.join(root, "memory/forgot/subs", name))
        out, keep = io.StringIO(), sys.stdout
        sys.stdout = out
        try:
            subs.drain(1.0)
        finally:
            sys.stdout = keep
        subs.cleanup()
        got = [json.loads(x) for x in out.getvalue().splitlines()]
        check("the loop hears a forget on its own socket and passes on that it came, never whose",
              subs.why.get("memory/forgot") == "ok" and len(got) == 1 and sorted(got[0]) == ["k", "t"]
              and got[0]["k"] == "forgot" and "anna" not in out.getvalue())
        check("the loop's socket is gone as it ends", os.listdir(os.path.join(root, "memory/forgot/subs")) == [])
    loop.ROOT = "/run/pai-bus"
else:
    print("SKIP the loop's own read of a forget (no epoll here; CI runs it on Linux)")

# one frame on its way at a time, over the real session: media.py gives the loop its text after the text's length and
# leaves the input open; it answers each frame with one line. The "ssh" here is this computer's python, whose "lamp"
# sends a frame, then a second only if the line for the first came (else it says so with a frame of another size).
FAKE_SSH = r"""
import base64, json, select, sys, time
i = sys.stdin.buffer
src = i.read(int(i.readline()))
compile(src, "media_loop", "exec")
jpg = base64.b64encode(b"\xff\xd8" + b"\0" * 200000).decode()
def cam(w):
    print(json.dumps({"k": "cam", "t": int(time.time() * 1000), "w": w, "h": 1, "b": jpg}), flush=True)
print(json.dumps({"k": "st", "t": int(time.time() * 1000), "cam": True, "subs": {}}), flush=True)
cam(1)
came = select.select([i], [], [], 10)[0] and i.readline() == b"\n"
cam(2 if came else 99)
time.sleep(30)
"""
m6 = media.Media(ssh=[sys.executable, "-c", FAKE_SSH])
m6.asked()
end = time.time() + 15
while time.time() < end and (m6.state()["frame"] or {}).get("seq") != 2:
    time.sleep(0.05)
got = m6.state()
check("each frame that came is answered, and the next one follows", got["conn"]["state"] == "live"
      and (got["frame"] or {}).get("w") == 2)
m6.stop()
m6.thread.join(20)
check("the end of the session takes the last frame with it", m6.state()["frame"] is None)

# the loop itself, on Linux: a newer frame waits until the one before is answered, and the loop ends with its input
if hasattr(__import__("select"), "epoll"):
    import select
    with tempfile.TemporaryDirectory() as root:
        cam_file = os.path.join(root, "camera.jpg")
        with open(cam_file, "wb") as f:
            f.write(jpg)
        with open(os.path.join(HERE, "media_loop.py")) as f:
            src = f.read()
        src = src.replace('"/run/pai-bus"', repr(root)).replace('"/run/pai-eyes-image/camera.jpg"', repr(cam_file)).encode()
        boot = media.REMOTE.split(" -c ", 1)[1].strip("'")
        proc = subprocess.Popen([sys.executable, "-u", "-c", boot], stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)
        proc.stdin.write(b"%d\n" % len(src) + src)

        def frames(seconds):
            n, end = 0, time.time() + seconds
            while time.time() < end:
                if select.select([proc.stdout], [], [], 0.05)[0]:
                    n += json.loads(proc.stdout.readline())["k"] == "cam"
            return n
        first = frames(2)
        with open(cam_file, "wb") as f:
            f.write(jpg + b"\0")
        held = frames(1.5)
        proc.stdin.write(b"\n")
        after = frames(1.5)
        check("the loop holds a newer frame until the one before has come", (first, held, after) == (1, 0, 1))
        proc.stdin.close()
        try:
            ended = proc.wait(timeout=5) == 0
        except subprocess.TimeoutExpired:
            ended = False
            proc.kill()
        check("the loop ends when the computer's side is gone", ended)
else:
    print("SKIP the loop's own wait for a frame's answer (no epoll here; CI runs it on Linux)")

# a lamp whose clock is 9 s behind: its frame is placed on this computer's clock, so it is not taken for old
m2 = media.Media()
m2.line({"k": "st", "t": now - 9000, "cam": True, "subs": {}})
m2.line({"k": "cam", "t": now - 9000, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("a lamp clock 9 s behind still shows its frame", m2.frame_bytes() == jpg)



# the picture a moment had: the kept one nearest its time, ten minutes of them, and none after a forget
m3 = media.Media()
for n in range(3):
    m3.line({"k": "cam", "t": now - 300000 + n * 1000, "w": 640, "h": 480, "b": base64.b64encode(jpg + bytes([n])).decode()})
check("a moment finds the picture nearest its time", m3.frame_at(now - 298900) == (now - 299000, jpg + b"\1"))
m3.line({"k": "cam", "t": now + 301500, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("pictures over 10 minutes old go", [t for t, _ in m3.shown] == [now - 298000, now + 301500])
m3.line({"k": "forgot", "t": now})
check("a forget takes every kept picture, and the newest", m3.frame_at(now) is None and m3.shown_bytes == 0 and m3.frame is None)
for kind in ({"k": "cam", "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()}, {"k": "faces", "f": [{"name": "Sam"}]},
             {"k": "ev", "topic": "hearing/line", "f": {"line": "h-1"}}):
    m3.line(dict(kind, t=now - 1))
check("a picture, a face or an event from before a forget is refused, however late it comes",
      m3.frame is None and m3.faces is None and not m3.shown and not m3.events)
m3.line({"k": "cam", "t": now + 1, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("one from after it is kept", m3.frame_bytes() == jpg)

# a session that ends takes everything with it, and the page is told
ends = media.Media(ssh=[sys.executable, "-c", """import json, sys, time
sys.stdin.buffer.readline()
for x in ({"k": "st", "cam": True, "subs": {"memory/forgot": "ok"}}, {"k": "cam", "w": 4, "h": 3, "b": %r},
          {"k": "ev", "topic": "voice/heard", "f": {"text": "words", "finished": True}}):
    print(json.dumps(dict(x, t=%d)), flush=True)
time.sleep(0.5)""" % (base64.b64encode(jpg).decode(), now)])
ends.asked_at, seen = time.time(), []
real = ends.set_conn


def set_conn(state, error=None):
    real(state, error)
    seen.append((state, len(ends.shown), len(ends.events), ends.frame is None, ends.gone))
    if state == "down":
        ends.stopping = True


ends.set_conn = set_conn
line = ends.line
most = []
ends.line = lambda raw: (line(raw), most.append((len(ends.shown), len(ends.events))))
ends.run()
check("a dropped session keeps no picture and no word", most[-1] == (1, 1) and [x for x in seen if x[0] == "down"] == [("down", 0, 0, True, 1)])

# the robot's own lines go to the moments, whole, only while forgets are heard
told = []
m4 = media.Media(tell=lambda *line: told.append(line))
said = loop.event_fields("voice/line", {"text": "Hi.", "by": "lamp", "answers": "h-9", "cut": True, "other": 1})
m4.line({"k": "ev", "topic": "voice/line", "t": now, "f": said})
m4.line({"k": "st", "t": now, "cam": True, "subs": {"memory/forgot": "ok"}})
m4.line({"k": "ev", "topic": "voice/line", "t": now, "f": said})
check("a line it says names what it answers, and is told only while forgets are heard",
      told == [("voice/line", now, {"text": "Hi.", "by": "lamp", "answers": "h-9", "cut": True})])


print("%d failed" % len(FAILS) if FAILS else "all passed")
sys.exit(1 if FAILS else 0)
