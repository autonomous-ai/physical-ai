#!/bin/bash
# arm-zero.sh — for a lamp whose arm lies folded as it should while the lamp says it is bent back too far: the shoulder or the
# elbow servo then reads a quarter turn off its folded number. This sets that one servo's stored zero, so that the folded arm
# reads its number again, and starts the lamp's body program. Its owner can run it alone, logged in to the lamp:
#
#   curl -fsSL URL-OF-THIS-FILE | sudo bash
#
# It asks one question. It changes nothing unless all of this holds: no update is under way, all five servos answer and stand
# still with their torque off, the head lies on its stop, exactly one arm joint is off, by a quarter turn (within 5 degrees), and
# the other one reads folded. The number before is kept in /var/lib/lamp-test/arm-zero.log and in the lamp's factory record, and is
# written back when the new one does not read right. The numbers in lamp.env (--folded-arm, --stand) are never touched.
#
# Exit: 0 set, and the body started; 10 both joints already read right; anything else: not set, or set but the arm did not start.
# For tools/arm-zero-test.py: LAMP_ROOT is a folder standing for /, ARM_ZERO_PORT the servo port, ARM_ZERO_TTY the keyboard.

# All in one function, called on the last line: a download that breaks off runs nothing.
main() {
  local X PORT TTY ENVF f u n said code since state
  X=${LAMP_ROOT:-}; PORT=${ARM_ZERO_PORT:-/dev/ttyACM0}; TTY=${ARM_ZERO_TTY:-/dev/tty}
  [ -n "$X" ] || [ "$(id -u)" = 0 ] || { echo "Please paste the whole line, with sudo in it."; return 2; }
  if [ -f "$X/etc/pai/body/lamp.env" ]; then BODY=pai-body; ENVF=$X/etc/pai/body/lamp.env
  else BODY=lamp-body; ENVF=$X/etc/lampOS/body/lamp.env; fi
  [ -f "$ENVF" ] && [ -c "$PORT" ] || { echo "This is not a lamp, or its servos are not connected. Nothing was changed."; return 2; }
  for f in journal self migration-active; do
    [ ! -e "$X/var/lib/lampos-update/$f.json" ] || { echo "The lamp is updating itself. Please try again in 15 minutes. Nothing was changed."; return 2; }
  done
  for u in lamp-update-apply lamp-product-migration factory-run servo-bench servo-bench-loop wire-test; do
    case $(systemctl is-active "$u.service" 2>/dev/null) in active|activating) echo "The lamp is busy ($u). Please try again in 15 minutes. Nothing was changed."; return 2 ;; esac
  done

  echo
  echo "The arm must lie folded all the way down, with nothing in its way."
  { : < "$TTY"; } 2>/dev/null || { echo "Please log in to the lamp first and paste the line there. Nothing was changed."; return 2; }
  printf 'Is it folded, and are your hands off the lamp? Type yes and press Enter: '
  read -r said < "$TTY"; echo
  case $said in y|Y|yes|Yes|YES) ;; *) echo "Nothing was changed. Run it again once the arm is folded."; return 2 ;; esac

  # From here on a lost connection or Ctrl-C must not leave the lamp half way: the body is started again whatever happens. BODY is
  # not local, as this runs once main has returned.
  trap '' HUP PIPE; trap 'echo; echo "Stopped. You can run it again at any time."; exit 130' INT TERM
  trap 'systemctl reset-failed "$BODY" 2>/dev/null; systemctl start --no-block "$BODY"' EXIT
  systemctl stop "$BODY"
  n=0; while fuser "$PORT" >/dev/null 2>&1; do n=$((n + 1)); [ $n -lt 40 ] || { echo "The lamp's arm program did not stop. Nothing was changed."; return 2; }; sleep .25; done

  ARM_X=$X ARM_PORT=$PORT ARM_ENV=$ENVF python3 - <<'PY'
import json, os, re, select, signal, subprocess, sys, termios, time

X, PORT, ENVF = os.environ["ARM_X"], os.environ["ARM_PORT"], os.environ["ARM_ENV"]
NAME = {1: "base", 2: "shoulder", 3: "elbow", 4: "wrist", 5: "head"}
QUARTER, WITHIN = 1024, 57       # a quarter turn, and how far from one a joint may be: 57 counts are 5 degrees
FOLDED = 80                      # so near its folded number a joint is folded, as the body program itself takes it (FOUND_SLACK)
HEAD = 150                       # and the head this near its own: on its stop
seen = {}


def say(text):
    try:
        print(text, flush=True)
    except OSError:
        pass                     # the connection is gone: go on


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
    say("\nFor support: " + ", ".join(["build %s" % build, "%s starts in 48 hours" % starts] + ["%s %s" % (NAME[i], v) for i, v in sorted(seen.items())]) + extra)


def leave(why):
    say("Nothing was changed: " + why); support(); sys.exit(2)


for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, lambda *_: os._exit(130))                # Ctrl-C: the script around this one says it, and starts the body


poses = re.findall(r"^BODY_POSES=(.*)", open(ENVF).read(), re.M)
home = re.search(r"--home (\d+),(\d+),(\d+)(?!\d)", poses[-1]) if poses else None
arm = re.search(r"--folded-arm (\d+),(\d+)(?!\d)", poses[-1]) if poses else None
if not home or not arm:
    leave("the lamp has no folded numbers of its own.")
FOLD = {2: int(arm.group(1)), 3: int(arm.group(2))}; REST = int(home.group(1))
if any(abs(v - 2048) > 100 for v in FOLD.values()):
    leave("the lamp's folded numbers (%d, %d) are not the factory's." % (FOLD[2], FOLD[3]))

fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = t[1] = t[3] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL
t[4] = t[5] = getattr(termios, "B1000000", termios.B38400); termios.tcsetattr(fd, termios.TCSANOW, t)


def ask(i, inst, params, n):
    """One packet to servo i and its answer's n bytes, None unless it is that servo's, whole and with a right checksum."""
    pkt = [0xFF, 0xFF, i, len(params) + 2, inst] + params
    termios.tcflush(fd, termios.TCIFLUSH); os.write(fd, bytes(pkt + [~sum(pkt[2:]) & 0xFF]))
    buf, end = b"", time.time() + .1
    while time.time() < end:
        if select.select([fd], [], [], .02)[0]:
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
    for _ in range(3):
        if ask(i, 3, [addr] + list(vals), 0) is not None:
            return True
    return False


def position(i): return sorted(read(i, 56, 2) for _ in range(5))[2]
def signed(v): return -(v & 0x7FF) if v & 0x800 else v
def stored(i): return signed(sorted(read(i, 31, 2) for _ in range(3))[1])
def apart(a, b): return (a - b + 2048) % 4096 - 2048


def set_zero(i, zero):
    """The servo's stored zero: unlock, write, lock. Then what it says itself."""
    v = 0x800 | -zero if zero < 0 else zero
    write(i, 55, 0); write(i, 31, v & 0xFF, v >> 8); write(i, 55, 1); time.sleep(.1)
    return stored(i), position(i)


for i in NAME:
    read(i, 40, 1)               # all five are there, before anything is let go
for _ in range(3):
    for i in NAME:
        write(i, 40, 0)
    if not any(read(i, 40, 1) for i in NAME):
        break
else:
    leave("a servo did not let go.")
time.sleep(1.5)
before = {i: position(i) for i in NAME}; time.sleep(2); now = {i: position(i) for i in NAME}
zero = {i: stored(i) for i in NAME}
seen.update({i: "%d%s (zero %d)" % (now[i], " for %d" % {**FOLD, 5: REST}[i] if i in (2, 3, 5) else "", zero[i]) for i in NAME})
moved = [NAME[i] for i in NAME if abs(apart(now[i], before[i])) > 6]
if moved:
    leave("the %s was moving. Keep your hands off the lamp and run it again." % " and the ".join(moved))
if abs(apart(now[5], REST)) > HEAD:
    leave("the head does not lie in its folded place. Lay it down as in the photo and run it again.")
off = {i: apart(now[i], FOLD[i]) for i in FOLD}
turned = [i for i in off if abs(abs(off[i]) - QUARTER) <= WITHIN]; right = [i for i in off if abs(off[i]) <= FOLDED]
if len(right) == 2:
    say("Both arm joints already read right, so there was nothing to change."); support(); sys.exit(10)
if len(turned) != 1 or len(right) != 1:
    leave("the arm does not read as one that lies folded with one joint a quarter turn off. Press it gently all the way down and run it again.")

i = turned[0]; new = apart((now[i] + zero[i]) % 4096, FOLD[i])
new = 1 if new == 0 else -2047 if new == -2048 else new       # 0 is what a new servo has; -2048 does not fit the register
note = "%s: %s zero %d to %d, folded it read %d for %d" % (time.strftime("%F %T %z"), NAME[i], zero[i], new, now[i], FOLD[i])
keep = X + "/var/lib/lamp-test"; os.makedirs(keep, exist_ok=True)
with open(keep + "/arm-zero.log", "a") as f:
    f.write(note + " (about to be written)\n"); f.flush(); os.fsync(f.fileno())
for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, signal.SIG_IGN)                          # not between the unlock and the lock
said, at = set_zero(i, new)
if said != new or abs(apart(at, FOLD[i])) > 8:
    back, _ = set_zero(i, zero[i])
    with open(keep + "/arm-zero.log", "a") as f:
        f.write("  not taken: the servo said %s and read %s; put back to %s\n" % (said, at, back))
    say("The servo did not take its new number, and has %s again." % ("its old one" if back == zero[i] else "neither the new nor the old one"))
    support(", tried %d, said %d at %d" % (new, said, at)); sys.exit(3)
with open(keep + "/arm-zero.log", "a") as f:
    f.write("  written: it reads %d\n" % at)
if os.path.exists(keep + "/factory.env"):
    with open(keep + "/factory.env", "a") as f:
        f.write('SERVO_ZERO_SET="%s (arm-zero.sh)"\n' % note)
say("The %s read %d. It reads %d again, as it left the factory." % (NAME[i], now[i], at))
support(", %s set to %d" % (NAME[i], new))
PY
  code=$?
  case $code in 0) ;; 10|130) return $code ;; *) echo "Please send us a photo of this text."; return $code ;; esac

  echo
  echo "Now the lamp starts its arm. This takes up to 2 minutes. Please keep your hands away."
  trap - EXIT; since=$(date '+%F %T'); systemctl reset-failed "$BODY" 2>/dev/null; systemctl start --no-block "$BODY"
  n=0; state=starting
  while [ $n -lt "${ARM_ZERO_WAIT:-150}" ]; do
    sleep 1; n=$((n + 1))
    # It also says it is ready while it waits for a hand at its arm, so its own words count too.
    if journalctl -u "$BODY" --since "$since" --no-pager -o cat 2>/dev/null | grep -qE 'waits for a hand|the arm is not folded'; then state=waits; break; fi
    case $(systemctl is-active "$BODY") in active) [ $state = up ] && [ $((n - f)) -ge 8 ] && break; [ $state = up ] || { state=up; f=$n; } ;; failed) state=failed; break ;; *) state=starting ;; esac
  done
  if [ $state = up ]; then
    echo; echo "DONE. The lamp can move its arm again. Please send us a photo of this text."; return 0
  fi
  echo; echo "The number is set, but the arm did not start ($state). Please send us a photo of this text."
  journalctl -u "$BODY" --since "$since" --no-pager -o cat 2>/dev/null | grep -v '^{' | tail -3 | cut -c1-200
  return 4
}
main "$@"
