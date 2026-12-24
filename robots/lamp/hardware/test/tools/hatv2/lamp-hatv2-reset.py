#!/usr/bin/env python3
"""lamp-hatv2-reset: HAT v2's reset button for lampOS, until lampOS reads buttons on gpiochip1 (#9865).

BT_3 (PL5, gpiochip1 line 5; R18 pulls it up to 3.3 V, LOW = pressed) does what v1's reset does
under lampOS: held 5 s or more and let go, on a set-up lamp, a factory reset. lampOS does it on v1 as
lamp-controls ("reset held ... and let go") and lamp-setup watch-reset; this does it as
factory-run.sh's RESET=yes does, the reset proven on the bench: the updater and the lamp's parts stopped
first, then lamp-setup reset-now in a unit of its own (lamp-setup-wipe), which wipes the person's data and
starts setup again.

As lamp-controls does, a button read pressed through its first second resets nothing until this starts
again (a stuck or shorted line), and a press counts after 30 ms each way. A lamp not set up has nothing
to reset (as on v1, where lampOS's reset unit does not run then): the press is only logged.
--dry-run logs what it would do and resets nothing.
"""
import argparse
import os
import signal
import subprocess
import sys
import time

CHIP, LINE = "gpiochip1", 5            # BT_3 = PL5
HOLD_S = 5.0                           # lampOS's reset: held 5 s and let go
DEBOUNCE_S = 0.03
POLL_S = 0.01
SET_UP = "/var/lib/lampos-setup/done"
RENAMED = "/etc/systemd/system/pai.target"    # a unit file: the renamed lampOS (the updater's own test)
PLAN = "/etc/lampOS/setup/reset-plan.json"
SETUP_BIN = "/opt/lampOS/setup/current/lamp-setup"
# lampOS's updater, and what is there while it works: a switch of the product or of itself, or the rename.
UPDATER = "lamp-update.service"
UNDER_WAY = [f"/var/lib/lampos-update/{name}.json" for name in ("journal", "self", "migration-active")]
UPDATE_WAIT_S = 180.0


def log(message):
    print(f"lamp-hatv2-reset: {message}", flush=True)


def request_line():
    import gpiod  # python3-libgpiod 1.6
    while True:
        try:
            line = gpiod.Chip(CHIP).get_line(LINE)
            flags = getattr(gpiod, "LINE_REQ_FLAG_BIAS_PULL_UP", 0)
            line.request(consumer="lamp-hatv2-reset", type=gpiod.LINE_REQ_DIR_IN, flags=flags)
            return line
        except OSError as error:       # held by a factory run's input check: wait for it
            log(f"BT_3 (chip 1 line {LINE}) not free yet: {error}; trying again in 2 s")
            time.sleep(2)


def hold_updater():
    """The updater stopped before the parts, as the product's own reset stops it with them: a voice that does not run is a quiet
    moment to it, in which it begins a waiting switch, and parts that stop in the minute after one read as unwell, which refuses
    that build for good. A switch under way is let finish, for three minutes at most, as the person has asked for a reset; the
    product's own waits for none. Whether it ran, to be started again after."""
    ran = subprocess.run(["systemctl", "is-active", "--quiet", UPDATER]).returncode == 0
    if not ran:
        return False
    end = time.monotonic() + UPDATE_WAIT_S
    while time.monotonic() < end:
        busy = [path for path in UNDER_WAY if os.path.exists(path)]
        if not busy:
            subprocess.run(["systemctl", "stop", UPDATER])
            if not any(os.path.exists(path) for path in UNDER_WAY):
                return True
            subprocess.run(["systemctl", "start", UPDATER])     # it had just begun: started again to finish
        log(f"lampOS is updating itself ({', '.join(os.path.basename(path) for path in busy) or 'just begun'}): waiting")
        time.sleep(5)
    subprocess.run(["systemctl", "stop", UPDATER])
    return True


def renamed():
    return os.path.isfile(RENAMED) and not os.path.islink(RENAMED)


def reset(dry_run):
    if not os.path.exists(SET_UP):
        log("held 5 s and let go, but this lamp is not set up: nothing to reset")
        return
    if dry_run:
        log("held 5 s and let go: a factory reset would start now (--dry-run: nothing done)")
        return
    if renamed():
        # the renamed lampOS reads BT_3 itself, and lamp-setup is gone: stopping the lamp here would only leave it off
        log("held 5 s and let go: this lamp runs the renamed lampOS, whose own Controls resets it: nothing done here")
        return
    log("held 5 s and let go: factory reset, the updater and the lamp stopped first")
    updater = hold_updater()
    if renamed():
        log("lampOS renamed itself meanwhile, and its own Controls resets it: nothing done here")
        if updater:
            subprocess.run(["systemctl", "start", UPDATER])
        return
    parts = subprocess.run(["systemctl", "show", "-p", "ConsistsOf", "--value", "lampos.target"],
                           capture_output=True, text=True).stdout.split()
    stopped = subprocess.run(["systemctl", "stop", "lampos-setup-done.path"]).returncode == 0 and \
        subprocess.run(["systemctl", "stop", "lampos.target", *parts]).returncode == 0
    if not stopped:
        log("the lamp could not be stopped: no reset")
        if updater:
            subprocess.run(["systemctl", "start", UPDATER])
        return
    started = subprocess.run(["systemd-run", "--no-block", "--collect", "--unit=lamp-setup-wipe",
                              "--property=Type=oneshot", SETUP_BIN, "reset-now", "--plan", PLAN,
                              "--enable"]).returncode == 0
    # Only a boot starts this path unit again, and the reset does not reboot: a lamp set up again without being unplugged
    # had no voice, body or app (23 Dec). Started once the wipe is over, it waits for the next set-up's marker; after a
    # wipe that did not start, it brings the lamp back. The updater with it, if it ran: the reset starts only what it stopped.
    subprocess.run(["systemd-run", "--collect", "--on-active=180", "--unit=lamp-hatv2-path-again",
                    "/usr/bin/systemctl", "start", "lampos-setup-done.path"] + ([UPDATER] if updater else []))
    log("lamp-setup reset-now started (lamp-setup-wipe)" if started else "lamp-setup reset-now could not start")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    line = request_line()
    began = time.monotonic()
    stable = line.get_value() == 0     # True: pressed
    candidate, since = stable, began
    refused = False
    pressed_at = began if stable else None
    log(f"BT_3 on chip 1 line {LINE}: {'pressed' if stable else 'free'} at start"
        f"{' (--dry-run)' if args.dry_run else ''}")
    while True:
        now = time.monotonic()
        pressed = line.get_value() == 0
        if pressed != candidate:
            candidate, since = pressed, now
        elif pressed != stable and now - since >= DEBOUNCE_S:
            stable = pressed
            if pressed:
                pressed_at = now
                log("pressed")
            else:
                held = now - pressed_at if pressed_at is not None else 0.0
                if refused:
                    log(f"let go after {held:.1f} s; it was pressed through its first second, so nothing resets until this starts again")
                elif held >= HOLD_S:
                    reset(args.dry_run)
                else:
                    log(f"let go after {held:.1f} s: under {HOLD_S:.0f} s, nothing")
                pressed_at = None
        if not refused and stable and pressed_at == began and now - began >= 1.0:
            refused = True
            log("pressed through its first second: no reset until this starts again")
        time.sleep(POLL_S)


if __name__ == "__main__":
    main()
