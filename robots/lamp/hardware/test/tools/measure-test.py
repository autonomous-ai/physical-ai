#!/usr/bin/env python3
# Host test for measure.py and what factory-run.sh makes of it, with stand-ins: no lamp, no sound, no light, nothing recorded.
#   - the arithmetic, on made-up recordings of a made-up prompt: a weak speaker reads weaker by as much; a deaf microphone, a silent
#     speaker, a broken line, another lamp's line, a recording at its ceiling, a flat line;
#   - the program, with a stand-in arecord, aplay, amixer and lamp-guard.sh: busy and missing cards, the privacy slide closed before,
#     during and after, HAT v1's microphone setting put back, also on a stop at any moment;
#   - factory-run.sh's own lines: the prompt is said once whatever measure.py does (missing, crashed, hanging, killed), no arecord is
#     left, the arm's listener ends with the stress, what is said beside the PASS, the room microphone's gain;
#   - the ring, on a made-up head and through a stand-in v4l2-ctl, which prints a line of its own among the pictures when asked to.
#   python3 measure-test.py        (about 3 min)
import array, collections, importlib.util, json, math, os, random, shutil, signal, subprocess, sys, tempfile, time, wave

HERE = os.path.dirname(os.path.abspath(__file__)); ok = True


def load():
    spec = importlib.util.spec_from_file_location("measure", os.path.join(HERE, "measure.py"))
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m


def check(name, good, got=""):
    global ok
    ok &= bool(good); print(f"{'ok  ' if good else 'FAIL'} {name}{'' if good else f': {got}'}", flush=True)


sys.dont_write_bytecode = True
m = load(); rng = random.Random(3); R = m.RATE
WORDS = [(0.00, 0.30, 1.0), (0.36, 0.22, 0.6), (0.66, 0.34, 0.9), (1.30, 0.20, 0.7), (1.56, 0.40, 1.0), (2.05, 0.15, 0.5)]    # start, length, loudness
OTHER = [(0.00, 0.10, 0.6), (0.24, 0.14, 1.0), (0.55, 0.12, 0.8), (0.95, 0.40, 1.0), (1.42, 0.12, 0.6), (1.95, 0.40, 0.9)]


def prompt(rate, words=WORDS, seconds=2.4):
    """Something with a prompt's loudness curve: 600 Hz and 1500 Hz words with gaps, about -20 dBFS."""
    o = []
    for i in range(int(rate * seconds)):
        t = i / rate; e = sum(g * math.sin(math.pi * (t - a) / n) for a, n, g in words if a <= t < a + n)
        o.append(int(9000 * e * (0.8 * math.sin(2 * math.pi * 600 * t) + 0.3 * math.sin(2 * math.pi * 1500 * t))))
    return array.array("h", o)


FILE = prompt(24000); SAID = m.curve(FILE, 24000); HEARD = prompt(R)
BROKEN = array.array("h", (0 if i % 6400 < 3200 else v for i, v in enumerate(HEARD)))      # a bad contact: 0.2 s of every 0.4 gone


def recording(gain_db, floor_db=-60, at=0.2, line=HEARD, other=None, before=None):
    """3.1 s of room, then the line gain_db louder than its file; other: (its sound, s later, dB) from a neighbour;
    before: how loud somebody speaks in the second before the line."""
    start = int(3.1 * R); n = start + int(1.2 * R) + len(HEARD); k = 32768 * 10 ** (floor_db / 20)
    o = [rng.gauss(0, k) for _ in range(n)]; o[700] = 32767.0
    for pcm, off, g in ((line, at, gain_db), *([(other[0], at + other[1], other[2])] if other else [])):
        g = 10 ** (g / 20); b = start + int(off * R)
        for i, v in enumerate(pcm[:n - b]):
            o[b + i] += v * g
    if before is not None:
        for i, v in enumerate(prompt(R, [(0, 1.1, 1.0)], 1.1)): o[start - int(1.1 * R) + i] += v * 10 ** (before / 20)
    return array.array("h", (max(-32768, min(32767, round(v))) for v in o)), start


def told(f, *a):
    try:
        return f(*a)
    except m.NotChecked as why:
        return f"not checked: {why}"


def level(*a, **k):
    pcm, start = recording(*a, **k); h = m.heard(*SAID, pcm, start); return h, told(m.room_says, h)


# --- the arithmetic
good, _ = level(3); base = good["level"]
check("a prompt 3 dB louder than its file reads -17", abs(base + 17) < 0.5, base)
for by in (-10, -19, -30):
    h, _ = level(3 + by); check(f"   a speaker {-by} dB weak reads {-by} dB lower", abs(h["level"] - base - by) < 0.7, h["level"] - base)
h, _ = level(3, floor_db=-35); check("   the same in a loud room", abs(h["level"] - base) < 0.7, h["level"])
check("nothing said: not heard", level(-99)[1].startswith("not heard"), level(-99)[1])
check("nothing said, a neighbour says the same line 1.5 s later: not heard", level(-99, other=(HEARD, 1.5, -5))[1].startswith("not heard"))
s = [level(-99, other=(prompt(R, OTHER), off / 10, -5))[1] for off in range(-8, 9, 2)]
check("nothing said, another lamp says another line, at nine moments: never a number", all(v.startswith("not ") for v in s), s)
h, s = level(3, line=BROKEN); check("a line that cuts in and out: not checked", s.startswith("not checked: another voice, or the line is broken up (match 0."), s)
check("a room louder than the prompt: not heard", level(-25, floor_db=-30)[1].startswith("not heard"))
h, s = level(24); check("too loud for the microphone: not checked, with how much", s.startswith("not checked: too loud for the room microphone (") and s.endswith("% at the ceiling)"), s)
h, s = level(8); check("   not yet at half its ceiling", s.startswith("-1"), s)
h, s = level(3, before=1); check("somebody spoke just before the line: not checked, as it was heard", h["rise"] < 3 and s.startswith("not checked: the room was as loud just before the line (rise "), (h["rise"], s))
lite = lambda dB: m.voice_says({"rise": dB, "match": 0.3, "quiet": -60}, "Lite")
check("the ReSpeaker goes by its rise alone, 5 dB", lite(5.1).startswith("heard (rise 5 dB; its strength is not measured") and lite(4.9).startswith("not heard"), lite(5.1))

# --- the program, with stand-ins
BIN = {
 "arecord": '''import os, signal, sys, time
D = os.environ["STAND"]; card = [a for a in sys.argv if a.startswith("plughw:")][0].split("CARD=")[1].split(",")[0]
log = lambda s: open(D + "/log", "a").write(s + "\\n"); log(f"arecord {card}")
if os.path.exists(f"{D}/busy-{card}"): sys.exit("arecord: main:852: audio open error: Device or resource busy")
if os.path.exists(f"{D}/gone-{card}"): sys.exit("ALSA lib pcm_hw.c:1829: Invalid value for card\\narecord: main:852: audio open error: No such file or directory")
def end(*_): log(f"arecord {card} ends"); os._exit(1)
signal.signal(signal.SIGTERM, end); w = sys.stdout.buffer
flat = os.path.exists(f"{D}/flat-{card}"); send = lambda f: (w.write(bytes(os.path.getsize(f)) if flat else open(f, "rb").read()), w.flush())
send(f"{D}/room.raw"); sent = False
while True:
    if not sent and os.path.exists(D + "/play"): send(f"{D}/{card}.raw"); sent = True
    time.sleep(0.01)
    if sent: w.write(bytes(320)); w.flush()''',
 "aplay": '''import os, sys, time
D = os.environ["STAND"]; has = lambda n: os.path.exists(D + "/" + n); log = lambda s: open(D + "/log", "a").write(s + "\\n")
if has("busy-speaker"): sys.exit("aplay: main:852: audio open error: Device or resource busy")
if has("no-speaker"): sys.exit("aplay: main:852: audio open error: No such file or directory")
log("said"); open(D + "/play", "w").close(); slide = lambda s: open(D + "/slide", "w").write(s)
if has("breaks") and not has("broke"): open(D + "/broke", "w").close(); time.sleep(float(open(D + "/breaks").read())); sys.exit("aplay: pcm_write:2146: write error: No such device")
if has("closes-during"): slide("closed"); time.sleep(2.5); slide("open")
time.sleep(1 if has("slow") else 0.1); log("said to its end")
if has("closes-after"): slide("closed")''',
 "amixer": '''import json, os, sys, time
D = os.environ["STAND"]; f = D + "/mixer"; v = json.load(open(f)); a = sys.argv; name = (a[-1] if "cget" in a else a[-2]).split("=", 1)[-1]
if os.path.exists(D + "/slow-mixer"): time.sleep(0.12)
if os.path.exists(D + "/hang-mixer"): time.sleep(120)
if "sget" in a: print("  Front Left: Playback 6 [24%] [-28.00dB] [on]")
elif name not in v: sys.exit("amixer: Cannot find the given element from control")
elif "cset" in a:
    if not os.path.exists(D + "/stuck-mixer"): v[name] = a[-1]; open(f + ".new", "w").write(json.dumps(v)); os.replace(f + ".new", f)
else: print(f"numid=8,iface=MIXER,name='{name}'\\n  ; type=INTEGER,access=rw---R--,values=1,min=0,max=35,step=0\\n  : values={v[name]}")''',
 "systemctl": '''import os, sys
f = os.environ["STAND"] + "/waking"
if sys.argv[1] == "is-active": sys.exit(0 if os.path.exists(f) and open(f).read() == sys.argv[-1] else 3)
os.remove(f)''',
}
if not shutil.which("timeout"):        # as coreutils' own: its own process group, the signal to the child and the group, KILL after -k more
    BIN["timeout"] = '''import os, signal, subprocess, sys
k, t = float(sys.argv[2]), float(sys.argv[3]); os.setpgid(0, 0); p = subprocess.Popen(sys.argv[4:]); left = []
def end(sig, _=None):
    signal.signal(signal.SIGTERM, signal.SIG_IGN); os.kill(p.pid, signal.SIGTERM); os.killpg(0, signal.SIGTERM); left.append(sig)
    try: p.wait(k)
    except subprocess.TimeoutExpired: os.killpg(0, signal.SIGKILL)
signal.signal(signal.SIGTERM, end)
try: p.wait(t)
except subprocess.TimeoutExpired: end(0)
sys.exit(124 if 0 in left else p.returncode if p.returncode >= 0 else 128 - p.returncode)'''
if not subprocess.run(["date", "+%3N"], capture_output=True, text=True).stdout.strip().isdigit():        # macOS's own has no milliseconds
    BIN["date"] = '''import os, sys, time
print(time.time_ns() // 10 ** 6) if sys.argv[1:] == ["+%s%3N"] else os.execv("/bin/date", ["date"] + sys.argv[1:])'''
top = tempfile.mkdtemp(); bin_ = os.path.join(top, "bin"); os.mkdir(bin_)


def stand_in(name, code):
    with open(os.path.join(bin_, name), "w") as f: f.write(f"#!{sys.executable}\n{code}\n")
    os.chmod(os.path.join(bin_, name), 0o755)


for n, code in BIN.items(): stand_in(n, code)
os.environ["PATH"] = bin_ + ":" + os.environ["PATH"]; os.environ["STAND"] = top       # for what is called in here
kit = os.path.join(top, "kit"); os.mkdir(kit); shutil.copy(os.path.join(HERE, "measure.py"), kit)
with open(os.path.join(kit, "lamp-guard.sh"), "w") as f: f.write('echo "SLIDE|$(cat "$STAND/slide")"\n')
wav = os.path.join(top, "factory_x.wav")
with wave.open(wav, "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(24000); w.writeframes(FILE.tobytes())
pcm, start = recording(3); deaf = recording(-99)[0]; V1MIX = {"Mic Capture Volume": "4", "Auto Gain Control": "on"}


def lamp(slide="open", files=(), room=pcm, voice=pcm, mixer=V1MIX):
    """A made-up lamp's folder, which is /var/lib/lamp-test too, and what its programs are given."""
    d = tempfile.mkdtemp(dir=top); os.mkdir(d + "/prompts"); shutil.copy(wav, d + "/prompts/p.wav")
    for n, v in (("slide", slide), ("mixer", json.dumps(mixer)), ("log", ""), *((f, "") for f in files)):
        with open(os.path.join(d, n), "w") as f: f.write(v)
    for n, v in (("room", pcm[:start]), ("device_cmedia", room[start:]), ("sndi2s4", room[start:]), ("device_micro2", voice[start:]), ("Lite", voice[start:])):
        with open(os.path.join(d, n + ".raw"), "wb") as f: f.write(v.tobytes())
    return d, dict(os.environ, STAND=d, MEASURE_KEPT=d + "/measure.jsonl")


def look(d, name):
    try:
        with open(os.path.join(d, name)) as f: return f.read()
    except OSError:
        return ""


def left_on(d):
    """The stand-ins of this lamp that still record or play."""
    time.sleep(0.3); r = subprocess.run(["ps", "-Eww", "-axo", "command"] if sys.platform == "darwin" else ["ps", "axeww", "-o", "command"], capture_output=True, text=True).stdout
    return [l[:80] for l in r.splitlines() if f"STAND={d} " in l + " " and (bin_ + "/arecord" in l.split("STAND=")[0] or bin_ + "/aplay" in l.split("STAND=")[0])]


def program(args, **k):
    d, env = lamp(**k)
    r = subprocess.run([sys.executable, os.path.join(kit, "measure.py"), *args], capture_output=True, text=True, env=env, timeout=60)
    rec = dict(l[7:].split("=", 1) for l in r.stdout.splitlines() if l.startswith("RECORD "))
    return r.returncode, rec, look(d, "log").split("\n"), look(d, "measure.jsonl"), r.stdout + r.stderr, json.loads(look(d, "mixer")), d


V1, V2 = ("sound", wav, "device_cmedia", "device_micro2"), ("sound", wav, "sndi2s4", "Lite")
is_level = lambda v: v[0] == "-" and v[1].isdigit()
rc, rec, log, kept, o, mix, d = program(V2)
check("HAT v2: the speaker's level, the voice microphone heard, said once", rc == 0 and is_level(rec["SPEAKER_DB"]) and rec["MIC_VOICE"].startswith("heard (") and log.count("said") == 1, (rc, rec, o))
check("   no key gives the voice microphone a strength", set(rec) == {"SPEAKER_DB", "MIC_VOICE", "SOUND"} and "its strength is not measured, as its chip evens levels out" in rec["MIC_VOICE"], rec)
check("   its numbers kept, no sound", json.loads(kept)["SPEAKER_DB"]["match"] > 0.9 and "level" not in json.loads(kept)["MIC_VOICE"] and len(kept) < 6000, kept[:200])
check("   no mixer touched, no microphone left on", mix == V1MIX and not left_on(d), (mix, left_on(d)))
rc, rec, log, _, o, mix, d = program(V1)
check("HAT v1: gain 0 and no gain control while it listens, both put back", rc == 0 and "gain 0, gain control off" in rec["SPEAKER_DB"] and mix == V1MIX and not look(d, "room-gain"), (rec, mix, o))
rc, rec, *_ = program(V2, room=recording(-16)[0]); check("a speaker 19 dB weak", abs(float(rec["SPEAKER_DB"].split()[0]) + 36) < 0.7 and rec["MIC_VOICE"].startswith("heard"), rec)
rc, rec, *_ = program(V2, room=deaf); check("a deaf room microphone", rec["SPEAKER_DB"].startswith("not heard") and rec["MIC_VOICE"].startswith("heard"), rec)
for name, args in (("Jieli", V1), ("ReSpeaker", V2)):
    rc, rec, *_ = program(args, voice=deaf); check(f"a deaf voice microphone, {name}", is_level(rec["SPEAKER_DB"]) and rec["MIC_VOICE"].startswith("not heard"), rec)
broken = recording(3, line=BROKEN)[0]; rc, rec, *_ = program(V1, room=broken, voice=broken)
check("a broken line: neither is told", all(rec[k].startswith("not checked: another voice, or the line is broken up") for k in ("SPEAKER_DB", "MIC_VOICE")), rec)
rc, rec, *_ = program(V1, room=recording(24)[0]); check("too loud for the room microphone", rec["SPEAKER_DB"].startswith("not checked: too loud for the room microphone"), rec)
rc, rec, *_ = program(V1, files=("flat-device_cmedia", "gone-device_micro2"))
check("a flat line, and a card that is not there: dead parts", rec["SPEAKER_DB"] == "not checked: dead: the room microphone gives a flat line"
      and rec["MIC_VOICE"] == "not checked: dead: the voice microphone is not there (card device_micro2: No such file or directory)", rec)
for name, k in (("does not take the setting", {"files": ("stuck-mixer",)}), ("has no such setting", {"mixer": {}})):
    rc, rec, _, kept, *_ = program(V1, **k); check(f"HAT v1's room microphone {name}: no number", rec["SPEAKER_DB"].startswith("not checked: the room microphone's gain could not be set (it reads gain ")
      and rec["MIC_VOICE"].startswith("heard") and "NOT as asked" in json.loads(kept)["SPEAKER_DB"]["gain"], (rec, kept[:300]))
rc, rec, *_ = program(V1, files=("busy-device_micro2",))
check("a busy card: not checked, not dead, the other measured", rc == 0 and rec["MIC_VOICE"] == "not checked: the voice microphone is busy" and is_level(rec["SPEAKER_DB"]), rec)
for f, why in (("busy-speaker", "the speaker is busy"), ("no-speaker", "dead: the speaker does not open: aplay: main:852: audio open error: No such file or directory")):
    rc, rec, log, _, o, mix, d = program(V1, files=(f,)); check(f"{f}: it says that the line was not said", rc == 1 and rec["SPEAKER_DB"] == "not checked: " + why and mix == V1MIX and not look(d, "said"), (rc, rec))
rc, rec, log, _, o, *_ = program(V2, slide="closed")
check("slide closed before: nothing recorded, and the line not said", rc == 1 and rec["SPEAKER_DB"] == rec["MIC_VOICE"] == "not checked: the privacy slide is closed" and log == [""], (rc, rec, log))
rc, rec, *_ = program(V2, slide="nothing"); check("the slide not readable: said so", rec["SPEAKER_DB"] == "not checked: the privacy slide cannot be told (nothing)", rec)
rc, rec, log, kept, o, *_ = program(V2, files=("closes-during",))
check("slide closed during, open again at the end: thrown away, the line said to its end", rc == 0 and rec["SPEAKER_DB"] == "not checked: the privacy slide is closed" and not kept and log.count("said to its end") == 1, (rc, rec, log))
check("   and both microphones off at once, not at the end", log.index("arecord Lite ends") < log.index("said to its end") > log.index("arecord sndi2s4 ends"), log)
rc, rec, log, kept, o, *_ = program(V2, files=("closes-after",))
check("slide closed as the line ends: thrown away, not said again", rc == 0 and rec["SPEAKER_DB"] == "not checked: the privacy slide is closed" and not kept, (rc, rec))
moves = lambda own: array.array("h", [0] * start + [round(rng.gauss(0, 1000 * 10 ** (own / 20) if i // (2 * R) % 2 else 33)) for i in range(14 * R)])    # 2 s still, 2 s moving
arm = lambda **k: program(("arm", "0.5", "sndi2s4"), **{"files": ("play",), **k})
rc, rec, *_ = arm(room=moves(0)); a = float(rec["MIC_ROOM_DB"].split()[0])
check("the arm's noise: how loud it is moving, and still", rc == 0 and -40 < a < -28 and "(still -6" in rec["MIC_ROOM_DB"], rec)
rc, rec, *_ = arm(room=moves(-15)); b = float(rec["MIC_ROOM_DB"].split()[0]); check("   a room microphone 15 dB weak: 15 dB less", abs(a - b - 15) < 1.5, (a, b))
rc, rec, log, *_ = arm(slide="closed"); check("   not with the slide closed", rec["MIC_ROOM_DB"] == "not checked: the privacy slide is closed" and log == [""], rec)
rc, rec, *_ = program(("arm", "0.5", "device_cmedia"), files=("play", "stuck-mixer"), room=moves(0)); check("   its gain not set as asked: no number", rec["MIC_ROOM_DB"].startswith("not checked: the room microphone's gain could not be set (it reads gain 4, gain control on)"), rec)
rc, rec, *_ = arm(files=("play", "gone-sndi2s4")); check("   its card gone: dead", rec["MIC_ROOM_DB"].startswith("not checked: dead: the room microphone is not there"), rec)
d, env = lamp(files=("play",)); began = time.time()
p = subprocess.Popen([sys.executable, kit + "/measure.py", "arm", "60", "device_cmedia"], stdout=subprocess.PIPE, text=True, env=env); time.sleep(1.2)
check("this test sees a microphone that is on", len(left_on(d)) == 1, left_on(d))
with open(d + "/slide", "w") as f: f.write("closed")
o = p.communicate(timeout=30)[0]; check("   closed in the middle of it: it stops within 3 s", time.time() - began < 4.5 and "not checked: the privacy slide is closed" in o and json.loads(look(d, "mixer")) == V1MIX, (time.time() - began, o))
bad = []
for at in [x / 100 for x in range(15, 165, 12)]:
    d, env = lamp(files=("slow-mixer",)); p = subprocess.Popen([sys.executable, kit + "/measure.py", "arm", "0.3", "device_cmedia"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env)
    time.sleep(at); p.send_signal(signal.SIGTERM); o = p.communicate(timeout=30)[0].decode()
    if json.loads(look(d, "mixer")) != V1MIX or look(d, "room-gain") or left_on(d): bad.append((at, look(d, "mixer"), o))
check("stopped at 13 moments, also while the gain is being set or put back: it is put back", not bad, bad)

# --- the slide's question, as the real lamp-guard.sh answers it on a HAT v2 whose Controls are held off
root = os.path.join(top, "root"); os.makedirs(root + "/etc/lampOS/controls"); stand_in("levels", "import os, sys\nprint(*[os.environ['LEVELS'].split()[0 if a[0] == '9' else 1] for a in sys.argv[1:]])")
with open(root + "/etc/lampOS/controls/controls-pins.json", "w") as f: f.write('{"privacy": {"active_low": false}}')
for levels, want in (("0 1", "open"), ("1 0", "closed"), ("0 0", "a short, both ends low")):
    r = subprocess.run(["bash", os.path.join(HERE, "lamp-guard.sh"), "slide"], capture_output=True, text=True, env=dict(os.environ, LAMP_ROOT=root, LAMP_GPIO=bin_ + "/levels", LEVELS=levels))
    check(f"lamp-guard.sh slide: {want}", r.stdout == f"SLIDE|{want}\n" and r.returncode == 0, (r.stdout, r.stderr))

# --- factory-run.sh: said exactly once, nothing left on, and the numbers get their keys
run = open(os.path.join(HERE, "factory-run.sh")).read(); part = lambda a, z: run[run.index(a):run.index(z, run.index(a))]
fn = (part("speak() {", "# The lamp says which one it is") + part("rec() {", "fail() {") + part("look_at() {", "# --- what an unset run holds")).replace("limit=25", "limit=5").replace("-k 5 $limit", "-k 1 $limit")
STRESS = part('  arm_pid=""; ss=(', "  mapfile -t ss < <(sed -n 's/^RECORD //p' <<<\"$out\")")
FAULTY = '''import importlib.util, os, signal, subprocess, sys, time
spec = importlib.util.spec_from_file_location("measure", KIT + "/measure.py"); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
real, fault = subprocess.run, os.environ["FAULT"]; die = lambda: os.kill(os.getpid(), signal.SIGKILL)
def hang():
    signal.signal(signal.SIGTERM, signal.SIG_IGN); time.sleep(60)
def run(a, **k):
    if a[:2] != ["bash", "-c"]: return real(a, **k)
    if fault == "crash-before": die()
    if fault == "hang-before": hang()
    if fault == "crash-during": subprocess.Popen(a); time.sleep(0.4); die()
    r = real(a, **k)
    if fault == "crash-after": die()
    if fault == "wait-after": time.sleep(60)
    if fault == "hang-after": hang()
    return r
subprocess.run = run
if fault == "deaf-to-stop":
    m.signal.signal = lambda *_: None; signal.pthread_sigmask(signal.SIG_BLOCK, [signal.SIGTERM])
sys.exit(m.main(sys.argv[1:]))'''.replace("KIT", repr(kit))


def shell(body, code=None, fault="", breaks=None, **k):
    """A piece of factory-run.sh on a made-up lamp: what was said, its record, all it printed, the folder."""
    d, env = lamp(**k)
    if breaks:
        with open(d + "/breaks", "w") as f: f.write(breaks)
    home = tempfile.mkdtemp(dir=top); shutil.copy(kit + "/lamp-guard.sh", home)
    if code != "":
        with open(home + "/measure.py", "w") as f: f.write(code or open(kit + "/measure.py").read())
    with open(home + "/servo-stress.py", "w") as f: f.write('import time; time.sleep(2.5); print("RECORD SERVO_STRESS=PASS")')
    head = ('type mapfile >/dev/null 2>&1 || mapfile() { local l; eval "$2=()"; while IFS= read -r l; do eval "$2+=(\\"\\$l\\")"; done; }\n'      # macOS's bash 3.2
            f'set -uo pipefail; DIR={d}; HOME_DIR={home}; REC={d}/rec; touch $REC; SERVO_STRESS_MIN=25; python3() {{ {sys.executable} "$@"; }}\n')
    r = subprocess.run(["bash", "-c", head + fn + "\nROOM_CARD=device_cmedia; VOICE_CARD=device_micro2\n" + body], capture_output=True, text=True, env=dict(env, FAULT=fault), timeout=90)
    return look(d, "log").split("\n").count("said"), look(d, "rec"), r.stdout + r.stderr, d


stand_in("python3", "import os, sys\nos.execv(sys.executable, sys.argv[:1] + sys.argv[1:])")      # timeout starts python3 from PATH
said, rec, o, d = shell("speak_measured p; rm -f $STAND/play; speak_measured p _2")
check("measured twice: each line said once, the second with its own keys", said == 2 and all(f"\n{k}=" in "\n" + rec for k in ("SPEAKER_DB", "MIC_VOICE", "SOUND", "SPEAKER_DB_2", "MIC_VOICE_2", "SOUND_2")) and "\nSPEAKER_DB_2=-1" in rec, (said, rec, o))
for name, k, want in (("no measure.py", {"code": ""}, "no measure.py in this kit"), ("it is no program", {"code": "this is none"}, "measure.py ended with 1"),
                      ("waiting for ever after the line", {"code": FAULTY, "fault": "wait-after"}, "measure.py was not done after 5 s"),
                      ("crashed before the line", {"code": FAULTY, "fault": "crash-before"}, "measure.py was killed"), ("hanging before it", {"code": FAULTY, "fault": "hang-before"}, "measure.py was not done after 5 s"),
                      ("crashed while it is said", {"code": FAULTY, "fault": "crash-during", "files": ("slow",)}, "measure.py was killed"),
                      ("crashed after it", {"code": FAULTY, "fault": "crash-after"}, "measure.py was killed"), ("hanging after it", {"code": FAULTY, "fault": "hang-after"}, "measure.py was not done after 5 s"),
                      ("the slide closed", {"slide": "closed"}, "the privacy slide is closed")):
    began = time.time(); said, rec, o, d = shell("speak_measured p; echo done >>$STAND/log", **k); log = look(d, "log").split("\n")
    check(f"{name}: said once and to its end, then the run goes on", said == 1 and log.count("said to its end") == 1 and log.index("said to its end") < log.index("done") and time.time() - began < 12, (said, log, o))
    check("   why is in the record, no microphone left on, its gain put back", all(f"{n}=not checked: " in rec and want in rec.split(n + "=")[1].split("\n")[0] for n in ("SPEAKER_DB", "MIC_VOICE")) and not left_on(d) and json.loads(look(d, "mixer")) == V1MIX, (rec, left_on(d), look(d, "mixer"), o))
said, rec, o, d = shell("speak_measured p; rm $STAND/busy-speaker; speak p", files=("busy-speaker",)); check("the speaker busy: nothing said twice, and it says why", said == 1 and "SPEAKER_DB=not checked: the speaker is busy" in rec, (said, rec, o))
s = [shell("speak_measured p", breaks="1.3")[0] for _ in range(6)]; check("the player breaks 1.3 s into the line, six times: never said twice", s == [1] * 6, s)
s = shell("speak_measured p", breaks="0.1")[0]; check("   and at once: said again", s == 2, s)
_, rec, o, _ = shell("rm $DIR/prompts/p.wav; speak_measured p"); check("no such prompt: it says so", rec == "SPEAKER_DB=not checked: no prompt p.wav\nMIC_VOICE=not checked: no prompt p.wav\n", (rec, o))
KILLS = "kill() { echo \"kill $*\"; builtin kill \"$@\"; }\n"
_, rec, o, _ = shell(KILLS + STRESS, code="print('RECORD MIC_ROOM_DB=-40')"); check("the arm's listener ended by itself long ago: its number is not killed", "\nkill " not in "\n" + o and rec == "MIC_ROOM_DB=-40\n", (rec, o))
_, rec, o, _ = shell(KILLS + STRESS, files=("play",)); check("   still there: ended, with its whole group", o.count("kill ") == 2 and "kill -KILL -- -" in o, o)
for name, k, want in (("the arm's listener ends with the stress", {}, "MIC_ROOM_DB=not checked: stopped"), ("   also one that does not hear the stop", {"code": FAULTY, "fault": "deaf-to-stop"}, "MIC_ROOM_DB=not checked: measure.py ended without a word"),
                      ("   no measure.py: the stress as before", {"code": ""}, "MIC_ROOM_DB=not checked: no measure.py in this kit")):
    began = time.time(); said, rec, o, d = shell(STRESS + "echo \"stress $rc\"", files=("play",), **k)
    check(name, want in rec and "stress 0" in o and time.time() - began < 12 and not left_on(d) and json.loads(look(d, "mixer")) == V1MIX and not look(d, "room-gain"), (time.time() - began, rec, o, left_on(d), look(d, "mixer")))
A, H, N, dead = "-17.1 (x)", "heard (x)", "not heard (x)", "not checked: dead: "
for name, lines, want in (("all well", (A, H, A, H), ""), ("nothing checked", ("not checked: x",) * 4, ""), ("the slide closed, then well", ("not checked: x", "not checked: x", A, H), ""),
                          ("the room microphone deaf", (N, H, N, H), "the room microphone did not hear the lamp speak, the voice microphone did"), ("silent", (N, N, N, N), "neither microphone heard the lamp speak"),
                          ("the voice microphone deaf", (A, N, A, N), "the voice microphone did not hear the lamp speak, the room microphone did (-17.1 dB)"), ("heard the second time", (A, N, A, H), ""),
                          ("not heard, then too loud for the room microphone", (N, H, "not checked: too loud for the room microphone (4.0 % at the ceiling)", H), ""),
                          ("the voice microphone not heard, the line too loud for the other", ("not checked: too loud", N, "not checked: too loud", N), ""),
                          ("a flat line", (dead + "the room microphone gives a flat line", H) * 2, "the room microphone gives a flat line"), ("a card gone", (A, dead + "the voice microphone is not there (card x)") * 2, "the voice microphone is not there (card x)"),
                          ("no speaker", (dead + "the speaker does not open: x", "not checked: the speaker does not open: x") * 2, "the speaker does not open: x")):
    keys = dict(zip(("SPEAKER_DB", "MIC_VOICE", "SPEAKER_DB_2", "MIC_VOICE_2"), lines)); _, _, o, _ = shell("rec " + " ".join(f"'{k}={v}'" for k, v in keys.items()) + "; look_at")
    check(f"beside the PASS: {name}", o.strip() == want, o)
GAIN = part("  codec_gain() {", "  mics=$(python3"); setup = open(os.path.join(HERE, "hatv2/hatv2-setup.sh")).read()
setup = setup[setup.index('gain_not=""\n'):]; setup = setup[:setup.index("; fi\n") + 5].replace("/var/lib/lamp-test/factory.env", "$REC"); CODEC = {"ADCL PGA Volume": "0", "ADCR PGA Volume": "0"}
for name, k, want, again in (("set by its card's name", {"mixer": CODEC}, "ROOM_MIC_GAIN=10/10 (was 0/0; 10 is 30 dB)", 0), ("it does not take it: the run goes on", {"mixer": CODEC, "files": ("stuck-mixer",)}, "read 0/0 after 10", 1),
                             ("no such card: the run goes on", {"mixer": {}}, "ROOM_MIC_GAIN=not set: ", 1)):
    _, rec, o, d = shell(GAIN + setup + "echo goes on", **k); check(f"the room microphone's gain, {name}", want in rec and o.count("RECORD ROOM_MIC_GAIN=not set") == again and o.endswith("goes on\n"), (rec, o))
_, rec, o, _ = shell(GAIN + "rm $STAND/stuck-mixer\n" + setup, mixer=CODEC, files=("stuck-mixer",)); check("   it takes it only in the lamp's setup: the record gets that", o == "RECORD ROOM_MIC_GAIN=10/10 (set by the lamp's setup, not before)\n", o)
quick = lambda s: s.replace("timeout -k 1 3 ", "timeout -k 1 0.3 "); began = time.time()
_, rec, o, _ = shell(quick(GAIN + setup) + "echo goes on", mixer=CODEC, files=("hang-mixer",)); check("   a mixer that hangs: the run goes on", "ROOM_MIC_GAIN=not set: " in rec and o.endswith("goes on\n") and time.time() - began < 20, (time.time() - began, rec, o))
SPK = part("  spk=$(timeout -k 1 3 amixer -c device_cmedia sget Speaker 2>", "  systemctl daemon-reload"); began = time.time()
_, rec, o, _ = shell(quick(SPK), files=("hang-mixer",)); check("   and HAT v1's", rec.startswith("SPEAKER_LEVEL_WAS=not checked: ") and time.time() - began < 5, (rec, o))
_, rec, o, _ = shell(SPK); check("HAT v1: the level the lamp came with", rec == "SPEAKER_LEVEL_WAS=24% -28.00dB (before this run set it)\n", (rec, o))

# --- the ring, on a made-up head
class Clock:
    now = 100.0
    def monotonic(self): return Clock.now
    def sleep(self, s): Clock.now += s
    def strftime(self, *_): return "-"


def head(albedo=0.75, lux=0.0, dead=(), gain=1.0, missing=(), blind=False, drift=0.0, stops=None, drops=False, busy=False, gamma=2.2, shadow=None, second=1.0, arm=("v2",), closes=None):
    """The record of a ring() on a lamp whose own base has this shade, in a room with this light on it. shadow: the LED at whose first
    look the room is darker; second: how bright the ring is from the second time red is shown."""
    m = load(); m.time = Clock(); Clock.now = 100.0; said = {}; seen = collections.Counter(); state = [[(0, 0, 0)] * 32]
    share = [0.75 + 0.25 * math.cos(2 * math.pi * i / 32) for i in range(32)]

    class Ring:
        def __init__(self):
            if busy: raise m.NotChecked("another program holds the ring")
        def show(self, leds): state[0] = list(leds); seen[tuple(leds)] += 1
        def close(self): state[0] = [(0, 0, 0)] * 32; seen["dark at the end"] = 1

    class Camera:
        count = 0
        def __init__(self): self.ms = 20; seen["opened"] += 1
        def set(self, exposure_time_absolute=0, **_): self.ms = exposure_time_absolute / 10 or self.ms
        def close(self): seen["closed"] += 1; return []
        def hide(self): seen["hidden"] += 1
        def look(self, after, n=2, wait=3.0):
            Clock.now = after + n / 30; Camera.count += n; o = []
            if closes and Camera.count > closes: slide[0] = "closed"; time.sleep(1.3)
            if stops and Clock.now > 100 + stops: raise m.NotChecked("the camera gives no picture")
            on = [i for i, c in enumerate(state[0]) if any(c)]; own = gain * (second if seen[((24, 0, 0),) * 32] + seen[((6, 0, 0),) * 32] > 1 else 1)
            room = lux * (0.8 if on == [shadow] and seen[tuple(state[0])] == 1 else 1)
            lit = [sum(share[i] * c[k] / 255 for i, c in enumerate(state[0]) if i not in dead) * own * (k not in missing) for k in range(3)]
            for i in range(m.NX * m.NY):
                body = albedo if i in m.OWN else 0.02; c = []
                for k in range(3):
                    l = (40 * lit[k] * (0.9, 1.65, 0.45)[k] + room * (1 + drift * (Clock.now - 100))) * body * self.ms / 20 / 60
                    c.append(0 if blind else max(0.0, 255 * min(1.0, l) ** (1 / gamma) - 3 + rng.gauss(0, 0.1)))
                y = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]; o.append([y, (c[2] - y) * 0.564 + 128, (c[0] - y) * 0.713 + 128])
            return o
    slide = ["open"]; m.slide = lambda: slide[0]
    m.Ring, m.Camera, m.KEPT, m.out = Ring, Camera, os.path.join(top, "nothing"), lambda **k: said.update(k)
    looks = [0]
    def usb():
        looks[0] += 1; return {"hub": "5-1 #2 480 Mb/s", "camera": "5-1.1 #3 480 Mb/s"} if not drops or looks[0] == 1 else {"hub": "5-1 #9 12 Mb/s"}
    m.usb = usb; m.ring(*arm); return said, seen


num = lambda s: float(s.split()[0]); W, seen = head(); C, _ = head(albedo=0.05); RGB = ("RING_R", "RING_G", "RING_B")
near = lambda r, ref, want, by: all(r[k][0].isdigit() and abs(num(r[k]) / num(ref[k]) - want) < by for k in RGB)
check("a white lamp: every LED lit, the half steps half", W["RING_LEDS"].startswith("32 of 32 lit") and all(abs(num(W[k].split("bright ")[1][:-1]) / num(W[k]) - 0.5) < 0.05 for k in RGB), W)
check("   the ring dark and the camera closed at the end, USB as before", seen["dark at the end"] and seen["closed"] == 1 and W["RING_USB"] == "as before", (seen["closed"], W))
check("a charcoal lamp: every LED lit", C["RING_LEDS"].startswith("32 of 32 lit"), C)
for shade, ref in ((0.75, W), (0.05, C)):
    s = "white" if shade > 0.5 else "charcoal"; r = head(shade, gain=0.5)[0]
    check(f"{s}, every LED at half: every colour half", near(r, ref, 0.5, 0.06) and r["RING_LEDS"].startswith("32 of 32"), (r, ref))
    r = head(shade, dead=range(16, 32))[0]; check(f"{s}, a dead half: which LEDs", r["RING_LEDS"].startswith("16 of 32 lit, dark: 16-31"), r)
    r = head(shade, dead=[7])[0]; check(f"{s}, one dead LED: which", r["RING_LEDS"].startswith("31 of 32 lit, dark: 7,"), r)
    r = head(shade, missing=[0])[0]; check(f"{s}, no red: red gone, the others as ever", r["RING_R"].startswith("none") and abs(num(r["RING_G"]) / num(ref["RING_G"]) - 1) < 0.06, r)
    r = head(shade, lux=20)[0]; check(f"{s}, the office lights on: the same numbers", near(r, ref, 1, 0.12), (r, ref))
    r = head(shade, gamma=3.0)[0]; check(f"{s}, a camera of another curve: not checked", all(r[k].startswith("not checked: the camera's curve (half the light reads 0.") for k in (*RGB, "RING_W", "RING_LEDS")), r)
r = head(lux=60, shadow=9)[0]; check("a shadow over one LED's look: looked at again, not dark", r["RING_LEDS"].startswith("32 of 32"), r)
r = head(second=0.8)[0]; check("two looks at the colours 20 % apart: not checked", all(r[k].startswith("not checked: two looks at it differ") for k in RGB), r)
r = head(0.006, missing=[0])[0]; check("a very dark lamp, no red: not told, it may be the camera", r["RING_R"].startswith("not checked: too dark"), r)
r = head(dead=range(32), lux=20)[0]; check("a dark ring in a room the camera sees: 0 of 32", r["RING_LEDS"].startswith("0 of 32 lit"), r)
for name, kv, why in (("a dark ring in a dark room", {"dead": range(32)}, "sees neither"), ("a covered camera", {"blind": True}, "sees neither"), ("light that changes", {"lux": 10, "drift": 0.3}, "changed"),
                      ("far too much light", {"lux": 900}, "too much light"), ("a camera that stops", {"stops": 6}, "no picture"), ("a ring that is held", {"busy": True}, "holds the ring"),
                      ("the slide closed in the middle", {"closes": 60}, "the privacy slide is closed")):
    r, seen = head(**kv); check(f"{name}: not checked, and no number", all(r[k].startswith("not checked: ") and why in r[k] for k in (*RGB, "RING_W", "RING_LEDS", "RING_LOOK")), r)
check("   the camera's pictures stopped at once", seen["hidden"] == 1 and seen["dark at the end"], seen["hidden"])
r = head(drops=True)[0]; check("a hub that drops: said", r["RING_USB"].startswith("DROPPED") and "GONE" in r["RING_USB"], r)
r, seen = head(arm=("v1",)); check("a v1 arm: not looked at", r["RING_LEDS"] == "not checked: a v1 arm's folded camera looks into the room" and not seen["opened"], r)
r, seen = head(arm=()); check("no arm given and none in the record: not looked at", "does not say which arm" in r["RING_LEDS"] and not seen["opened"], r)
with open(top + "/factory.env", "w") as f: f.write("ARM=v1 (head pitch servo 1200-2900)\nARM=v2 (head pitch servo 800-2200)\n")
r, _ = head(arm=()); check("   the record says v2: looked at", r["RING_LEDS"].startswith("32 of 32") and "RING_STOPPED" not in r, r)
with open(top + "/waking", "w") as f: f.write("pai-waking")
r, _ = head(); check("lampOS's waking face holds the ring: stopped, and named", r["RING_STOPPED"].startswith("pai-waking: ") and not os.path.exists(top + "/waking") and r["RING_LEDS"].startswith("32"), r)

# --- the camera, through a stand-in v4l2-ctl
stand_in("v4l2-ctl", '''import json, os, signal, sys, time
D = os.environ["STAND"]; f = D + "/ctrls"; v = json.load(open(f)); a = sys.argv[3:]
if any(x.startswith("--set-parm") for x in a): sys.stdout.write("Frame rate set to 30.000 fps\\n"); sys.stdout.flush()     # 1.22.1 does, on stdout
if a[0] == "--list-ctrls": [print(f"  {k} 0x009a0901 (int)    : min=0 max=9999 value={x}") for k, x in v.items()]
elif a[0] == "-C": [print(f"{k}: {v[k]}") for k in a[1].split(",")]
elif a[0] == "-c":
    k, x = a[1].split("=")
    if k == "exposure_time_absolute" and str(v["auto_exposure"]) != "1": sys.exit("inactive")
    v[k] = int(x); json.dump(v, open(f + ".new", "w")); os.replace(f + ".new", f)
elif a[0] == "--get-fmt-video": print("Width/Height      : 320/240\\n\\tPixel Format      : 'YUYV' (YUYV 4:2:2)\\n\\tSize Image        : 153600")
elif "--stream-to=-" in a:
    signal.signal(signal.SIGTERM, lambda *_: os._exit(0)); old = [0, 0]
    while not os.path.exists(D + "/stops"):
        now = float(open(D + "/ring").read() or 0); old = old[1:] + [now]         # shown two pictures late, as a camera does
        light = old[0] * json.load(open(f))["exposure_time_absolute"] / 200
        sys.stdout.buffer.write(bytes([min(235, round(255 * light ** (1 / 2.2))), 128]) * (320 * 240)); sys.stdout.buffer.flush(); time.sleep(1 / 30)''')
stand_in("stdbuf", "import os, sys\nos.execvp(sys.argv[2], sys.argv[2:])")
WERE = {"auto_exposure": 3, "exposure_dynamic_framerate": 1, "exposure_time_absolute": 157, "gain": 64}


def through(stop=False):
    d = tempfile.mkdtemp(dir=top); usb = d + "/usb/1-1.1"; os.makedirs(usb + "/1-1.1:1.0"); os.makedirs(d + "/sys/class/video4linux/video0"); os.makedirs(d + "/sys/bus/usb/devices")
    for path, v in ((usb + "/idVendor", "01da"), (usb + "/idProduct", "5875"), (usb + "/devnum", "3"), (usb + "/speed", "480"), (d + "/sys/class/video4linux/video0/index", "0"),
                    (d + "/ctrls", json.dumps(WERE)), (d + "/ring", "0")):
        with open(path, "w") as f: f.write(v)
    os.symlink(usb + "/1-1.1:1.0", d + "/sys/class/video4linux/video0/device"); os.symlink(usb, d + "/sys/bus/usb/devices/1-1.1")
    keep = dict(os.environ); os.environ.update(STAND=d, MEASURE_SYS=d + "/sys"); said = {}
    try:
        m = load(); m.slide, m.KEPT, m.out, m.WAIT = (lambda: "open"), d + "/nothing", (lambda **k: said.update(k)), 0.2

        class Ring:
            shown = 0
            def show(self, leds):
                Ring.shown += 1
                if stop and Ring.shown == 12: open(d + "/stops", "w").close()
                with open(d + "/ring.new", "w") as f: f.write(str(sum(sum(c) for i, c in enumerate(leds) if i != 5) / 255 / 12))      # LED 5 is dead
                os.replace(d + "/ring.new", d + "/ring")
            def close(self): self.show([(0, 0, 0)] * 32)
        m.Ring = Ring; m.ring("v2")
    finally:
        os.environ.clear(); os.environ.update(keep)
    return said, json.load(open(d + "/ctrls"))


r, now = through(); check("the camera's pictures, read whole behind v4l2-ctl's own line: LED 5 is the dark one", r["RING_LEDS"].startswith("31 of 32 lit, dark: 5,") and r["RING_USB"] == "as before", r)
check("   its settings put back", now == WERE and "RING_LEFT" not in r, now)
r, now = through(stop=True); check("   and when it stops in the middle: not checked, and put back", r["RING_LOOK"] == "not checked: the camera gives no picture" and now == WERE, (r, now))
shutil.rmtree(top)
print("PASS" if ok else "FAILED"); sys.exit(0 if ok else 1)
