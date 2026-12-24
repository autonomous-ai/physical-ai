# media_loop.py: the camera and audio panes' loop on the lamp, run by media.py over its own SSH session.
#
# It is sent on standard input (media.py's REMOTE: its length on one line, then itself), so nothing is installed on
# the lamp. After it, standard input carries one line back for each frame that reached the computer: the next frame is
# sent only then, so frames never queue on a slow link and the newest one is the one on the page. It runs only while a
# page is open (media.py ends it 20 s after the last one stops asking).
# It runs as root because the eyes' frame file is the `lampos` user's alone and the bus is the `pai` group's;
# it writes nothing on the lamp but its own subscriber sockets, which it gives the topic folder's group, as a
# subscriber of that group would have them, and removes as it ends.
#
# What it prints, one JSON line each:
#   {"k": "cam", "t": ms, "w": w, "h": h, "b": base64 JPEG}   the eyes' newest frame (camera/image's file), at
#                                                            most 4 a second, only while the camera is open, and
#                                                            none while the one before is still on its way
#   {"k": "faces", "t": ms, "f": [...]}                       humans/faces/tracked: each face's id, box,
#                                                            confidence, facing, looking and speaking
#   {"k": "lvl", "t": ms, "db": dBFS, "floor": dBFS, "own": bool}   ears/level, the room's loudness
#   {"k": "ev", "topic": T, "t": ms, "f": {...}}             name/heard, name/rising, stop/heard (score, ago_ms),
#                                                            hearing/line (line, final, called, who, start_us),
#                                                            voice/heard and voice/said (text, finished, request:
#                                                            a piece of a line's words), controls/touch (source,
#                                                            gesture, pads, position, released, enabled),
#                                                            voice/line (each line it says: text, by, ask, answers, cut)
#   {"k": "forgot", "t": ms}                                 memory/forgot or forgot_one: a forget came (never whose)
#   {"k": "air", "t": ms, "fresh": bool, "f": {...}}          air/state, the air sensor's newest reading
#   {"k": "st", "t": ms, "cam": bool, "subs": {topic: why}}  every 2 s: what it can read now
# Never sound: no audio topic is touched. The words heard and said (voice/heard, voice/said) are for the page on
# the computer's loopback alone, as the product owner asked (the PM's 14:09 on #12464): like a frame, they go only
# to media.py, which keeps the last few in memory and serves them on 127.0.0.1, never to a file or a log.
import base64
import json
import os
import re
import select
import socket
import struct
import sys
import time

ROOT = "/run/pai-bus"
FRAME = "/run/pai-eyes-image/camera.jpg"     # pai-eyes' camera_image::PATH
FRAME_MOST = 1 << 20
FRAME_EVERY_S = 0.25
FACES = "humans/faces/tracked"
LEVEL = "ears/level"
AIR = "air/state"
SPEECH = ("voice/heard", "voice/said")
TOUCH = "controls/touch"
FORGOT = ("memory/forgot", "memory/forgot_one")
LINE = "voice/line"
EVENTS = ("name/heard", "name/rising", "stop/heard", "hearing/line", LINE) + SPEECH + (TOUCH,) + FORGOT
TEXT_MOST = 2000
SOURCES = {"primary", "reset", "head", "strip"}
GESTURES = {"touch", "tap", "stroke", "hold", "slide"}
PAD = re.compile(r"^[A-Za-z0-9_ -]{1,24}$")
NAME = "dash-media"
LIFETIME_S = 3 * 3600
ID = re.compile(r"^[A-Za-z0-9_.:@-]{1,64}$")
WHY = {"name", "window", "touch", "computer", "for_me", "typed"}
SPEAKING = {"yes", "no", "unknown"}
SO_TIMESTAMP = getattr(socket, "SO_TIMESTAMP", 29)
STAMP = struct.Struct("qq").unpack_from


def now_ms():
    return int(time.time() * 1000)


def emit(obj):
    try:
        sys.stdout.write(json.dumps(obj, separators=(",", ":")) + "\n")
        sys.stdout.flush()
    except (BrokenPipeError, OSError):
        raise SystemExit(0)


def num(v, lo, hi):
    if isinstance(v, bool) or not isinstance(v, (int, float)) or v != v or not lo <= v <= hi:
        return None
    return round(float(v), 4)


def flag(v):
    return v if isinstance(v, bool) else None


def split(raw):
    """A bus message (a header line, then the payload): (header, payload) as JSON, or (None, None)."""
    cut = raw.find(b"\n")
    if cut < 0:
        return None, None
    try:
        head, body = json.loads(raw[:cut]), json.loads(raw[cut + 1:])
    except ValueError:
        return None, None
    if not isinstance(head, dict) or not isinstance(body, dict):
        return None, None
    return head, body


def read_kept(topic, most=65536):
    try:
        with open("%s/%s/latest" % (ROOT, topic), "rb") as f:
            raw = f.read(most + 1)
    except OSError:
        return None, None
    if len(raw) > most:
        return None, None
    return split(raw)


def fresh(head):
    """A kept value still meant now: its own time plus its expiry, when it gives one."""
    at, exp = head.get("at_unix_ms"), head.get("expires_ms")
    if isinstance(at, int) and isinstance(exp, int) and exp > 0:
        return now_ms() <= at + exp
    return True


def air_fields(body):
    out = {k: num(body.get(k), lo, hi) for k, lo, hi in (("pm1_0", 0, 1000), ("pm2_5", 0, 1000), ("pm4_0", 0, 1000),
                                                         ("pm10", 0, 1000), ("humidity", 0, 100),
                                                         ("temperature", -40, 125), ("co2_ppm", 0, 65535))}
    feel = body.get("feel")
    out["feel"] = feel if feel in ("fresh", "fine", "stuffy", "very_stuffy", "unknown") else None
    return out


def face_fields(face):
    if not isinstance(face, dict) or not isinstance(face.get("id"), str) or not ID.match(face["id"]):
        return None
    box = [num(face.get(k), 0, 1) for k in ("xmin", "ymin", "xmax", "ymax")]
    if None in box:
        return None
    out = {"id": face["id"], "box": box, "conf": num(face.get("confidence"), 0, 1),
           "facing": flag(face.get("facing")), "looking": flag(face.get("looking"))}
    sp = face.get("speaking")
    if isinstance(sp, dict) and sp.get("state") in SPEAKING:
        out["speaking"] = sp["state"]
        out["speaking_score"] = num(sp.get("score"), 0, 1)
    return out


def event_fields(topic, body):
    if topic == "hearing/line":
        called = body.get("called") if isinstance(body.get("called"), dict) else {}
        line = body.get("line")
        who = body.get("who")
        return {"line": line if isinstance(line, str) and ID.match(line) else None,
                "final": flag(body.get("final")),
                "open": flag(called.get("open")),
                "why": called.get("why") if called.get("why") in WHY else None,
                "who": who if isinstance(who, int) and not isinstance(who, bool) and 0 <= who < 256 else None,
                "start_us": body.get("start_us") if isinstance(body.get("start_us"), int) else None}
    if topic in SPEECH:
        text, req = body.get("text"), body.get("request")
        return {"text": text[:TEXT_MOST] if isinstance(text, str) else None, "finished": flag(body.get("finished")),
                "request": req if isinstance(req, int) and not isinstance(req, bool) and req >= 0 else None}
    if topic == LINE:
        text = body.get("text")
        out = {k: body[k] for k in ("by", "source", "app", "ask", "own", "answers")
               if isinstance(body.get(k), str) and ID.match(body[k])}
        return dict(out, text=text[:TEXT_MOST] if isinstance(text, str) else None, cut=flag(body.get("cut")) or False)
    if topic == TOUCH:
        pads = body.get("active_names") if isinstance(body.get("active_names"), list) else []
        return {"source": body.get("source") if body.get("source") in SOURCES else None,
                "gesture": body.get("gesture") if body.get("gesture") in GESTURES else None,
                "pads": [x for x in pads[:8] if isinstance(x, str) and PAD.match(x)],
                "position": num(body.get("position"), 0, 1),
                "released": body.get("released_us") is not None, "enabled": flag(body.get("enabled"))}
    ago = body.get("ago_ms")
    return {"score": num(body.get("score"), 0, 1),
            "ago_ms": ago if isinstance(ago, int) and not isinstance(ago, bool) and 0 <= ago < 600000 else None}


class Subs:
    """One subscriber socket per event topic, made as the bus library makes one, given the folder's group."""

    def __init__(self):
        self.ep = select.epoll()
        self.socks = {}       # topic -> (socket, path)
        self.by_fd = {}
        self.why = {}
        self.buf = bytearray(65537)

    def sync(self):
        for topic in EVENTS:
            s = self.socks.get(topic)
            if s is not None and os.path.exists(s[1]):
                continue
            if s is not None:
                self.drop(topic)
            subs = "%s/%s/subs" % (ROOT, topic)
            try:
                gid = os.stat(subs).st_gid
            except OSError:
                self.why[topic] = "nobody_listens"
                continue
            birth = "%s/%s.%d.new" % (subs, NAME, os.getpid())
            path = "%s/%s.%d.sock" % (subs, NAME, os.getpid())
            sock = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
            try:
                sock.bind(birth)
                os.chown(birth, -1, gid)
                os.chmod(birth, 0o660)
                sock.setsockopt(socket.SOL_SOCKET, SO_TIMESTAMP, 1)
                sock.setblocking(False)
                os.link(birth, path)
            except OSError as e:
                sock.close()
                self.why[topic] = type(e).__name__
                continue
            finally:
                try:
                    os.unlink(birth)
                except OSError:
                    pass
            self.socks[topic] = (sock, path)
            self.by_fd[sock.fileno()] = (topic, sock)
            self.ep.register(sock.fileno(), select.EPOLLIN)
            self.why[topic] = "ok"

    def drop(self, topic):
        sock, path = self.socks.pop(topic)
        self.by_fd.pop(sock.fileno(), None)
        try:
            self.ep.unregister(sock.fileno())
        except OSError:
            pass
        try:
            os.unlink(path)
        except OSError:
            pass
        sock.close()

    def drain(self, wait_s):
        for fd, _ in self.ep.poll(wait_s):
            topic, sock = self.by_fd.get(fd, (None, None))
            if sock is None:
                continue
            while True:
                try:
                    n, anc, _, _ = sock.recvmsg_into([self.buf], 64)
                except (BlockingIOError, InterruptedError, OSError):
                    break
                ms = now_ms()
                for level, kind, data in anc:
                    if level == socket.SOL_SOCKET and kind == SO_TIMESTAMP and len(data) >= 16:
                        sec, usec = STAMP(data)
                        ms = sec * 1000 + usec // 1000
                if n > 65536:
                    continue
                _, body = split(bytes(self.buf[:n]))
                if topic in FORGOT:
                    emit({"k": "forgot", "t": ms})
                elif body is not None:
                    emit({"k": "ev", "topic": topic, "t": ms, "f": event_fields(topic, body)})

    def cleanup(self):
        for topic in list(self.socks):
            self.drop(topic)


def jpeg_size(data):
    """The frame's width and height from its own SOF header, or (None, None)."""
    i = 2
    while i + 9 < len(data):
        if data[i] != 0xFF:
            return None, None
        marker = data[i + 1]
        seg = (data[i + 2] << 8) | data[i + 3]
        if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
            return (data[i + 7] << 8) | data[i + 8], (data[i + 5] << 8) | data[i + 6]
        i += 2 + seg
    return None, None


def main():
    started = time.time()
    parent = os.getppid()
    subs = Subs()
    last_frame = None
    on_its_way = False           # a frame was sent and the computer hasn't said it came
    os.set_blocking(0, False)
    subs.ep.register(0, select.EPOLLIN)
    last_faces = None
    last_level = None
    last_air = None
    next_frame = next_status = 0.0
    signal_stop = []
    import signal
    signal.signal(signal.SIGTERM, lambda *a: signal_stop.append(1))
    signal.signal(signal.SIGHUP, lambda *a: signal_stop.append(1))
    try:
        while not signal_stop and time.time() - started < LIFETIME_S and os.getppid() == parent:
            now = time.time()
            try:
                back = os.read(0, 64)
                if not back:
                    break                # the computer's side is gone
                on_its_way = False
            except BlockingIOError:
                pass
            if now >= next_status:
                subs.sync()
                emit({"k": "st", "t": now_ms(), "cam": os.path.exists(FRAME), "subs": dict(subs.why)})
                next_status = now + 2
            if now >= next_frame:
                next_frame = now + FRAME_EVERY_S
                try:
                    st = os.stat(FRAME)
                    key = (st.st_mtime_ns, st.st_size, st.st_ino)
                    if not on_its_way and key != last_frame and 0 < st.st_size <= FRAME_MOST:
                        with open(FRAME, "rb") as f:
                            data = f.read(FRAME_MOST + 1)
                        if data[:2] == b"\xff\xd8" and len(data) <= FRAME_MOST:
                            w, h = jpeg_size(data)
                            emit({"k": "cam", "t": st.st_mtime_ns // 1000000, "w": w, "h": h,
                                  "b": base64.b64encode(data).decode("ascii")})
                            last_frame = key
                            on_its_way = True
                except OSError:
                    if last_frame is not None:
                        next_status = 0.0        # the camera was just shut: say so at once
                    last_frame = None
                head, body = read_kept(FACES)
                if head is not None and head.get("seq") != last_faces:
                    last_faces = head.get("seq")
                    faces = body.get("faces") if isinstance(body.get("faces"), list) else []
                    emit({"k": "faces", "t": head.get("at_unix_ms") if isinstance(head.get("at_unix_ms"), int)
                          else now_ms(), "fresh": fresh(head),
                          "f": [x for x in (face_fields(f) for f in faces[:16]) if x]})
                head, body = read_kept(AIR, 4096)
                if head is not None and head.get("seq") != last_air:
                    last_air = head.get("seq")
                    emit({"k": "air", "t": head.get("at_unix_ms") if isinstance(head.get("at_unix_ms"), int)
                          else now_ms(), "fresh": fresh(head), "f": air_fields(body)})
            head, body = read_kept(LEVEL, 4096)
            if head is not None and head.get("seq") != last_level:
                last_level = head.get("seq")
                emit({"k": "lvl", "t": head.get("at_unix_ms") if isinstance(head.get("at_unix_ms"), int) else now_ms(),
                      "db": num(body.get("level_db"), -120, 0), "floor": num(body.get("floor_db"), -120, 0),
                      "own": flag(body.get("own_voice"))})
            subs.drain(0.1)
    finally:
        subs.cleanup()


if __name__ == "__main__":
    main()
