#!/usr/bin/env python3
# fan-check.py (HAT v2, as root): the fan spins and follows its speed. The lead, 23 Dec 2026: "need test
# fan, fan speed, cpu stress test, pass, before ship" (01c0's fan stood still at full PWM).
# Drives the fan at 100 %, 50 % and 0 % and counts its tacho at each (PD0 = gpiochip0 line 96, rising
# edges, 2 a turn), then gives the fan back to lamp-fan (or leaves it at 100 % when lamp-fan is not running).
# Limits: 100 % at least 3000 RPM; 50 % between 35 and 65 % of this fan's own 100 % reading, since the fans fitted are not all as
# fast (3620 to 5950 RPM at 100 %, each at 49 to 54 % of that when set to 50 %; the lead, 25 Dec 2026); 0 % at most 300.
# Last line: FAN|PASS|text or FAN|FAIL|text. Exit 0 PASS, 1 FAIL, 2 the fan cannot be driven yet
# (pwm5 not live: the overlay is written at setup and only takes effect after a power cycle).
# pwm0 (2527000) is there without the overlay; only channel 5 refuses to turn on (ENODEV, "can't
# parse pwm device": lamp-d152, 23 Dec), so live means channel 5 takes enable=1.
#   fan-check.py            the check
#   fan-check.py --full     only the fan at 100 % (no check), e.g. for the lead to look at it
#   fan-check.py --live     only whether pwm5 is live: LIVE|yes (exit 0) or LIVE|no (exit 2)
import fcntl, glob, json, os, select, struct, subprocess, sys, time

PWM_CTRL, CH, PERIOD_NS = "2527000", 5, 40000          # hat_fan.py: pwm0 channel 5 (PD5), 25 kHz, inverted
TACHO_CHIP, TACHO_LINE = "/dev/gpiochip0", 96
MANUAL = "/run/lamp-fan.manual"                         # lamp_fan.py's manual speed, {"speed": 0..100}
FULL_MIN, HALF_LOW, HALF_HIGH, OFF_MAX = 3000, 0.35, 0.65, 300
SETTLE_S = {100: 6, 50: 6, 0: 10}                       # spin-up is quick, coasting down is not
COUNT_S = 3.0
FORCE_C = 85.0                                          # lamp_fan.py forces 100 % from this SoC temp


def out(v, text, code):
    print(f"FAN|{v}|{text}", flush=True)
    sys.exit(code)


def soc_c():
    try:
        return int(open("/sys/class/thermal/thermal_zone0/temp").read()) / 1000
    except (OSError, ValueError):
        return None


def chip():
    for p in sorted(glob.glob("/sys/class/pwm/pwmchip*")):
        if PWM_CTRL in os.path.realpath(p):
            return p
    return None


def wr(path, val):
    with open(path, "w") as f:
        f.write(str(val))


def pwm_live(pc):
    """Channel 5 turns on (the pwm5 overlay was read at boot); the fan's duty is left as it was."""
    if not pc:
        return False
    pwm = f"{pc}/pwm{CH}"
    try:
        if not os.path.isdir(pwm):
            wr(f"{pc}/export", CH)
            time.sleep(0.3)
        if open(pwm + "/enable").read().strip() == "1":
            return True
        if open(pwm + "/period").read().strip() == "0":
            wr(pwm + "/period", PERIOD_NS)
        wr(pwm + "/enable", 1)
        return True
    except OSError:
        return False


def lamp_fan_active():
    return subprocess.run(["systemctl", "is-active", "--quiet", "lamp-fan"]).returncode == 0


class Drive:
    """The fan's speed through lamp-fan's manual file when lamp-fan runs, else straight onto pwm5."""

    def __init__(self, pc):
        self.pc, self.svc = pc, lamp_fan_active()
        self.saved = open(MANUAL).read() if os.path.exists(MANUAL) else None

    def set(self, speed):
        if self.svc:
            tmp = MANUAL + ".new"
            wr(tmp, json.dumps({"speed": speed}))
            os.replace(tmp, MANUAL)
            return
        pwm = f"{self.pc}/pwm{CH}"
        if not os.path.isdir(pwm):
            wr(f"{self.pc}/export", CH)
            time.sleep(0.3)
        if open(pwm + "/period").read().strip() != str(PERIOD_NS):
            try:
                wr(pwm + "/enable", 0)
            except OSError:
                pass
            wr(pwm + "/period", PERIOD_NS)
        wr(pwm + "/duty_cycle", PERIOD_NS * (100 - speed) // 100)
        wr(pwm + "/enable", 1)

    def restore(self):
        if self.svc:
            if self.saved is None:
                try:
                    os.remove(MANUAL)
                except FileNotFoundError:
                    pass
            else:
                wr(MANUAL, self.saved)
        else:
            self.set(100)   # nothing else drives it: leave it cooling


def iowr(nr, size):
    return (3 << 30) | (size << 16) | (0xB4 << 8) | nr


def tacho_open():
    """The tacho line with rising-edge events, or None when another program holds it."""
    req = bytearray(592)                                  # struct gpio_v2_line_request
    struct.pack_into("<I", req, 0, TACHO_LINE)
    struct.pack_into("32s", req, 256, b"fan-check")              # consumer
    struct.pack_into("<Q", req, 288, (1 << 2) | (1 << 4) | (1 << 8))   # input, rising edge, pull-up
    struct.pack_into("<I", req, 560, 1)
    struct.pack_into("<I", req, 564, 256)                 # event buffer
    fd = os.open(TACHO_CHIP, os.O_RDWR)
    try:
        fcntl.ioctl(fd, iowr(0x07, 592), req)
    except OSError:
        return None
    finally:
        os.close(fd)
    lfd = struct.unpack_from("<i", req, 588)[0]
    os.set_blocking(lfd, False)
    return lfd


def lamp_names():
    """The names lampOS goes by on this lamp (units, folders, bus): what ../lamp-names.sh says."""
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "lamp-names.sh")
    said = subprocess.run(["bash", at], stdout=subprocess.PIPE, universal_newlines=True)
    if said.returncode:
        sys.exit("lamp-names.sh does not say which lampOS this lamp has (its reason is above): copy the kit again")
    return dict(line.split("=", 1) for line in said.stdout.splitlines())


def holder():
    """The program that has the tacho line now, as the kernel names it."""
    try:
        fd = os.open(TACHO_CHIP, os.O_RDWR)
        try:
            info = bytearray(72); struct.pack_into("<I", info, 0, TACHO_LINE)
            fcntl.ioctl(fd, 0xC048B402, info)   # GPIO_GET_LINEINFO: offset, flags, name[32], consumer[32]
        finally:
            os.close(fd)
        return bytes(info[40:72]).split(b"\0")[0].decode(errors="replace") or "another program"
    except OSError:
        return "another program"


def rpm_tacho(lfd):
    while select.select([lfd], [], [], 0)[0]:              # drop what came in while it settled
        os.read(lfd, 48 * 256)
    n, end = 0, time.monotonic() + COUNT_S
    while (left := end - time.monotonic()) > 0:
        if select.select([lfd], [], [], left)[0]:
            n += len(os.read(lfd, 48 * 256)) // 48     # struct gpio_v2_line_event is 48 bytes
    return round(n * 30 / COUNT_S)                         # 2 pulses a turn


def rpm_service():
    """lamp-fan's own reading when it holds the tacho (null when its tacho did not open)."""
    try:
        r = json.load(open("/run/lamp-fan.json")).get("rpm")
        return None if r is None else int(r)
    except (OSError, ValueError, AttributeError):
        return None


def main():
    pc = chip()
    live = pwm_live(pc)
    if "--live" in sys.argv[1:]:
        print(f"LIVE|{'yes' if live else 'no'}", flush=True)
        sys.exit(0 if live else 2)
    if not live:
        # the fan still turns, at full speed, with no PWM on its line (lamp-d152: 4510 RPM): only its speed is not
        # set, so say how fast it turns
        lfd = tacho_open()
        turns = "tacho held by another program" if lfd is None else f"the fan turns at {rpm_tacho(lfd)} RPM, full speed with no PWM"
        out("FAIL", "the fan's speed cannot be set yet, pwm5 not live (" + ("no pwm0 at 2527000" if not pc else "channel 5 refuses to turn on") +
            f"; {turns}): the pwm5 overlay takes effect only after it is in /boot/orangepiEnv.txt and the lamp powers off and on", 2)
    drive = Drive(pc)
    if "--full" in sys.argv[1:]:
        drive.set(100)
        out("PASS", f"fan held at 100 % ({'lamp-fan manual' if drive.svc else 'pwm5 by hand'}); SoC {soc_c()} C", 0)
    lfd = tacho_open()
    how = "tacho PD0" if lfd is not None else "lamp-fan's tacho"
    got = {}
    try:
        for speed in (100, 50, 0):
            drive.set(speed)
            time.sleep(SETTLE_S[speed])
            if lfd is not None:
                got[speed] = rpm_tacho(lfd)
            else:
                time.sleep(COUNT_S)
                got[speed] = rpm_service()
            print(f"fan {speed} %: {got[speed]} RPM ({how}); SoC {soc_c()} C", flush=True)
    except OSError as e:
        out("FAIL", f"the fan could not be driven: {e}", 1)
    finally:
        try:
            drive.restore()
        except OSError:
            pass
        if lfd is not None:
            os.close(lfd)
    full, half, off = got[100], got[50], got[0]
    print(f"RPM|{full}|{half}|{off}", flush=True)      # factory-run.sh: FAN_RPM_100/50/0 for the record and the API
    if None in (full, half, off):
        who = holder()
        out("FAIL", f"no tacho reading: the tacho line is held by {who}" + (
            f", which still has v1's pins on this HAT v2 lamp: factory env writes v2's, and hatv2/hatv2-setup.sh; for the reading alone "
            f"stop {lamp_names()['PRE']}-controls and start it again after" if "controls" in who else " and lamp-fan has no reading"), 1)
    t = soc_c()
    bad = []
    if full < FULL_MIN:
        bad.append(f"100 % gave {full} RPM (needs {FULL_MIN}): " + ("the fan does not turn" if full < OFF_MAX else "too slow"))
    if not HALF_LOW * full <= half <= HALF_HIGH * full:
        bad.append(f"50 % gave {half} RPM (needs {HALF_LOW * full:.0f}-{HALF_HIGH * full:.0f}, 35 to 65 % of its {full}): the speed does not follow the PWM")
    if off > OFF_MAX:
        bad.append(f"0 % gave {off} RPM (needs at most {OFF_MAX})"
                   + (f": SoC {t} C, lamp-fan forces 100 % from {FORCE_C:.0f} C" if drive.svc and t and t >= FORCE_C else
                      ": the fan does not stop, PWM not reaching it?"))
    text = f"100 % {full} RPM, 50 % {half} RPM, 0 % {off} RPM ({how}, {'through lamp-fan' if drive.svc else 'pwm5 by hand'})"
    out("FAIL" if bad else "PASS", text + ("; " + "; ".join(bad) if bad else ""), 1 if bad else 0)


main()
