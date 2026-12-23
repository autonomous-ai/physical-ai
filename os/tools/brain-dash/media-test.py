#!/usr/bin/env python3
"""media-test.py: the camera and audio panes' checks, with no lamp (media_loop.py's fields, media.py's state)."""
import base64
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
check("a frame over 3 s old is not served", m.frame_bytes() is None)
m.line({"k": "lvl", "t": now - 20000, "db": -50, "floor": -60, "own": False})
m.line({"k": "lvl", "t": now, "db": -40, "floor": -60, "own": True})
check("levels older than 15 s are let go", [p[1] for p in m.state()["level"]] == [-40])
for i in range(200):
    m.line({"k": "ev", "topic": "name/heard", "t": now, "f": {"score": 0.5, "ago_ms": 1}})
check("at most 80 events are kept", len(m.state()["events"]) == 80)
check("without a lamp or a replay the session says so", (m.run() or m.state()["conn"]["state"]) == "none")

# a lamp whose clock is 9 s behind: its frame is placed on this computer's clock, so it is not taken for old
m2 = media.Media()
m2.line({"k": "st", "t": now - 9000, "cam": True, "subs": {}})
m2.line({"k": "cam", "t": now - 9000, "w": 640, "h": 480, "b": base64.b64encode(jpg).decode()})
check("a lamp clock 9 s behind still shows its frame", m2.frame_bytes() == jpg)

print("%d failed" % len(FAILS) if FAILS else "all passed")
sys.exit(1 if FAILS else 0)
