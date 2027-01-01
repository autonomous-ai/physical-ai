#!/bin/bash
# arm-zero.sh — for a lamp whose arm lies folded as it should while the lamp says it is bent back too far: a servo's stored zero does
# not fit the arm any more. This sets it, so that the folded arm reads its factory number again, and starts the lamp's body program.
# Its owner can run it alone, logged in to the lamp:
#
#   curl -fsSL URL-OF-THIS-FILE | sudo bash                    the arm stays folded, one question, 20 seconds
#   curl -fsSL URL-OF-THIS-FILE | sudo bash -s calibrate       the owner moves every joint to both ends by hand, then folds the arm
#
# The first way corrects one arm joint that reads a quarter turn under its fold (within 5 degrees), where no arm can lie, when the other
# one reads folded and the head lies on its stop. One a quarter turn over it may just as well stand up: that is for calibrating. Calibrating corrects any joint by any angle: the shoulder and the elbow by the folded arm, the base, the wrist and
# the head by their two ends, which the factory stored in the servo. It also shows that every servo follows the hand and comes back to
# the same number. Both hands are on the lamp then, so the lamp also says what is done and what is still to move, when its voice
# program runs and it is not muted. A joint that reads right is left alone. Neither way changes anything while an update is under way, when a servo does
# not answer, or when something is not as it should be. The numbers before are kept in /var/lib/lamp-test/arm-zero.log and in the
# lamp's factory record, and written back when a new one does not read right. The numbers in lamp.env (--folded-arm, --stand) and the
# servos' limits are never touched.
#
# For a program, such as lampOS when the owner taps Start in the app: arm-zero.sh [calibrate] --json, as root. It asks nothing, as the
# app has already asked. Every step is one JSON object a line on the standard output, by the names in
# procedures/arm-calibration-in-the-app.md; the last one is up, nothing_to_do or refused. `finish` and `cancel` are read from the
# standard input, a line each. When that is closed it goes on: nobody has said that the arm lies folded.
#
# Exit: 0 set, and the body started; 10 everything already read right; anything else: not set, or set but the arm did not start.
# For tools/arm-zero-test.py: LAMP_ROOT is a folder standing for /, ARM_ZERO_PORT the servo port, ARM_ZERO_TTY the keyboard.

# How the lamp speaks, for the two programs below that do.
ARM_VOICE=$(cat <<'PY'
import hashlib, json, os, socket, subprocess, time


class Voice:
    """One sentence after the other, the newest next, and nothing ever waits for it. The lamp's voice program says it word for word in
    its own voice (its say service), at priority 8: below that it waits a minute after any talk. Where that does not run, a recording
    is played if the lamp has one, named by the sentence's SHA-1."""

    def __init__(self, root, on):
        self.root, self.on, self.next, self.line, self.play, self.said, self.until = root, on, None, None, None, (), 0

    def say(self, *sentences):
        if self.on:
            self.next = sentences; self.go()

    def busy(self):
        if self.play and self.play.poll() is None:
            return True
        self.play = None
        if self.line:
            try:
                got = self.line.recv(4096)
            except BlockingIOError:
                got = None
            except OSError:
                got = b""
            if (got is None and time.time() < self.until) or (got and b"outcome" not in got):
                return True                                       # not begun yet, or in the middle of it
            self.line.close(); self.line = None
            if not got or b"spoken" not in got:
                self.recording()
        return self.play is not None

    def go(self):
        if self.next is None or self.busy():
            return
        self.said, self.next = self.next, None
        for name in ("pai", "lampos"):
            c = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); c.settimeout(1)
            try:
                c.connect("%s/run/%s-say/say.sock" % (self.root, name))
                c.sendall((json.dumps({"skill": "arm-calibrate", "text": " ".join(self.said), "exact": True, "priority": 8, "expires_in_ms": 12000}) + "\n").encode())
                c.setblocking(False); self.line, self.until = c, time.time() + 25; return
            except OSError:
                c.close()
        self.recording()

    def recording(self):
        files = ["%s/var/lib/lamp-test/prompts/say-%s.wav" % (self.root, hashlib.sha1(t.encode()).hexdigest()[:12]) for t in self.said]
        if all(os.path.exists(f) for f in files):
            try:
                self.play = subprocess.Popen(["aplay", "-q", "-D", "device_speaker"] + files, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except OSError:
                pass

    def finish(self, most=9):
        end = time.time() + most
        while time.time() < end and (self.next is not None or self.busy()):
            self.go(); time.sleep(.05)
PY
)
export ARM_VOICE
lamp_says() { ARM_X=${LAMP_ROOT:-} python3 -c 'import os, sys; exec(os.environ["ARM_VOICE"]); v = Voice(os.environ["ARM_X"], True); v.say(*sys.argv[1:]); v.finish()' "$@" < /dev/null 2>/dev/null; }

# Why it changes nothing: for a person, or for a program (--json). While MARK is there the arm may be in somebody's hands: it stays loose,
# and the lamp's body off. It says where the arm lay before, and goes with a restart of the lamp.
is_loose() { [ -e "$MARK" ]; }
no() { if [ -n "$JSON" ]; then printf '{"event": "refused", "why": "%s", "loose": %s}\n' "$1" "$(is_loose && echo true || echo false)"; else echo "$1 Nothing was changed."; fi; }
stopped() { if [ -n "$JSON" ]; then no "cancelled."; else echo; echo "Stopped. You can run it again at any time."; fi; exit 130; }

leave_it() {
  if is_loose; then
    [ -n "$JSON" ] || { echo; echo "The arm stays loose and the lamp does not move it. Lay it all the way down, then run this again."
    echo "Or shut the lamp down from the app, unplug it and plug it in again. Then it is as it was before."; }
  else systemctl reset-failed "$BODY" 2>/dev/null; systemctl start --no-block "$BODY"; fi
}

# All in one function, called on the last line: a download that breaks off runs nothing.
main() {
  local X PORT TTY ENVF f u n said code since state
  WAY=""; JSON=""; MARK=${LAMP_ROOT:-}/run/arm-zero.loose
  for f in "$@"; do case $f in quick) ;; calibrate) WAY=calibrate ;; --json) JSON=yes ;; *) no "Only 'calibrate' can follow."; return 2 ;; esac; done
  X=${LAMP_ROOT:-}; PORT=${ARM_ZERO_PORT:-/dev/ttyACM0}; TTY=${ARM_ZERO_TTY:-/dev/tty}
  [ -n "$X" ] || [ "$(id -u)" = 0 ] || { [ -n "$JSON" ] && no "It has to run as root." || echo "Please paste the whole line, with sudo in it."; return 2; }
  if [ -f "$X/etc/pai/body/lamp.env" ]; then BODY=pai-body; ENVF=$X/etc/pai/body/lamp.env
  else BODY=lamp-body; ENVF=$X/etc/lampOS/body/lamp.env; fi
  [ -f "$ENVF" ] && [ -c "$PORT" ] || { no "This is not a lamp, or its servos are not connected."; return 2; }
  for f in journal self migration-active; do
    [ ! -e "$X/var/lib/lampos-update/$f.json" ] || { no "The lamp is updating itself. Please try again in 15 minutes."; return 2; }
  done
  for u in lamp-update-apply lamp-product-migration factory-run servo-bench servo-bench-loop wire-test; do
    case $(systemctl is-active "$u.service" 2>/dev/null) in active|activating) no "The lamp is busy ($u). Please try again in 15 minutes."; return 2 ;; esac
  done

  if [ -n "$JSON" ]; then exec 3<&0; else          # what the program says, as the standard input is taken below
    echo
    [ -z "$WAY" ] || echo "Calibrating: you will move every joint of the arm by hand, as in the video. It takes about 3 minutes."
    echo "The arm must lie folded all the way down, with nothing in its way."
    { : < "$TTY"; } 2>/dev/null || { echo "Please log in to the lamp first and paste the line there. Nothing was changed."; return 2; }
    printf 'Is it folded, and are your hands off the lamp? Type yes and press Enter: '
    read -r said < "$TTY"; echo
    case $said in y|Y|yes|Yes|YES) ;; *) echo "Nothing was changed. Run it again once the arm is folded."; return 2 ;; esac
  fi

  # One at a time. A second one would end by starting the body, while the first has the loose arm in somebody's hands.
  mkdir -p "$X/run"; exec 9> "$X/run/arm-zero.lock"
  python3 -c 'import fcntl; fcntl.flock(9, fcntl.LOCK_EX | fcntl.LOCK_NB)' 2>/dev/null || { no "A calibration is already under way."; return 2; }

  # From here on a lost connection or Ctrl-C must not leave the lamp half way: the body is started again whatever happens. But when
  # the owner has the loose arm in their hands, only once it lies folded with the hands off, in this calibration or a later one: with a
  # wrong zero, an arm held upright reads as folded, and the body would swing it from there. BODY, WAY, JSON and MARK are not local, as
  # this runs once main has returned.
  trap '' HUP PIPE; trap stopped INT TERM; trap leave_it EXIT
  systemctl stop "$BODY"
  n=0; while fuser "$PORT" >/dev/null 2>&1; do n=$((n + 1)); [ $n -lt 40 ] || { no "The lamp's arm program did not stop."; return 2; }; sleep .25; done

  ARM_X=$X ARM_PORT=$PORT ARM_ENV=$ENVF ARM_WAY=$WAY ARM_TTY=$TTY ARM_JSON=$JSON ARM_MARK=$MARK python3 - <<'PY'
import json, os, re, select, signal, subprocess, sys, termios, time

exec(os.environ["ARM_VOICE"])
X, PORT, ENVF, WAY, TTY, JSON, MARK = (os.environ["ARM_" + k] for k in ("X", "PORT", "ENV", "WAY", "TTY", "JSON", "MARK"))
NAME = {1: "base", 2: "shoulder", 3: "elbow", 4: "wrist", 5: "head"}
QUARTER, WITHIN = 1024, 57       # a quarter turn, and how far from one a joint may be: 57 counts are 5 degrees
FOLDED = 80                      # so near its folded number a joint is folded, as the body program itself takes it (FOUND_SLACK)
HEAD = 150                       # and the head this near its own: on its stop
# How near two hands find the same end again, by 48 pairs of hand calibrations of our lamps: the base within 6 counts nine times in ten
# (118 at most), the head within 19 (62), the wrist, which has no hard stop, within 128 (163).
END = {1: 120, 4: 300, 5: 100}
STRAIGHT = 250                   # the base and the wrist this near straight ahead: the body program starts from there
seen = {}
voice = Voice(X, bool(WAY))
HANDS_OFF = "Then take your hands off, and %s." % ("tap Done in the app" if JSON else "press Enter")
LOOK = "Please look at the %s." % ("app" if JSON else "screen")
heard, program = b"", 3          # what the program has said (--json), and where
keep = X + "/var/lib/lamp-test"


def log(text):
    """Kept on the lamp (arm-zero.log), so that support can read afterwards what was said and why, also when the app or the terminal is gone."""
    try:
        os.makedirs(keep, exist_ok=True)
        with open(keep + "/arm-zero.log", "a") as f:
            f.write("%s   %s\n" % (time.strftime("%F %T"), text))
    except OSError:
        pass


def say(sentence, event=None, **more):
    """One line for a person. For a program (--json) the step it stands for, as a JSON object; nothing when it has no name there."""
    if event:
        log(event + "".join(" %s" % (v if isinstance(v, str) else json.dumps(v)) for v in more.values()))
    line = sentence if not JSON else json.dumps({"event": event, **more}) if event else None
    try:
        if line is not None:
            print(line, flush=True)
    except OSError:              # the connection is gone: go on, and end as if it were there
        os.dup2(os.open(os.devnull, os.O_WRONLY), 1)


def order():
    """What the program has said since the last time: "cancel", "finish" or nothing. That it has gone is neither."""
    global heard, program
    while program is not None and select.select([program], [], [], 0)[0]:
        try:
            new = os.read(program, 1024)
        except OSError:
            new = b""
        heard += new
        if not new:
            program = None
    lines = heard.split(b"\n"); heard = lines.pop(); lines = [w.strip() for w in lines]
    return "cancel" if b"cancel" in lines else "finish" if b"finish" in lines else None


def support(extra=""):
    """One line that tells us everything, for the owner to send."""
    try:
        build = json.load(open(X + "/var/lib/lampos-update/state.json"))["installed"]["sequence"]
    except Exception:
        build = "?"
    starts = "?"
    try:
        out = subprocess.run(["journalctl", "--list-boots", "--no-pager"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, universal_newlines=True, timeout=20).stdout
        first = [re.search(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d", line) for line in out.splitlines()]
        since = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(time.time() - 48 * 3600))
        starts = sum(1 for m in first if m and m.group(0) >= since)
    except Exception:
        pass
    line = "For support: " + ", ".join(["build %s" % build, "%s starts in 48 hours" % starts] + ["%s %s" % (NAME[i], v) for i, v in sorted(seen.items())]) + extra
    say("\n" + line, "numbers", text=line)


def end(text, event, extra="", **more):
    """The last line and the numbers. A person reads the numbers last, a program stops at the event that ends it."""
    if JSON:
        support(extra)
    say(text, event, **more)
    if not JSON:
        support(extra)


def loose(): return os.path.exists(MARK)     # the arm may be in somebody's hands


def leave(why):
    voice.say("Nothing was changed.", LOOK); end("Nothing was changed: " + why, "refused", why=why, loose=loose()); voice.finish(); sys.exit(2)


def names(joints):
    n = [NAME[i] for i in joints]
    return n[0] if len(n) == 1 else ", ".join(n[:-1]) + " and " + n[-1]


for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, lambda *_: os._exit(130))                # Ctrl-C: the script around this one says it, and starts the body


poses = re.findall(r"^BODY_POSES=(.*)", open(ENVF).read(), re.M)
home = re.search(r"--home (\d+),(\d+),(\d+)(?!\d)", poses[-1]) if poses else None
arm = re.search(r"--folded-arm (\d+),(\d+)(?!\d)", poses[-1]) if poses else None
if not home or not arm:
    leave("the lamp has no folded numbers of its own.")
FOLD = {2: int(arm.group(1)), 3: int(arm.group(2))}; REST = int(home.group(1)); HOME = {4: int(home.group(2)), 1: int(home.group(3))}
if any(abs(v - 2048) > 100 for v in FOLD.values()):
    leave("the lamp's folded numbers (%d, %d) are not the factory's." % (FOLD[2], FOLD[3]))

fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = t[1] = t[3] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL
t[4] = t[5] = getattr(termios, "B1000000", termios.B38400); termios.tcsetattr(fd, termios.TCSANOW, t)


def ask(i, inst, params, n, wait=.1):
    """One packet to servo i and its answer's n bytes, None unless it is that servo's, whole and with a right checksum."""
    pkt = [0xFF, 0xFF, i, len(params) + 2, inst] + params
    termios.tcflush(fd, termios.TCIFLUSH); os.write(fd, bytes(pkt + [~sum(pkt[2:]) & 0xFF]))
    buf, end = b"", time.time() + wait
    while time.time() < end:
        if select.select([fd], [], [], wait / 5)[0]:
            buf += os.read(fd, 64)
        k = buf.find(bytes([0xFF, 0xFF, i, n + 2]))
        if k >= 0 and len(buf) >= k + 6 + n:
            got = buf[k:k + 6 + n]
            return got[5:5 + n] if ~sum(got[2:-1]) & 0xFF == got[-1] else None
    return None


def read(i, addr, n):
    for _ in range(12):
        d = ask(i, 2, [addr, n], n)
        if d is not None:
            return d[0] | d[1] << 8 if n == 2 else d[0]
        time.sleep(.01)
    leave("the %s servo does not answer." % NAME[i])


def write(i, addr, *vals):
    for _ in range(6):
        if ask(i, 3, [addr] + list(vals), 0) is not None:
            return True
    return False


def position(i): return sorted(read(i, 56, 2) for _ in range(5))[2]
def signed(v): return -(v & 0x7FF) if v & 0x800 else v
def stored(i): return signed(sorted(read(i, 31, 2) for _ in range(3))[1])
def apart(a, b): return (a - b + 2048) % 4096 - 2048


def set_zero(i, zero):
    """The servo's stored zero: unlock, write, lock. Then what it says itself. A servo that is still locked would read a new zero right only
    until the power goes, so none is written to one that hasn't taken the unlock."""
    v = 0x800 | -zero if zero < 0 else zero
    if write(i, 55, 0) or read(i, 55, 1) == 0:
        write(i, 31, v & 0xFF, v >> 8)
    write(i, 55, 1); time.sleep(.1)
    return stored(i), position(i)


def numbers_of(read_as):
    """Every joint's number and zero, for the line for support."""
    seen.update({i: "%d%s (zero %d)" % (read_as[i], " for %d" % {**FOLD, 5: REST}[i] if i in (2, 3, 5) else "", zero[i]) for i in NAME})


def lies_down():
    """Asked at the keyboard, of whoever sees it."""
    print("By its numbers the arm stands, and its motors hold it. If it does stand, it will fall when they let go.")
    print("Does it lie folded, all the way down? Then type down, else no, and press Enter: ", end="", flush=True)
    with open(TTY) as keyboard:
        return keyboard.readline().strip().lower() == "down"


held = {i: position(i) for i in NAME}      # all five are there, before anything is let go
zero = {i: stored(i) for i in NAME}; numbers_of(held)
# An arm that stands and holds itself keeps its power: let go, it falls. The body folds as it is stopped, but it can end with the arm up
# and its motors on. An arm that lies on its rest and reads that far over its fold looks the same by its numbers: calibrating it by hand
# takes the word of whoever stands there.
if any(apart(held[i], FOLD[i]) > FOLDED for i in FOLD) and any(read(i, 40, 1) for i in FOLD):
    if JSON or not WAY or not lies_down():
        leave("the arm is standing. Restart the lamp, so that it folds, and run it again.")
if WAY and not loose():
    with open(MARK, "w") as f:   # somebody may take the arm as soon as it gives way, before the word
        f.write("%d,%d\n" % (held[2], held[3]))
for _ in range(3):
    for i in NAME:
        write(i, 40, 0)
    if not any(read(i, 40, 1) for i in NAME):
        break
else:
    leave("a servo did not let go.")
time.sleep(1.5)
before = {i: position(i) for i in NAME}; time.sleep(2); now = {i: position(i) for i in NAME}
zero = {i: stored(i) for i in NAME}; numbers_of(now)
log("begins, %s%s: %s" % ("by hand" if WAY else "the quick way", ", from the app" if JSON else "", ", ".join("%s %d" % (NAME[i], now[i]) for i in NAME)))
moved = [NAME[i] for i in NAME if abs(apart(now[i], before[i])) > 6]
if moved:
    leave("the %s was moving. Keep your hands off the lamp and run it again." % " and the ".join(moved))


def held_up():
    """The joints that somebody may still hold up, after the arm was let go for a calibration by hand. By a wrong zero they can read as
    folded there, so they count as folded only where they lay before, or lower, whatever they read: a quarter turn lower at most, as a
    joint raised by more than half a turn reads as lower, too."""
    try:
        lay = [int(v) for v in open(MARK).read().split(",")]
    except FileNotFoundError:
        return []
    except (OSError, ValueError):
        lay = [0, 0]
    return [i for i, v in zip(FOLD, lay) if not -QUARTER <= apart(now[i], v) <= FOLDED]


def folded_once():
    """The first way: one arm joint a quarter turn under its fold, everything else right. {servo: how far its zero has to go}"""
    up = held_up()
    if up:
        leave("the %s is not all the way down. Lay the arm down, take your hands off and run it again." % names(up))
    if loose():
        os.remove(MARK)
    if abs(apart(now[5], REST)) > HEAD:
        leave("the head does not lie in its folded place. Lay it down as in the photo and run it again.")
    off = {i: apart(now[i], FOLD[i]) for i in FOLD}
    turned = [i for i in off if abs(off[i] + QUARTER) <= WITHIN]; right = [i for i in off if abs(off[i]) <= FOLDED]
    if len(right) == 2:
        return {}
    if len(turned) != 1 or len(right) != 1:
        leave("the arm does not read as one that lies folded with one joint a quarter turn off. Press it gently all the way down and run it again.")
    return {turned[0]: off[turned[0]]}


def by_hand():
    """Calibrating: every joint is moved to both ends, and the arm is folded again. {servo: how far its zero has to go}"""
    lim = {i: (read(i, 9, 2), read(i, 11, 2)) for i in END}
    if any(hi - lo > 4000 for lo, hi in lim.values()):
        leave("the ends of the base, the wrist or the head are not stored in this lamp.")
    ends = {i: (lo + 20, hi - 20) for i, (lo, hi) in lim.items()}                       # the factory stored them 20 counts wider than it found them
    # "Done" is said at the end of a joint's way, not on the way there: at once when it has gone as far as it can (full), or, from
    # `least` on, when it goes no further for a while. In counts, from the factory calibrations of 64 lamps: the base has a stop at both
    # ends, 2,401 to 2,450 apart, the head too, 1,630 to 1,655 (some were calibrated short of it), the wrist has none (2,065 to 3,347).
    # The shoulder has its far stop 2,225 from the folded arm. The elbow's is 2,665 or more, but the lamp never bends it further than
    # straight, 1,240, and nobody has to.
    wide = {i: hi - lo for i, (lo, hi) in ends.items()}
    full = {1: max(wide[1], 2400) - 25, 2: 2190, 3: 2600, 4: wide[4] - 40, 5: max(wide[5], 1630) - 25}
    least = {1: wide[1] - 60, 2: 1750, 3: 1100, 4: min(wide[4] - 330, 2250), 5: wide[5] - 90}
    keys = None if JSON else os.open(TTY, os.O_RDONLY | os.O_NONBLOCK)
    way = {i: 0 for i in NAME}; lo = dict(way); hi = dict(way); last = dict(now); at = {i: time.time() for i in NAME}; todo = [1, 2, 3, 4, 5]
    gone = {i: (0, 0) for i in NAME}                                                    # how far each joint has gone from end to end, and since when no further
    if JSON and order() == "cancel":
        if not held_up():
            os.remove(MARK)                                                             # taken back before the word: it was in nobody's hands
        leave("cancelled.")
    say("The arm is loose now. Hold the head with one hand all the time, so that it doesn't fall.", "loose")
    say("Move every joint slowly to both ends, as in the video, until it says done. Don't use force.")
    voice.say("My arm is loose now.", "Hold my head all the time, and move every joint slowly to both ends, until I say that it is done.")
    until = time.time() + float(os.environ.get("ARM_ZERO_MOVE_S") or 900); told = time.time(); short = 0; first = every = float(os.environ.get("ARM_ZERO_REMIND_S") or 25); mark = dict(way); stands = None; spoke = told

    def follow():
        """Every joint read once. The way it went counts on past 4,095, and a number that jumps is no hand."""
        for i in NAME:
            d = ask(i, 2, [56, 2], 2, .025); t = time.time()                             # a lost answer must not cost the end of a move
            if d is None:
                if t - at[i] > 4:
                    leave("the %s servo stopped answering while it was moved." % NAME[i])
                continue
            p = d[0] | d[1] << 8; most = 400 + 4000 * (t - at[i])                       # a hand turns a joint by less than a turn a second
            if abs(apart(p, last[i])) > most:
                again = position(i)
                if abs(apart(again, last[i])) > most + 400:
                    leave("the number of the %s jumped from %d to %d while it was moved. Its servo has to be changed." % (NAME[i], last[i], again))
                p = again
            way[i] += apart(p, last[i]); last[i] = p; at[i] = t; lo[i] = min(lo[i], way[i]); hi[i] = max(hi[i], way[i])
            if hi[i] - lo[i] > gone[i][0] + 4:
                gone[i] = (hi[i] - lo[i], t)

    def all_done():
        say("Every joint is done. Turn the base and the head straight, lay the arm all the way down and take your hands off.\nThen press Enter.", "all_done")
        voice.say("Every joint is done.", "Turn my base and my head straight, and lay my arm all the way down.", HANDS_OFF)

    def not_yet(sentence, more, *aloud):
        """What is wrong with the finish just said. It stands, and is said again, until somebody is at it."""
        nonlocal told, spoke

        def again():
            say(sentence, "again", **more); voice.say(*aloud)
        again(); told = spoke = time.time(); return again

    def entered():
        """Whether the owner says that the arm lies folded: Enter, or the program's `finish`."""
        if JSON:
            word = order()
            if word == "cancel":
                leave("cancelled.")
            return word == "finish"
        return bool(select.select([keys], [], [], 0)[0]) and b"\n" in os.read(keys, 1024)

    while True:
        follow(); voice.go()
        done = [i for i in todo if gone[i][0] >= full[i] or gone[i][0] >= least[i] and time.time() - gone[i][1] > 1.5]
        if done:
            todo = [i for i in todo if i not in done]; told = time.time()
            for i in done:
                say("  %s: done" % NAME[i], "done", joint=NAME[i], left=[NAME[j] for j in todo])
            if todo:
                voice.say(*["%s done." % NAME[i].capitalize() for i in done] + ["Still to move: %s." % names(todo)])
            else:
                stands = all_done; stands(); spoke = time.time()
        if time.time() > until:
            leave("the time is up.")
        if any(abs(way[i] - mark[i]) > 60 for i in NAME):
            mark = dict(way); every = first                    # somebody is at it; to an empty room it repeats itself ever more seldom
            if not todo: told = time.time(); stands = all_done
        if not todo and (time.time() - told > every or time.time() - spoke > 8 * first):   # whoever follows it takes a longer silence for its end
            told = spoke = time.time(); every = min(2 * every, 200); stands()
        if todo and time.time() - told > every:
            told = time.time(); every = min(2 * every, 200); say("  still to move, to both ends: " + ", ".join(NAME[i] for i in todo), "waiting", left=[NAME[i] for i in todo]); voice.say("Still to move: %s." % names(todo))
        if not entered():
            continue
        if todo:
            say("  not yet. Still to move, to both ends: " + ", ".join(NAME[i] for i in todo), "again", why="not_done", left=[NAME[i] for i in todo]); voice.say("Not yet.", "Still to move: %s." % names(todo)); continue
        t = time.time() + 1.5
        while time.time() < t: follow()
        rest = dict(way); t = time.time() + 2
        while time.time() < t: follow()
        log("done was said: " + ", ".join("%s %+d from the start, went %+d to %+d" % (NAME[i], way[i], lo[i], hi[i]) for i in NAME))
        if any(abs(way[i] - rest[i]) > 6 for i in NAME):
            stands = not_yet("Something still moves. Take your hands off the lamp and press Enter again.", dict(why="moving"), "Something still moves.", HANDS_OFF); continue
        seen.update({i: "%d%s (zero %d)" % (last[i], " for %d" % {**FOLD, 5: REST}[i] if i in (2, 3, 5) else "", zero[i]) for i in NAME})
        # All the way down is the lower of its two rests, at the start and now: of 77 factory calibrations nine in ten hands found it again
        # within 22 counts, and all but three within 73. One tooth of the shaft is 164, and a hand presses an arm up to 66 lower than it lies.
        down = {i: min(0, way[i]) for i in FOLD}
        up = [i for i in FOLD if way[i] - down[i] > FOLDED or way[i] - lo[i] > 120]
        if up:
            short += 1
            if short == 5:
                leave("the %s does not come back to its number: %d at the start, %d now." % (NAME[up[0]], now[up[0]], last[up[0]]))
            which = "%s %s not all the way down." % (names(up), "is" if len(up) == 1 else "are")
            stands = not_yet("The arm does not lie as it did at the start: the %s Lay it down, take your hands off and press Enter again." % which, dict(why="not_folded", joint=[NAME[i] for i in up]),
                             "My " + which, "Turn my base and my head straight, and lay my arm all the way down.", HANDS_OFF); continue
        off = {i: apart(now[i] + down[i], FOLD[i]) for i in FOLD}; off = {i: v for i, v in off.items() if abs(v) > FOLDED}
        for i, (a, b) in ends.items():
            low, high = apart(now[i] + lo[i], a), apart(now[i] + hi[i], b); gap = apart(high, low)
            if abs(gap) > 2 * END[i]:
                if min(low, high) <= 0 <= max(low, high):
                    continue                                       # one way lies inside the other: a hand stopped short of an end, here or at the factory
                leave("the two ends of the %s are not as far apart as the factory found them." % NAME[i])
            if abs(apart(low + gap // 2, 0)) > END[i]:
                off[i] = apart(low + gap // 2, 0)
        side = [NAME[i] for i in HOME if abs(apart(last[i] - off.get(i, 0), HOME[i])) > STRAIGHT]
        if side:
            stands = not_yet("The %s is turned to the side. Turn it straight, take your hands off and press Enter again." % " and the ".join(side), dict(why="not_straight", joint=side),
                             "Turn my base and my head straight, and lay my arm all the way down.", HANDS_OFF); continue
        now.update(last); return off


off = by_hand() if WAY else folded_once()
if not off:
    end("%s already read right, so there was nothing to change." % ("All five joints" if WAY else "Both arm joints"), "nothing_to_do"); voice.say("Every joint reads right already.", "Nothing was changed."); voice.finish(); sys.exit(10)
if JSON and order() == "cancel":
    leave("cancelled.")
new = {}
for i, v in sorted(off.items()):
    z = apart(zero[i] + v, 0); new[i] = 1 if z == 0 else -2047 if z == -2048 else z     # 0 is what a new servo has; -2048 does not fit the register
note = "%s: %s" % (time.strftime("%F %T %z"), "; ".join("%s zero %d to %d, folded it read %d for %d" % (NAME[i], zero[i], new[i], now[i], apart(now[i] - off[i], 2048) + 2048) for i in new))
os.makedirs(keep, exist_ok=True)
with open(keep + "/arm-zero.log", "a") as f:
    f.write(note + " (about to be written)\n"); f.flush(); os.fsync(f.fileno())
for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, signal.SIG_IGN)                          # not between the unlock and the lock
at = {i: set_zero(i, new[i]) for i in new}
if any(at[i][0] != new[i] or abs(apart(at[i][1], now[i] - off[i])) > 8 for i in new):
    back = {i: set_zero(i, zero[i])[0] for i in new}
    with open(keep + "/arm-zero.log", "a") as f:
        f.write("  not taken: %s; put back to %s\n" % (at, back))
    why = "%s did not take its new number, and has %s again." % ("The servo" if len(new) == 1 else "A servo", "its old one" if all(back[i] == zero[i] for i in new) else "neither the new nor the old one")
    end(why, "refused", ", tried %s, got %s" % (new, at), why=why, loose=loose()); sys.exit(3)
with open(keep + "/arm-zero.log", "a") as f:
    f.write("  written: %s\n" % ", ".join("%s reads %d" % (NAME[i], at[i][1]) for i in new))
if os.path.exists(keep + "/factory.env"):
    with open(keep + "/factory.env", "a") as f:
        f.write('SERVO_ZERO_SET="%s (arm-zero.sh%s)"\n' % (note, " calibrate" if WAY else ""))
for i in new:
    say("The %s read %d. It reads %d again, as it left the factory." % (NAME[i], now[i], at[i][1]), "set", joint=NAME[i], was=now[i], now=at[i][1])
support("".join(", %s set to %d" % (NAME[i], new[i]) for i in new)); voice.say("My arm reads right again.", "Keep your hands away, I start it now."); voice.finish()
PY
  code=$?; case $code in 0|10) rm -f "$MARK" ;; esac       # both have just seen it folded and still
  if [ -n "$JSON" ]; then case $code in 0|2|3|10) ;; 130) no "cancelled." ;; *) no "The calibration ended by itself ($code)." ;; esac       # those have said why
  else case $code in 0|10|130) ;; *) echo "Please send us a photo of this text." ;; esac; fi
  [ $code = 0 ] || return $code

  if [ -n "$JSON" ]; then echo '{"event": "starting"}'; else
    echo; echo "Now the lamp starts its arm. This takes up to 2 minutes. Please keep your hands away."
  fi
  trap - EXIT; since=$(date '+%F %T'); systemctl reset-failed "$BODY" 2>/dev/null; systemctl start --no-block "$BODY"
  n=0; state=starting
  while [ $n -lt "${ARM_ZERO_WAIT:-150}" ]; do
    sleep 1; n=$((n + 1))
    # It also says it is ready while it waits for a hand at its arm, so its own words count too.
    if journalctl -u "$BODY" --since "$since" --no-pager -o cat 2>/dev/null | grep -qE 'waits for a hand|the arm is not folded'; then state=waits; break; fi
    case $(systemctl is-active "$BODY") in active) [ $state = up ] && [ $((n - f)) -ge 8 ] && break; [ $state = up ] || { state=up; f=$n; } ;; failed) state=failed; break ;; *) state=starting ;; esac
  done
  if [ $state = up ]; then
    if [ -n "$JSON" ]; then echo '{"event": "up"}'; else echo; echo "DONE. The lamp can move its arm again. Please send us a photo of this text."; fi
    [ -z "$WAY" ] || lamp_says "Done." "I can move my arm again."; return 0
  fi
  if [ -n "$JSON" ]; then
    no "The number is set, but the arm did not start ($state)."; [ -z "$WAY" ] || lamp_says "My arm did not start." "Please look at the app."; return 4
  fi
  echo; echo "The number is set, but the arm did not start ($state). Please send us a photo of this text."
  journalctl -u "$BODY" --since "$since" --no-pager -o cat 2>/dev/null | grep -v '^{' | tail -3 | cut -c1-200
  [ -z "$WAY" ] || lamp_says "My arm did not start." "Please look at the screen."
  return 4
}
main "$@"
