#!/usr/bin/env python3
# measure.py — how strong the lamp's speaker, its room microphone and its head ring are, as numbers, and whether both microphones hear
# (review #12331, section 1; the hardware lead, 25 Dec 2026). The kit's other checks only ask whether each part lives. This version
# writes the numbers down and judges nobody: limits come from lamps known to be good (README, "how strong").
#
#   measure.py sound PROMPT.wav ROOM VOICE   says the prompt, once, as the run would have said it anyway, while both microphones
#                                            (their ALSA cards) listen. About 5 s longer than the prompt alone
#   measure.py arm SECONDS ROOM              the room microphone listens while the arm moves (the start of the stress test): a sound
#                                            the speaker has no part in, so a weak speaker and a weak microphone are told apart
#   measure.py ring [v2]                     by hand only: the ring in red, green and blue, then one LED after the other, seen by the
#                                            head's own camera, the arm folded on its rest and lampOS's voice stopped. Only on a v2
#                                            arm (given, or as the record says), whose folded camera looks at the lamp's own base
#   measure.py back                          HAT v1: the room microphone's setting back, when a measurement was killed before it did that
#
# SPEAKER_DB    the prompt at the room microphone, the one with no gain control of its own: the speaker's strength
# MIC_VOICE     heard or not heard, no strength: the voice microphone's chip evens levels out (Jieli) or takes much of the lamp's own
#               voice away (ReSpeaker)
# MIC_ROOM_DB   the arm's noise at the room microphone: that microphone's own strength
# RING_*        what the camera saw of each colour, and which of the 32 LEDs give light
#
# Sound levels are 300 to 4000 Hz, the room's noise just before taken off, and as if the prompt's file were at -20 dBFS, so another
# copy of the prompts gives the same number. No sound and no picture is kept: numbers only, all of them in measure.jsonl.
# Nothing is recorded or looked at unless the privacy slide is open (lamp-guard.sh slide): asked before, every second or so meanwhile,
# and after. Closed, the listening stops at once and what was heard is thrown away. Whatever cannot be measured is "not checked: <why>",
# never a pass, and "not checked: dead: <why>" when the part itself looks dead. This program never fails a run.
# The file `said` beside measure.jsonl is there once the prompt was said, whatever became of this program: factory-run.sh goes by it,
# and by hand exit 1 says that it was not said. Prints RECORD KEY=value lines. As root. Python 3 standard library, arecord, aplay,
# amixer, v4l2-ctl.
import array, atexit, collections, fcntl, glob, hashlib, json, math, os, signal, struct, subprocess, sys, threading, time, wave

HERE = os.path.dirname(os.path.abspath(__file__))
KEPT = os.environ.get("MEASURE_KEPT", "/var/lib/lamp-test/measure.jsonl")
SAID, GAIN_WAS = (os.path.join(os.path.dirname(KEPT), n) for n in ("said", "room-gain"))
SYS = os.environ.get("MEASURE_SYS", "/sys")            # a test's
SPEAKER = "device_speaker"


class NotChecked(Exception):
    """Why something could not be measured. Never a pass, never a fail."""


class Dead(NotChecked):
    """The same, of a part that looks dead: factory-run.sh says it beside the PASS."""

    def __str__(self):
        return "dead: " + super().__str__()


def out(**kv):
    for k, v in kv.items():
        print(f"RECORD {k}={v}", flush=True)


def keep(**kv):
    """Every number of this look, one JSON object a line, for limits and questions nobody has thought of yet."""
    try:
        with open(KEPT, "a") as f:
            f.write(json.dumps({"at": time.strftime("%Y-%m-%d %H:%M:%S"), **kv}, separators=(",", ":")) + "\n")
    except OSError as e:
        print(f"measure: {KEPT}: {e}", flush=True)


def slide():
    """The privacy slide as lamp-guard.sh reads it on either board: open, closed, or what it says instead."""
    try:
        r = subprocess.run(["bash", os.path.join(HERE, "lamp-guard.sh"), "slide"], capture_output=True, text=True, timeout=8)
    except subprocess.TimeoutExpired:
        return "not read in 8 s"
    said = [l for l in r.stdout.splitlines() if l.startswith("SLIDE|")]
    return said[-1].split("|", 1)[1] if said else "not read"


def slide_open():
    s = slide()
    if s != "open":
        raise NotChecked("the privacy slide is closed" if s == "closed" else f"the privacy slide cannot be told ({s})")


class Watch:
    """The slide asked again, a second after each answer, while something listens or looks. Not open: shut() at once, and why says so."""

    def __init__(self, shut):
        self.shut, self.why, self.over = shut, None, threading.Event()
        self.t = threading.Thread(target=self._ask, daemon=True); self.t.start()

    def _ask(self):
        while not self.over.wait(1.0):
            try:
                slide_open()
            except (NotChecked, OSError) as why:
                self.why = str(why); self.shut()
                return

    def still(self):
        if self.why:
            raise NotChecked(self.why)

    def end(self):
        """The last look: what was measured counts only if the slide was open all along and is so now."""
        self.over.set(); self.t.join(); self.still(); slide_open()


# --- sound -----------------------------------------------------------------------------------------------------------------------

RATE, STEP = 16000, 0.02          # what every one of the four microphones gives through plughw; a level each 20 ms
SETTLE, QUIET, TAIL = 2.0, 1.0, 0.3   # a card's first 2 s are its own settling (the codec clicks, or reads -71 dBFS whatever it hears)
NOMINAL, CEILING = -20.0, 31000
# HAT v1's room microphone is on the C-Media card: its gain control off (it is not linear with it), and for the prompt its gain at the
# bottom, since the speaker is a hand's breadth away. What was there is put back.
CMEDIA = "device_cmedia"
CMEDIA_GAIN = {"sound": 0, "arm": 4}
LITE = "Lite"                     # the ReSpeaker's card
# The player says by itself that the prompt was said, so it is said once whatever becomes of this program: the file is there from before
# the first sound, and gone again when aplay ended with an error before a second of it was out (a busy speaker, or none).
PLAY = 't=$(date +%s%3N); : >"$1" || exit 1; aplay -q -D "$2" "$3" && exit; r=$?; [ $(($(date +%s%3N) - t)) -ge 1000 ] || rm -f "$1"; exit $r'
NO_STRENGTH = "its strength is not measured, as its chip evens levels out"


def biquad(high, f, rate):
    w = 2 * math.pi * f / rate; a = math.sin(w) / math.sqrt(2); c = math.cos(w); n = 1 + a
    b = (1 + c) / 2 if high else (1 - c) / 2
    return b / n, (-2 if high else 2) * b / n, -2 * c / n, (1 - a) / n      # b0 = b2, b1, a1, a2


def curve(pcm, rate):
    """The power of each 20 ms of a recording: between 300 and 4000 Hz, and of that what is over 1000 Hz."""
    (h0, h1, h2, h3), (l0, l1, l2, l3), (u0, u1, u2, u3) = biquad(True, 300, rate), biquad(False, 4000, rate), biquad(True, 1000, rate)
    a = b = c = d = e = f = 0.0; n = round(rate * STEP); mid, high = [], []
    for i in range(0, len(pcm) - n + 1, n):
        s = t = 0.0
        for x in pcm[i:i + n]:
            y = h0 * x + a; a = h1 * x - h2 * y + b; b = h0 * x - h3 * y
            z = l0 * y + c; c = l1 * y - l2 * z + d; d = l0 * y - l3 * z
            v = u0 * z + e; e = u1 * z - u2 * v + f; f = u0 * z - u3 * v
            s += z * z; t += v * v
        mid.append(s / n); high.append(t / n)
    return mid, high


def db(power):
    return 10 * math.log10(max(power, 1e-9) / 32768 ** 2)


def median(v):
    s = sorted(v); n = len(s)
    return (s[(n - 1) // 2] + s[n // 2]) / 2


def alike(x, y):
    """How far two loudness curves have the same shape: 1 the same, 0 nothing in common."""
    n = len(x); mx, my = sum(x) / n, sum(y) / n
    sx = math.sqrt(sum((v - mx) ** 2 for v in x)); sy = math.sqrt(sum((v - my) ** 2 for v in y))
    return sum((p - mx) * (q - my) for p, q in zip(x, y)) / (sx * sy) if sx and sy else 0.0


def moved(pcm):
    """Whether a card's sound, once settled, moved at all (hatv2/mics.py's rule). The codec's click at the start does not count."""
    pcm = pcm[int(SETTLE * RATE):]
    return len(pcm) > 0 and max(pcm) - min(pcm) >= 4


def heard(said, said_high, pcm, began, shape_told=True):
    """What one microphone made of the prompt. said: the file's curve; began: the sample the player was started at. shape_told: no,
    for the ReSpeaker, whose chip takes the prompt away as it learns it: then the level from the player's start on."""
    mic, mic_high = curve(pcm, RATE); at, n, tail = int(began / RATE / STEP), len(said), int(TAIL / STEP)
    first, last = at - 15, min(at + 50, len(mic) - n - tail)          # the prompt starts within a second of the player
    if last < first or at < int((SETTLE + QUIET) / STEP) - 5:
        raise NotChecked(f"it gave {len(pcm) / RATE:.1f} s of sound, too little")
    shape = [math.sqrt(p) for p in said]; there = [math.sqrt(p) for p in mic]
    lag = max(range(first, last + 1), key=lambda k: alike(shape, there[k:k + n])) if shape_told else min(at, last)
    before = slice(at - int(QUIET / STEP), at - 2); span = slice(lag, lag + n + tail)
    quiet, quiet_high = max(median(mic[before]), 1.0), median(mic_high[before])     # the Jieli is down at -75 dBFS in a quiet room
    got = sum(mic[span]) - quiet * (n + tail); got_high = sum(mic_high[span]) - quiet_high * (n + tail)
    line = pcm[int(lag * STEP * RATE):int((lag + n) * STEP * RATE)]
    rise = 10 * math.log10(max(sum(mic[span]) / (n + tail), 1.0) / quiet)
    return {"level": 10 * math.log10(got / sum(said)) + NOMINAL if got > 0 else None,
            "high": 10 * math.log10(got_high / sum(said_high)) + NOMINAL if got_high > 0 else None,
            "quiet": db(quiet), "rise": rise, "match": alike(shape, there[lag:lag + n]), "lag_s": round((lag - at) * STEP, 2),
            "ceiling_pct": 100 * sum(1 for x in line if abs(x) >= CEILING) / max(1, len(line)), "curve": [round(db(p), 1) for p in mic[at - 50:]]}


def not_heard(h):
    """No more than the room, or nothing like this prompt: what to say. None: it is this prompt. Good microphones match 0.91 to 0.95."""
    if h["rise"] < 3 and h["match"] >= 0.7:      # it is the prompt: somebody spoke in the second before it
        raise NotChecked(f"the room was as loud just before the line (rise {h['rise']:.0f}, match {h['match']:.2f})")
    if h["rise"] < 3 or h["match"] < 0.4:
        return f"not heard (quiet {h['quiet']:.0f}, rise {h['rise']:.0f}, match {h['match']:.2f})"
    if h["match"] < 0.7:
        raise NotChecked(f"another voice, or the line is broken up (match {h['match']:.2f})")


def as_asked(note):
    if "NOT" in note:                   # with its gain control on, or at another gain, a level says nothing
        raise NotChecked(f"the room microphone's gain could not be set (it reads {note[2:].replace(' (NOT as asked)', '')})")


def room_says(h, note=""):
    if h["ceiling_pct"] > 1:            # a weak speaker would read as strong as a good one
        raise NotChecked(f"too loud for the room microphone ({h['ceiling_pct']:.1f} % at the ceiling)")
    if no := not_heard(h):
        return no + note
    as_asked(note); high = "?" if h["high"] is None else f"{h['high']:.1f}"
    return f"{h['level']:.1f} (quiet {h['quiet']:.0f}, match {h['match']:.2f}, over 1 kHz {high}, at the ceiling {h['ceiling_pct']:.1f} %){note}"


def voice_says(h, card):
    if card == LITE:                    # by its rise alone: its match was 0.30 to 0.88 on good lamps, its rise 5 dB and more
        said = "heard" if h["rise"] >= 5 else "not heard"
        return f"{said} (rise {h['rise']:.0f} dB; {NO_STRENGTH})"
    return not_heard(h) or f"heard (rise {h['rise']:.0f} dB, match {h['match']:.2f}; {NO_STRENGTH})"


class Ear:
    """One microphone, into memory only."""

    def __init__(self, name, card):
        self.name, self.card, self.pcm, self.gone, self.hushed = name, card, bytearray(), None, False
        self.p = subprocess.Popen(["arecord", "-q", "-D", f"plughw:CARD={card},DEV=0", "-f", "S16_LE", "-c", "1", "-r", str(RATE), "-t", "raw"],
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.t = threading.Thread(target=self._read, daemon=True); self.t.start()

    def _read(self):
        while chunk := os.read(self.p.stdout.fileno(), 65536):
            if not self.hushed:
                self.pcm += chunk

    def samples(self):
        return len(self.pcm) // 2

    def end(self):
        self.gone = self.p.poll()
        if self.gone is None:
            self.p.terminate()

    def hush(self):
        """The slide is closed: no more, and nothing kept."""
        self.hushed = True; self.p.terminate(); self.pcm.clear()

    def sound(self):
        """What it gave until end(), or why there is nothing."""
        try:
            self.p.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.p.kill(); self.p.wait(timeout=2)
        self.t.join(timeout=2)
        why = (self.p.stderr.read().decode(errors="replace").strip().splitlines() or ["arecord stopped by itself"])[-1][-120:]
        if self.gone is not None:
            if "No such" in why:        # no such card, or a USB one that went away
                raise Dead(f"{self.name} is not there (card {self.card}: {why.rsplit(': ', 1)[-1]})")
            raise NotChecked(f"{self.name} is busy" if "busy" in why else f"{self.name}: {why}")
        pcm = array.array("h", bytes(self.pcm[:len(self.pcm) // 2 * 2]))
        if not pcm:
            raise Dead(f"{self.name} gives no sound at all")
        if len(pcm) > 3 * RATE and not moved(pcm):
            raise Dead(f"{self.name} gives a flat line")
        return pcm


class RoomGain:
    """The room microphone's own setting for the measurement, and back. Only HAT v1's C-Media card needs one. What was there is kept in a
    file too until it is back: a measurement that was killed is put right by the next one, or by "measure.py back"."""
    CONTROLS = "Mic Capture Volume", "Auto Gain Control"

    def __init__(self, room):
        self.mine, self.was, self.note = room == CMEDIA, None, ""

    def set(self, what):
        if not self.mine:
            return
        self.was = self.kept() or [self._get(c) for c in self.CONTROLS]
        with open(GAIN_WAS, "w") as f:
            json.dump(self.was, f)
        want = [str(CMEDIA_GAIN[what]), "off"]; self._set(want); got = [self._get(c) for c in self.CONTROLS]
        self.note = f", gain {got[0]}, gain control {got[1]}" + ("" if got == want else " (NOT as asked)")

    @staticmethod
    def kept():
        try:
            with open(GAIN_WAS) as f:
                return json.load(f)
        except (OSError, ValueError):
            return None

    @staticmethod
    def _get(name):
        r = subprocess.run(["amixer", "-c", CMEDIA, "cget", f"name={name}"], capture_output=True, text=True, timeout=3)
        got = [l.split("values=", 1)[1].strip() for l in r.stdout.splitlines() if ": values=" in l]
        return got[-1] if got else "?"

    def _set(self, to):
        for name, v in zip(self.CONTROLS, to):
            if v != "?":
                subprocess.run(["amixer", "-q", "-c", CMEDIA, "cset", f"name={name}", v], capture_output=True, timeout=3)

    def back(self):
        """Also at the program's exit (atexit), for a stop that came in the middle of this."""
        if not self.was:
            return
        try:
            self._set(self.was)
            if [self._get(c) for c in self.CONTROLS] == self.was:
                os.remove(GAIN_WAS)
            else:
                print(f"measure: the room microphone's setting was NOT put back to {self.was}", flush=True)
        except (OSError, subprocess.SubprocessError) as why:
            print(f"measure: the room microphone's setting, {self.was}: {why}", flush=True)
        self.was = None


def listen(mics, what, work):
    """The microphones on, [(name, card)], the room's first, while work(ears, watch) goes on. The ears, ended, and what is to be said of
    the room microphone's gain. NotChecked when the slide was not open all along."""
    ears = {}; gain = RoomGain(mics[0][1]); atexit.register(gain.back)
    watch = Watch(lambda: [e.hush() for e in list(ears.values())])
    try:
        gain.set(what)
        for name, card in mics:
            watch.still(); ears[card] = Ear(name, card)
        work(ears, watch)
    finally:
        watch.over.set()
        for e in ears.values():
            e.end()
        gain.back()
    watch.end()
    return ears, gain.note


def rounded(h, *keys):
    return {k: round(v, 2) if isinstance(v, float) else v for k, v in h.items() if not keys or k in keys}


def sound(path, room, voice):
    name = os.path.basename(path)[:-4]; said = []; went = []
    try:
        if os.path.exists(SAID):
            os.remove(SAID)
        slide_open()
        with open(path, "rb") as f:
            sha = hashlib.sha256(f.read()).hexdigest()[:12]
        with wave.open(path) as w:
            rate, file = w.getframerate(), array.array("h", w.readframes(w.getnframes()))

        def say(ears, watch):
            said.extend(curve(file, rate))                    # worked out while the cards settle
            end = time.monotonic() + 2.0 + SETTLE + QUIET     # both cards have given 3 s, or one will not
            while time.monotonic() < end and any(e.p.poll() is None and e.samples() < (SETTLE + QUIET) * RATE for e in ears.values()):
                watch.still(); time.sleep(0.02)
            watch.still(); began = {c: e.samples() for c, e in ears.items()}
            p = subprocess.run(["bash", "-c", PLAY, "-", SAID, SPEAKER, path], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            why = (p.stderr.strip().splitlines() or ["no reason given"])[-1][-120:]
            if p.returncode and os.path.exists(SAID):
                raise NotChecked(f"the speaker stopped in the middle: {why}")
            if p.returncode:
                raise NotChecked("the speaker is busy") if "busy" in why else Dead(f"the speaker does not open: {why}")
            went.append(began); time.sleep(TAIL + 0.3)
        ears, note = listen([("the room microphone", room), ("the voice microphone", voice)], "sound", say)
    except (NotChecked, OSError, EOFError, wave.Error, subprocess.SubprocessError) as why:
        out(SPEAKER_DB=f"not checked: {why}", MIC_VOICE="not checked: " + str(why).removeprefix("dead: "))
        return 0 if os.path.exists(SAID) else 1
    kept = {}
    for key, card in (("SPEAKER_DB", room), ("MIC_VOICE", voice)):
        try:
            h = heard(*said, ears[card].sound(), went[0][card], shape_told=card != LITE)
            kept[key] = {"card": card, **({**rounded(h), **({"gain": note[2:]} if note else {})} if card == room else rounded(h, "rise", "match", "quiet", "lag_s", "curve"))}
            out(**{key: room_says(h, note) if card == room else voice_says(h, card)})
        except (NotChecked, subprocess.SubprocessError) as why:
            out(**{key: f"not checked: {why}"})
    out(SOUND=f"{name} {sha}, {db(sum(v * v for v in file) / len(file)):.1f} dBFS")
    keep(what="sound", prompt=name, sha=sha, said=[round(db(p), 1) for p in said[0]], **kept)
    return 0


def arm(seconds, room):
    """The levels of each 100 ms while the arm moves. The loud quarter is the moves, the quiet tenth the holds and the rests."""
    def wait(ears, watch):
        end = time.monotonic() + seconds
        while time.monotonic() < end and all(e.p.poll() is None for e in ears.values()):
            watch.still(); time.sleep(0.2)
    try:
        slide_open()
        ears, note = listen([("the room microphone", room)], "arm", wait)
        mid = curve(ears[room].sound(), RATE)[0][int(SETTLE / STEP):]
        lv = sorted(db(sum(mid[i:i + 5]) / 5) for i in range(0, len(mid) - 4, 5))
        if len(lv) < 100:
            raise NotChecked("under 10 s of sound")
        as_asked(note)
    except (NotChecked, OSError, subprocess.SubprocessError) as why:
        out(MIC_ROOM_DB=f"not checked: {why}")
        return 0
    q = {p: round(lv[int(p / 100 * (len(lv) - 1))], 1) for p in (5, 10, 25, 50, 75, 90, 95)}
    out(MIC_ROOM_DB=f"{q[75]} (still {q[10]}, {len(lv) / 10:.0f} s of the arm stress{note})")
    keep(what="arm", MIC_ROOM_DB=q)
    return 0


# --- the ring --------------------------------------------------------------------------------------------------------------------

RING_DEV, LEDS = os.environ.get("RING_DEV", "/dev/spidev3.0"), 32
# One unit of light is one LED at full white. A HAT v2 whose lit ring breaks its USB (lamp-4b27) lost no picture at 0.7 units and
# half of them at 1.6, and no hub in 15 min at 3.2: nothing here is over 1 unit, a quarter of what the lamp shows at its brightest.
# The camera's exposure in ms (whole half waves of 50 Hz light) and the ring's level of 255, darkest first. A white lamp needs little,
# a charcoal one much; the numbers are given as if each lamp had been looked at with 20 ms and level 24.
LADDER, START = ((10, 6), (10, 24), (20, 24), (50, 24), (100, 24)), 2
COLOURS = (("R", (1, 0, 0)), ("G", (0, 1, 0)), ("B", (0, 0, 1)))
W, H, FPS, NX, NY = 320, 240, 30, 8, 6      # the picture, looked at in 8 by 6 cells of 40 pixels
OWN = [y * NX + x for y in (3, 4, 5) for x in (2, 3, 4, 5)]     # a v2 arm folded: the flat front of the lamp's own base, and its shoulder
WAIT = 0.3                                  # from a change of the ring to a picture that shows only the new light (s), and the exposure twice
GAMMA = 2.2                                 # the camera's own curve, a guess: where the half steps do not read half, nothing is told
WAKING = "pai-waking", "lamp-waking"        # lampOS's waking face: each start of the voice starts it, a stop of the voice leaves it on
IDS = {"camera": "01da:5875", "hub": "1a86:8091", "servo board": "1a86:55d3"}


def usb():
    """Where each of the head's and the HAT's USB devices is now: a drop gives it another number."""
    now = {}
    for d in glob.glob(f"{SYS}/bus/usb/devices/*"):
        try:
            i = ":".join(open(f"{d}/{n}").read().strip() for n in ("idVendor", "idProduct"))
            for name, want in IDS.items():
                if i == want:
                    now[name] = f"{os.path.basename(d)} #{open(d + '/devnum').read().strip()} {open(d + '/speed').read().strip()} Mb/s"
        except OSError:
            pass
    return now


class Ring:
    """The ring's 32 pixels, in lampOS's own frame and under its lock (servo-stress.py, RingCycle)."""
    BYTE = [bytes(0xFC if v & (0x80 >> i) else 0xC0 for i in range(8)) for v in range(256)]

    def __init__(self):
        try:
            self.fd = os.open(RING_DEV, os.O_RDWR)
        except OSError as e:
            raise NotChecked(f"{RING_DEV}: {e.strerror}")
        try:
            fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.ioctl(self.fd, 0x40016b01, struct.pack("B", 0)); fcntl.ioctl(self.fd, 0x40016b03, struct.pack("B", 8))
            fcntl.ioctl(self.fd, 0x40046b04, struct.pack("I", 6_400_000))
        except OSError as e:
            os.close(self.fd)
            raise NotChecked("another program holds the ring" if isinstance(e, BlockingIOError) else f"{RING_DEV}: {e.strerror}")

    def show(self, leds):
        os.write(self.fd, bytes(10) + b"".join(self.BYTE[g] + self.BYTE[r] + self.BYTE[b] for r, g, b in leds) + bytes(250))

    def close(self):
        try:
            self.show([(0, 0, 0)] * LEDS); time.sleep(0.01); self.show([(0, 0, 0)] * LEDS)
        finally:
            os.close(self.fd)


class Camera:
    """The head's camera, small and uncompressed (each picture whole or not there at all), its exposure held by hand. Opened once: some
    refuse to open again for minutes after a close (lampOS #763)."""

    def __init__(self):
        node = [f"/dev/{os.path.basename(v)}" for v in sorted(glob.glob(f"{SYS}/class/video4linux/video*"))
                if open(v + "/index").read().strip() == "0" and
                open(os.path.realpath(v + "/device") + "/../idVendor").read().strip() == IDS["camera"][:4]]
        if not node:
            raise NotChecked("no camera")
        self.dev, self.frames, self.count, self.changed = node[0], collections.deque(maxlen=16), 0, threading.Condition()
        self.p, self.names = None, []
        has = self._ctl("--list-ctrls").stdout
        self.names = [n for n in ("auto_exposure", "exposure_dynamic_framerate", "white_balance_automatic", "white_balance_temperature_auto",
                                  "exposure_time_absolute", "gain") if f" {n} " in has]
        self.was = self._now()
        try:
            self.set(auto_exposure=1, exposure_dynamic_framerate=1, white_balance_automatic=0, white_balance_temperature_auto=0)
            self._ctl(f"--set-fmt-video=width={W},height={H},pixelformat=YUYV")
            self._ctl(f"--set-parm={FPS}")  # apart from the stream: v4l2-ctl says "Frame rate set to ..." on stdout, among the pictures
            form = self._ctl("--get-fmt-video").stdout
            if f"{W}/{H}" not in form or "'YUYV'" not in form or str(W * H * 2) not in form:
                raise NotChecked("the camera is busy, or has no plain 320x240 picture")
            self.p = subprocess.Popen(["stdbuf", "-o0", "v4l2-ctl", "-d", self.dev, "--stream-mmap=4", "--stream-to=-"],
                                      stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            threading.Thread(target=self._read, daemon=True).start()
            self.look(time.monotonic(), 1, 8.0)
        except BaseException:
            self.close()
            raise

    def _ctl(self, *a):
        return subprocess.run(["v4l2-ctl", "-d", self.dev, *a], capture_output=True, text=True, timeout=10)

    def _now(self):
        said = self._ctl("-C", ",".join(self.names)).stdout.splitlines() if self.names else []
        return {k: v.split()[0] for k, _, v in (l.partition(": ") for l in said) if v.split()}

    def set(self, **kv):
        for k, v in kv.items():             # one by one: the exposure is refused while the automatic is on
            if k in self.was:
                self._ctl("-c", f"{k}={v}")

    def _read(self):
        size, f = W * H * 2, self.p.stdout
        while len(d := f.read(size)) == size:
            with self.changed:
                self.frames.append((time.monotonic(), d)); self.count += 1; self.changed.notify_all()

    def look(self, after, n=2, wait=3.0):
        """The mean (Y, U, V) of each cell over the first n pictures that came after `after`."""
        end = max(after, time.monotonic()) + wait
        with self.changed:
            while len(got := [d for t, d in self.frames if t >= after][:n]) < n:
                if time.monotonic() >= end or self.p.poll() is not None:
                    raise NotChecked("the camera gives no picture")
                self.changed.wait(timeout=0.2)
        return [[sum(c[k] for c in col) / n for k in range(3)] for col in zip(*map(cells, got))]

    def hide(self):
        """The slide is closed: no more pictures, and none kept."""
        if self.p:
            self.p.terminate()
        with self.changed:
            self.frames.clear()

    def close(self):
        """The stream ended and every setting back. Which ones are not."""
        if self.p:
            self.p.terminate()
            try:
                self.p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.p.kill()
        for k in sorted(self.was, key=lambda k: k in ("auto_exposure", "white_balance_automatic", "white_balance_temperature_auto")):
            self._ctl("-c", f"{k}={self.was[k]}")       # the automatics last
        now = self._now()
        return [k for k in self.was if now.get(k) != self.was[k] and k != "exposure_time_absolute"]


def cells(d):
    """A YUYV picture's 48 cells, row by row: the mean Y, U and V of each."""
    cw, ch, o = W // NX, H // NY, []
    for y in range(NY):
        sums = [[0, 0, 0] for _ in range(NX)]
        for r in range(y * ch, (y + 1) * ch):
            line = d[r * W * 2:(r + 1) * W * 2]
            for x in range(NX):
                s = line[x * cw * 2:(x + 1) * cw * 2]; c = sums[x]
                c[0] += sum(s[0::2]); c[1] += sum(s[1::4]); c[2] += sum(s[3::4])
        n = cw * ch; o += [(a / n, b / (n / 2), c / (n / 2)) for a, b, c in sums]
    return o


def rgb(c):
    y, u, v = c; u -= 128; v -= 128
    return [y + 1.402 * v, y - 0.344 * u - 0.714 * v, y + 1.772 * u]


def lin(v):
    """A picture's value as light: twice the light, twice the number."""
    return max(0.0, v / 255) ** GAMMA


def light(look):
    """The light on the lamp's own base and shoulder in one look: R, G, B."""
    v = [rgb(look[i]) for i in OWN]
    return [sum(lin(c[k]) for c in v) / len(v) for k in range(3)]


def dark_leds(gained, noise):
    """The LEDs that give no light, from the light gained with each one lit. None: too little light to tell one LED."""
    top = sorted(gained)[-2]                # the second brightest: one flash in the room does not set the scale
    if top < 8 * noise:
        return None
    return [i for i, v in enumerate(gained) if v < 0.3 * top]


def spans(v):
    o = []
    for i in v:
        if o and o[-1][1] == i - 1: o[-1][1] = i
        else: o.append([i, i])
    return ",".join(str(a) if a == b else f"{a}-{b}" for a, b in o)


def which_arm():
    """v1 or v2 as factory-run.sh wrote it down after the calibration, or nothing."""
    try:
        with open(os.path.join(os.path.dirname(KEPT), "factory.env")) as f:
            return ([l[4:6] for l in f if l.startswith("ARM=v")] or [""])[-1]
    except OSError:
        return ""


def ring(arm=""):
    led = cam = watch = None; before = usb(); left = []; kept = {}
    black = [(0, 0, 0)] * LEDS
    try:
        arm = arm or which_arm()
        if arm != "v2":
            raise NotChecked("a v1 arm's folded camera looks into the room" if arm == "v1" else "the record does not say which arm: ring v2, on a v2 arm")
        slide_open()
        for u in WAKING:
            if subprocess.run(["systemctl", "is-active", "-q", u]).returncode == 0:
                subprocess.run(["systemctl", "stop", u], timeout=20)
                out(RING_STOPPED=f"{u}: it held the ring, and comes back with the next start of the voice")
        led = Ring(); led.show(black)
        watch = Watch(lambda: cam and cam.hide())
        cam = Camera()

        def look(leds, n=2):
            watch.still(); led.show(leds)
            return cam.look(time.monotonic() + WAIT + 2 * ms / 1000, n)
        whole = lambda c, v: [tuple(v * k for k in c)] * LEDS
        alone = lambda i: [(255 * level // 24,) * 3 if k == i else (0, 0, 0) for k in range(LEDS)]
        at, way = START, 0
        while True:                         # until the lamp's own base is neither black nor burnt out
            ms, level = LADDER[at]; cam.set(exposure_time_absolute=ms * 10); time.sleep(0.4)
            dark, green = look(black, 4), look(whole((0, 1, 0), level))
            top, low = max(max(rgb(green[i])) for i in OWN), max(max(rgb(dark[i])) for i in OWN)
            step = -1 if top > 225 else 1 if top - low < 40 and top < 120 else 0
            if not step or step == -way or not 0 <= at + step < len(LADDER):
                break
            at += step; way = step
        if low > 200:
            raise NotChecked(f"too much light in the room (with the ring dark the lamp's own base reads {low:.0f} of 255)")
        per = 1000 * 20 / ms * 24 / level   # to 20 ms and level 24, in thousandths of the brightest a picture can be
        darks, seen = [look(black, 6)], []
        for _ in range(2):                  # each colour twice, whole and half, a dark picture before and after
            seen.append({n: (look(whole(c, level)), look(whole(c, level // 2))) for n, c in COLOURS}); darks.append(look(black, 6))
        one, dw = [], [sum(light(darks[-1]))]
        for i in range(LEDS):
            one.append(sum(light(look(alone(i)))))
            if i % 8 == 7:
                dw.append(sum(light(look(black, 4))))
        d = [light(l) for l in darks]
        # {colour: [the light gained the first time, and the second]}, of the whole step and of the half one
        full, half = ({n: [per * (light(s[n][w])[i] - (d[t][i] + d[t + 1][i]) / 2) for t, s in enumerate(seen)] for i, (n, _) in enumerate(COLOURS)}
                      for w in (0, 1))
        # each LED against the dark pictures before and after its eight
        gained = [per * (v - dw[i // 8] - (dw[i // 8 + 1] - dw[i // 8]) * (i % 8 + 1) / 9) for i, v in enumerate(one)]
        jump = per * max(abs(p - q) for p, q in zip(dw, dw[1:])); room = per * max(abs(sum(p) - sum(q)) for p, q in zip(d, d[1:]))
        mean = {n: sum(v) / 2 for n, v in full.items()}; brightest = max(mean, key=mean.get); most = mean[brightest]
        least = 0.001 * per                 # a value of 11 of 255 in a black picture
        kept = {"ms": ms, "level": level, "dark": [[round(per * v, 2) for v in l] for l in d], "full": full, "half": half,
                "leds": [round(v, 2) for v in gained], "cells": {
            n: [[round(x) for x in rgb(c)] for c in l] for n, l in (("dark", darks[0]), *((n, seen[0][n][0]) for n, _ in COLOURS))}}
        if room > max(0.2 * most, 2 * least):
            raise NotChecked("the light in the room changed")
        if most < 2 * least and low <= 12:  # nothing gained at all: only a camera that sees the room says that the ring is dark
            raise NotChecked("the camera sees neither the ring nor the room")
        said = {}
        for name, f in mean.items():
            a, b = full[name]; h = sum(half[name]) / 2
            if f < least:
                said[name] = "none, and the others are bright" if most > 100 * least else "none" if most < 2 * least else \
                    "not checked: too dark for the camera on a lamp of this colour"
            elif abs(a - b) > 0.1 * max(a, b):
                said[name] = f"not checked: two looks at it differ ({a:.4g} and {b:.4g})"
            elif not 0.45 <= h / f <= 0.55:
                said[name] = f"not checked: the camera's curve (half the light reads {h / f:.2f} of the whole)"
            else:
                said[name] = f"{f:.4g} (half as bright {h:.4g})"
        said = {"RING_" + n: v for n, v in said.items()}; why = said["RING_" + brightest]
        if why.startswith("not checked"):   # then no other light of this look can be told either
            said.update(RING_W=why, RING_LEDS=why)
        else:
            gone = list(range(LEDS)) if most < 2 * least else dark_leds(gained, max(jump / 2, least / 50))
            if gone and most >= 2 * least:  # each suspect once more, with a dark picture of its own before and after: dark twice, or not dark
                top = sorted(gained)[-2]
                for i in list(gone):
                    p, v, q = (sum(light(look(*l))) for l in ((black, 4), (alone(i),), (black, 4)))
                    if per * abs(p - q) > 0.15 * top:
                        gone = None; jump = per * abs(p - q); break
                    if per * (v - (p + q) / 2) >= 0.3 * top:
                        gone.remove(i); gained[i] = per * (v - (p + q) / 2)
            said["RING_W"] = f"{sum(gained) / LEDS:.4g} (one LED at a time in white, the mean of {LEDS})"
            if gone is None:
                said["RING_LEDS"] = "not checked: " + ("the light in the room changed" if jump > 2 * least else "too little light to tell one LED")
            else:
                good = [v for i, v in enumerate(gained) if i not in gone]
                said["RING_LEDS"] = (f"{len(good)} of {LEDS} lit" + (f", dark: {spans(gone)}" if gone else "") +
                                     (f", weakest {min(good) / median(good):.2f} of the middle one" if good else ""))
        watch.end()
        out(**said, RING_LOOK=f"measured at {ms} ms and level {level}, {cam.count} pictures {W}x{H}")
    except (NotChecked, OSError, ValueError, subprocess.SubprocessError) as why:
        kept = {}
        if watch and watch.why:
            why = watch.why
        for k in ("RING_R", "RING_G", "RING_B", "RING_W", "RING_LEDS", "RING_LOOK"):
            out(**{k: f"not checked: {why}"})
    finally:
        if watch: watch.over.set()
        try:
            if led: led.close()
        except OSError as e:
            left.append(f"the ring was not switched off ({e.strerror})")
        try:
            if cam: left += [f"the camera's {k} was not put back" for k in cam.close()]
        except (OSError, subprocess.SubprocessError) as e:
            left.append(f"the camera's settings were not put back ({e})")
    after = usb()
    for _ in range(20):                     # a hub that dropped is given 10 s
        if set(after) >= set(before): break
        time.sleep(0.5); after = usb()
    moved = [f"{k} {before[k]} to {after.get(k, 'GONE')}" for k in before if after.get(k) != before[k]]
    out(RING_USB="DROPPED while the ring was lit and the camera streamed: " + "; ".join(moved) if moved else "as before")
    if left:
        out(RING_LEFT="; ".join(left))
    keep(what="ring", usb=after, **kept)
    return 0


def main(a):
    def stop(*_):
        for n in (signal.SIGTERM, signal.SIGINT):      # what is put back after this is not cut by a second one
            signal.signal(n, signal.SIG_IGN)
        raise NotChecked("stopped")
    for s in (signal.SIGTERM, signal.SIGINT):
        signal.signal(s, stop)
    try:
        if len(a) == 4 and a[0] == "sound":
            return sound(*a[1:])
        if len(a) == 3 and a[0] == "arm":
            return arm(float(a[1]), a[2])
        if a in (["ring"], ["ring", "v1"], ["ring", "v2"]):
            return ring(*a[1:])
        if a == ["back"]:
            gain = RoomGain(CMEDIA); gain.was = gain.kept(); gain.back()
            return 0
    except NotChecked as why:               # a stop between two steps
        print(f"measure: {why}", flush=True)
        return 0 if a[0] != "sound" or os.path.exists(SAID) else 1
    print("usage: measure.py sound PROMPT.wav ROOM VOICE | arm SECONDS ROOM | ring [v2] | back", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
