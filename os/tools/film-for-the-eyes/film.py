#!/usr/bin/env python3
"""A film in the camera's place, on a test lamp, for everything behind the camera to be tried on pictures whose truth is known.

**It measures the lamp by a film, not a room,** and is called so beside every number. It is no part of a lamp: this file and the one changed line in `pai-eyes` beside it stay on this
branch and are never joined into Brain v3.

**How it gets in.** `pai-eyes` starts `/usr/bin/rpicam-vid` as a child where the robot file says `driver = "rpicam"`, and takes whole JPEGs from its pipe
(`crates/camera/src/rpicam.rs`). Our lamps have no such program. `start` puts this file at that place and a copy of the lamp's robot file over its own, for the eyes' unit alone, by a
drop-in in `/run`, which a restart of the lamp takes away. All behind the pipe is what runs with the lens.

**The privacy slide wins.** Whoever shuts the lamp's sight ends this child with it, as a camera's. It is started anew each time the camera opens, so where the film is comes from the clock
and not from it: a film goes on while nobody looks, as a room does. Before its beginning the first picture stands, behind its end the last, until `stop`.

**A memory of its own.** Nobody behind the eyes knows of a film, so what they write of it must not come among what people have lived with. `memory` lays a new folder over every place
in PLACES, for every unit `pai-*` at once and in `/run` only: a restart of the lamp, even a pulled plug, brings the lamp back on its own memory. `start` looks at each running program for
itself, by what the kernel says of its mounts, and **refuses** if one of them has a place outside the film's folder, or may write to a place that is on neither list: what nobody has
thought of counts as a no. It looks again every ten seconds, and a no then ends the film. The people's own places are summed before and behind, and have to be the same to the byte.

**What the record knows.** `test/film`, once a second: which film, its checksum, its rate, where it is, and on the bus's own clock when its first picture was due and when it went out.
`camera/image` says nothing of it.

**What it can't show.** Without `--window` the picture doesn't turn with the head. Whoever stands in the middle stays there; after somebody at the side the head turns on to its stop, as they never come nearer to the middle.
A film 720 high is a lens that sees less above and below, and the head takes a face for further up or down than it is, by a third.

**With `--window` it does** (`crates/eyes/examples/film_window.rs`, built for the lamp): of a larger film the eyes get the piece that the joints say the lens would see. Begin it with the head straight: the film's
middle lies where the head points then. A film in a window has a fixed eye, no depth, and its rim: what the lamp does at the edge of the film is no fault of the lamp. And base and head really turn: the room is empty, or people there know.

    film.py make IN OUT.mjpeg [--height 960 | --window] [--whole]
                                       on a computer, with ffmpeg: 1280 by 720 at the film's own rate, 30 a second at most, and OUT.json beside it. `--window`: 2088 by 876, for `start --window`.
                                       A film of another shape loses its rim, of a 4:3 one a quarter of its height; `--whole` keeps all of it, with black beside it, and everybody smaller
    film.py places                     the two lists
    film.py look                       on the lamp, as root, at any time: what of it would hinder a film; changes nothing

    On the test lamp, as root, in this order:
    film.py memory FOLDER              a new folder for the films: stops the lamp, sums the people's places, lays the folder over them, starts the lamp
    film.py start FOLDER OUT.mjpeg [--in SECONDS] [--eyes PATH] [--window PATH] [--bus PATH]
                                       it stays and says test/film till Ctrl-C or `stop`; as many films as you like
    film.py stop                       the lens again, and the people's places summed again
    systemctl reboot, then
    film.py home FOLDER                sees that nobody is on the films' folder any more and that the lens is open; then whoever made the folder removes it:
                                       between the last film and the restart the lens wrote into it what it saw of the room
    film.py --test
"""
import argparse
import fractions
import hashlib
import json
import mmap
import os
import pathlib
import re
import signal
import stat
import subprocess
import sys
import tempfile
import time

# What the lamp's own pai-eyes asks an `rpicam` camera for. The lens gives 1280 by 960: a film of that height needs the eyes of this branch (`--eyes`).
WIDTH, HEIGHT, LENS, MOST = 1280, 720, 960, 30
# How far the gaze turns (480 and 120 counts, `pai-body.service`) beyond such a picture, by what the eyes hold a picture for (`head_settle::CAMERA_TURN`).
TURNING = (2088, 876)
CHILD = pathlib.Path("/usr/bin/rpicam-vid")
ROBOT, WORDS = pathlib.Path("/etc/pai/robot.toml"), pathlib.Path("/etc/pai/ROBOT.md")
NOW = pathlib.Path("/run/pai-film")
UNITS = pathlib.Path("/run/systemd/system")
FILM_IN, MEMORY_IN = UNITS / "pai-eyes.service.d/film.conf", UNITS / "pai-.service.d/film-memory.conf"
# What a drop-in can say to a unit in /etc, and a mask in /run can't: not now.
KEPT_OFF = [UNITS / f"{name}.service.d/film-off.conf" for name in ("pai-tasks", "pai-services")]
# A skill's line to the owner's phone ("somebody was at your desk") is never to come out of a film.
NO_TEXTS = UNITS / "pai-cloud.service.d/film-no-texts.conf"
EYES = "/opt/pai/eyes/current/pai-eyes"
TOPIC = "test/film"

CAMERA_OPEN = "camera open, "

# Every place under /var/lib that a reset wipes (crates/setup/fixtures/reset-plan-product.json), whole folders: what a person leaves on a lamp. `test` holds the two against each other.
PLACES = {
    "/var/lib/pai-eyes": "pai-eyes: faces, voices of their owners, who came when, the recordings of a check",
    "/var/lib/pai-seen": "pai-seen: what somebody does, held between two looks",
    "/var/lib/pai-thought": "pai-thought: moments kept with their pictures, feelings, laid pictures",
    "/var/lib/pai-memory": "pai-memory: the pages, each day's record, what was said",
    "/var/lib/pai-control": "pai-control: who may ask the lamp, notes and sounds of apps",
    "/var/lib/pai-cloud": "pai-cloud: reports that wait to be sent",
    "/var/lib/pai-services": "pai-services: linked accounts",
    "/var/lib/pai-tasks": "pai-tasks: errands and their results",
    "/var/lib/pai-schedule": "pai-schedule: alarms and reminders",
    "/var/lib/pai-skills-state": "pai-skills: what each skill keeps",
    "/var/lib/pai/skills-dev": "skills made on the lamp",
    "/var/lib/pai-bridge": "pai-bridge: apps of a developer",
    "/var/lib/pai-npu": "pai-npu: models an app has brought",
    "/var/lib/pai-gate": "pai-gate: what was held back",
    "/var/lib/pai-speak": "pai-speak: the sound of its own fixed lines",
    "/var/lib/pai-output-caps": "pai-sound: how loud it may be",
    "/var/lib/pai-policy": "rules somebody has set",
    "/var/lib/pai-peek": "the old monitor's turns",
    "/var/lib/pai-acts": "acts somebody has brought",
    "/var/lib/pai/voice": "talks, words of the day, sounds of calls",
    "/var/lib/pai/consent": "what somebody has said yes to",
    "/var/lib/pai/light": "the person's light, and whether the lamp may see and hear",
}
# What a reset leaves standing: it says nothing of anybody.
OWN = {
    "/var/lib/pai-body": "pai-body: how far each joint may go on this lamp, and its load",
    "/var/lib/pai-phonon": "pai-phonon: the voice's model",
    "/var/lib/pai-selftest": "pai-selftest: whether the parts work",
    "/var/lib/pai-setup": "pai-setup: that the lamp is set up",
    "/var/lib/pai-locks": "locks",
    "/var/lib/lampos-update": "lamp-update: which build this is",
    "/var/lib/pai-apps-staging": "an app on its way in",
    "/var/lib/pai-apps-state": "which apps are in",
    "/var/lib/pai/skills": "skills from the store",
    "/var/lib/private": "systemd's own folder",
    "/opt/pai/apps": "the apps' programs",
    "/etc/pai/voice/own": "pai-speak: a voice somebody has a key for. No film writes there, and it is summed with the people's places",
    "/tmp": "for a moment",
    "/var/tmp": "for a moment",
}
# Taken over into the films' folder, else the lamp would look at a film with less than it was allowed to in the room.
CARRIED = ("/var/lib/pai/consent", "/var/lib/pai/light/privacy.json")
# What the parts hold in memory across a stop. A restart of the lamp empties it.
HELD = ("pai-bus", "pai-eyes-kept", "pai-eyes-image", "pai-eyes-camera", "pai-voice", "pai-attachments")
# Nothing leaves the lamp by mail or message while a film runs.
OFF = ("pai-tasks", "pai-services", "hermes", "openclaw", "harness")
IN_MEMORY = {"tmpfs", "ramfs", "devtmpfs", "proc", "sysfs", "cgroup2", "cgroup", "devpts", "mqueue", "debugfs", "tracefs", "securityfs", "configfs", "bpf", "pstore", "fusectl", "hugetlbfs", "autofs", "nsfs", "binfmt_misc", "efivarfs"}


def frames_of(data):
    """Where each picture begins and ends. A marker never stands inside one's own data."""
    at, found = data.find(b"\xff\xd8"), []
    while at >= 0:
        end = data.find(b"\xff\xd9", at)
        if end < 0:
            break
        found.append((at, end + 2))
        at = data.find(b"\xff\xd8", end + 2)
    return found


def beside(film):
    return pathlib.Path(film).with_suffix(".json")


def rate_of(source):
    """The film's own, as lips need it. Above MOST every picture would be more than the lens gives, so there it is MOST."""
    told = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=avg_frame_rate", "-of", "csv=p=0", str(source)], check=True, capture_output=True, text=True)
    count, _, of = told.stdout.strip().strip(",").partition("/")
    rate = fractions.Fraction(int(count), int(of or 1)).limit_denominator(1001)
    return min(rate, fractions.Fraction(MOST))


def make(source, out, width=WIDTH, height=HEIGHT, keep=False):
    out = pathlib.Path(out)
    if out.suffix != ".mjpeg":
        raise SystemExit("the film's name ends in .mjpeg")
    rate = rate_of(source)
    fits = f"decrease,pad={width}:{height}:-1:-1,setsar=1" if keep else f"increase,crop={width}:{height}"
    whole = f"fps={rate},scale={width}:{height}:force_original_aspect_ratio={fits}"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(source), "-an", "-map_metadata", "-1", "-vf", whole, "-pix_fmt", "yuvj422p", "-q:v", "4", "-f", "mjpeg", str(out)], check=True)
    data = out.read_bytes()
    frames = frames_of(data)
    if not frames:
        raise SystemExit("no picture in it")
    about = {"width": width, "height": height, "rate": [rate.numerator, rate.denominator], "sha256": hashlib.sha256(data).hexdigest(), "frames": frames}
    beside(out).write_text(json.dumps(about))
    return about


def bus_us():
    """The bus's clock (`pai_ipc::monotonic_us`). Nobody sets it, so a film never jumps."""
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000


def place(now_us, start_us, rate, count):
    """Which picture stands at that moment."""
    return min(max((now_us - start_us) * rate[0] // (rate[1] * 1_000_000), 0), count - 1)


def next_us(now_us, start_us, rate, count):
    """When the next one is due: on the film's own beat, and where a picture stands, once in a picture's time."""
    each = rate[1] * 1_000_000 / rate[0]
    if now_us < start_us:
        return min(start_us, now_us + each)
    beat = (now_us - start_us) * rate[0] // (rate[1] * 1_000_000) + 1
    return start_us + -(-beat * rate[1] * 1_000_000 // rate[0]) if beat < count else now_us + each


def said(film, about, start_us, now_us, went=()):
    """`went`: the first picture of the film that went out at each opening of the camera, [which, when]."""
    seconds = len(about["frames"]) * about["rate"][1] / about["rate"][0]
    at = (now_us - start_us) / 1_000_000
    return {"film": pathlib.Path(film).stem, "sha256": about["sha256"], "rate": about["rate"], "start_us": start_us, "seconds": round(seconds, 2), "at_s": round(at, 2),
            "state": "waits" if at < 0 else "ended" if at >= seconds else "runs", "went_out": [{"picture": which, "at_us": when} for which, when in went]}


def child(arguments, now=NOW, out=None, clock=bus_us, sleep=time.sleep, most=None):
    """In the camera's place: pictures on stdout, until whoever began it ends it. A film of another size than asked for gives none, and the eyes ask again."""
    asked = argparse.ArgumentParser()
    asked.add_argument("--width", type=int)
    asked.add_argument("--height", type=int)
    size = asked.parse_known_args(arguments)[0]
    start_us = json.loads((now / "now.json").read_text())["start_us"]
    about = json.loads((now / "film.json").read_text())
    if (size.width, size.height) != (about["width"], about["height"]):
        return 3
    out = os.dup(1) if out is None else out
    with open(now / "film.mjpeg", "rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
        sent, told = 0, False
        while most is None or sent < most:
            at_us = clock()
            which = place(at_us, start_us, about["rate"], len(about["frames"]))
            begin, end = about["frames"][which]
            if at_us >= start_us and not told:
                told = True
                with open(now / "went", "a", encoding="utf-8") as went:
                    went.write(f"{which} {at_us}\n")
            left = memoryview(data[begin:end])
            try:
                while left:
                    left = left[os.write(out, left):]
            except BrokenPipeError:
                return 0
            sent += 1
            # A slow reader misses pictures and gets none late.
            sleep(max(next_us(at_us, start_us, about["rate"], len(about["frames"])) - clock(), 0) / 1_000_000)
    return 0


def film_robot(text):
    """The lamp's robot file with `rpicam` for its camera, all else as it is."""
    head = re.search(r"(?m)^\[eyes\][ \t]*(#.*)?$", text)
    if not head:
        raise SystemExit("the robot file has no [eyes]")
    rest = text[head.end():]
    end = re.search(r"(?m)^\[", rest)
    eyes, behind = (rest[:end.start()], rest[end.start():]) if end else (rest, "")
    eyes = re.sub(r"(?m)^[ \t]*(usb|driver)[ \t]*=.*\n?", "", eyes).strip("\n")
    return text[:head.end()] + '\ndriver = "rpicam"\n' + (eyes + "\n" if eyes else "") + ("\n" + behind if behind else "")


def drop_in(folder, eyes=None, window=None):
    """All of it lies in the films' folder, on the disk: /run is the lamp's memory, where a film would fill it, and many a lamp lets nothing run out of there."""
    behind = NOW / CHILD.name
    binds = ([(folder / "film-window", CHILD), (folder / "rpicam-vid", behind)] if window else [(folder / "rpicam-vid", CHILD)]) + [(folder / "robot.toml", ROBOT)] + [(folder / one, NOW / one) for one in ("film.mjpeg", "film.json")] + ([(folder / "pai-eyes", EYES)] if eyes else [])
    told = {"SOURCE": behind, "SIZE": f"{TURNING[0]}x{TURNING[1]}", "PLAY": NOW / "now.json", "AIM": NOW / "aim"} if window else {}
    return "[Service]\n" + "".join(f"BindReadOnlyPaths={ours}:{theirs}\n" for ours, theirs in binds) + "".join(f"Environment=PAI_FILM_{name}={what}\n" for name, what in told.items())


def within(path, folder):
    return path == folder or path.startswith(folder.rstrip("/") + "/")


def mounts(text):
    """[(where, device, its folder there, may be written, kind)] of a /proc/PID/mountinfo, the later over the earlier."""
    found = []
    for line in text.splitlines():
        left, _, right = line.partition(" - ")
        _, _, device, root, where, options = left.split()[:6]
        plain = (re.sub(r"\\([0-7]{3})", lambda byte: chr(int(byte[1], 8)), one) for one in (where, root))
        where, root = plain
        rw = "rw" in options.split(",") and "rw" in right.split()[2].split(",")
        found.append((where, device, root, rw, right.split()[0]))
    return found


def lies(path, found):
    """Where a path really lies: (device, folder there, may be written, kind)."""
    where, device, root, rw, kind = max(enumerate(found), key=lambda one: (len(one[1][0]) if within(path, one[1][0]) else -1, one[0]))[1]
    return device, (root.rstrip("/") + "/" + path[len(where):].lstrip("/")).rstrip("/") or "/", rw, kind


def outside(found, folder, there, places=PLACES, own=OWN):
    """What one program could write, or read, of a memory that isn't the film's. `there`: does the lamp have this place?"""
    device, home, _, _ = folder
    walled = not lies("/", found)[2]
    ours = {place for place in places if (lain := lies(place, found))[0] == device and within(lain[1], home) and lain[1] != home}
    why = [f"{place} isn't the film's" for place in places if place not in ours and there(place) and lies(place, found)[3] not in IN_MEMORY]
    for where in sorted({one[0] for one in found}):
        # Something laid inside a place, be that the film's or hidden.
        lain = lies(where, found)
        if any(within(where, place) and where != place for place in places) and lain[3] not in IN_MEMORY and not (lain[0] == device and within(lain[1], home)):
            why.append(f"{where} isn't the film's")
    # Without a wall, what it may write to isn't told by its mounts, but by whose the folders are: `writable`.
    for where in sorted({one[0] for one in found}) if walled else ():
        _, root, rw, kind = lies(where, found)
        if where == "/" or not rw or kind in IN_MEMORY or any(within(where, place) for place in [*ours, *own]):
            continue
        if not any(within(where, place) for place in places):
            why.append(f"it may write to {where}, and nobody has that on a list")
    return why


def writable(uid, groups, roots=("/etc", "/home", "/opt", "/root", "/srv", "/usr/local", "/var"), places=PLACES, own=OWN):
    """Folders, and files in closed ones, that a program without a wall of its own (pai-eyes, pai-body) could write to, on neither list."""
    found = []

    def may(path):
        told = os.lstat(path)
        return not stat.S_ISLNK(told.st_mode) and bool(told.st_mode & 0o002 or (told.st_uid == uid and told.st_mode & 0o200) or (told.st_gid in groups and told.st_mode & 0o020))

    for root in roots:
        for folder, inner, files in os.walk(root):
            if any(within(folder, place) for place in [*places, *own]):
                inner.clear()
                continue
            if may(folder):
                found.append(folder)
                inner.clear()
                continue
            told = os.lstat(folder)
            if not (told.st_mode & 0o001 or (told.st_uid == uid and told.st_mode & 0o100) or (told.st_gid in groups and told.st_mode & 0o010)):
                # Closed to it: whatever lies in there, it doesn't get to.
                inner.clear()
                continue
            found += [path for path in (os.path.join(folder, name) for name in files) if may(path)]
    return found


def parts(proc=pathlib.Path("/proc")):
    """Every running program of the lamp: [(name, its mounts, uid, groups)]."""
    found = []
    for one in proc.iterdir():
        if not one.name.isdigit() or int(one.name) == os.getpid():
            continue
        try:
            unit = re.search(r"/((?:pai|lamp)-[^/]*\.service)", (one / "cgroup").read_text())
            if not unit and not os.readlink(one / "exe").startswith("/opt/pai/"):
                continue
            status = (one / "status").read_text()
            uid = int(re.search(r"(?m)^Uid:\s+\d+\s+(\d+)", status)[1])
            groups = {int(group) for group in re.search(r"(?m)^Groups:(.*)$", status)[1].split()} | {int(re.search(r"(?m)^Gid:\s+\d+\s+(\d+)", status)[1])}
            found.append((unit[1] if unit else os.readlink(one / "exe"), mounts((one / "mountinfo").read_text()), uid, groups))
        except OSError:
            # On its way out it can't be read, and does nothing any more. One that lives and can't be read is no "nothing found".
            try:
                if re.search(r"(?m)^State:\s+[ZX]", (one / "status").read_text()):
                    continue
            except OSError:
                continue
            raise
    return found


def open_to(name, found, uid, groups, walked, folder=()):
    """What a program without a wall may write to, on neither list. `walked`: found once for each user."""
    who = (uid, tuple(sorted(groups)))
    if lies("/", found)[2] and who not in walked:
        walked[who] = ["everything, as root"] if uid == 0 else writable(uid, groups, own=[*OWN, *folder])
    return [f"{name}: it may write to {one}, and nobody has that on a list" for one in walked[who]] if lies("/", found)[2] else []


def folder_lies(folder):
    return lies(str(folder), mounts(pathlib.Path("/proc/self/mountinfo").read_text()))


def not_in(folder, whole=True):
    """Why the running programs aren't all in the films' folder."""
    home, why, walked = folder_lies(folder), [], {}
    running = parts()
    # In the midst of a film the eyes may be on their way up again, and that ends nothing.
    if whole and not any(name == "pai-eyes.service" for name, *_ in running):
        why.append("pai-eyes doesn't run")
    for name, found, uid, groups in running:
        why += [f"{name}: {one}" for one in outside(found, home, os.path.exists)]
        if whole:
            why += open_to(name, found, uid, groups, walked, [str(folder)])
    return sorted(set(why))


def going_out():
    told = subprocess.run(["systemctl", "list-units", "--type=service", "--state=active,activating", "--plain", "--no-legend"], check=True, capture_output=True, text=True).stdout
    # By what the running program itself was told (`pai_cloud::unasked`).
    pid = subprocess.run(["systemctl", "show", "-p", "MainPID", "--value", "pai-cloud.service"], check=True, capture_output=True, text=True).stdout.strip()
    try:
        texts = pid not in ("", "0") and sends_texts(pathlib.Path(f"/proc/{pid}/environ").read_bytes())
    except FileNotFoundError:
        texts = False
    return [f"{line.split()[0]} runs" for line in told.splitlines() if line.strip() and any(name in line.split()[0] for name in OFF)] + ["pai-cloud sends the skills' lines to a phone"] * texts


def sends_texts(environ):
    return any(one in (b"PAI_MESSAGES=on", b"PAI_SKILL_MESSAGES=on") for one in environ.split(b"\0"))


def new_ear():
    """The pair of name models that is tried on this lamp by night. A call out of a film would count against it, and both are heat."""
    laid = [one for root in ("/etc", "/run", "/usr/lib", "/lib") for one in pathlib.Path(root, "systemd/system").glob("*.d/pair.conf")]
    return [f"the new ear is laid: {one}" for one in laid + sorted({*pathlib.Path("/opt/pai").glob("**/models/pair*"), *pathlib.Path("/var/lib").glob("*/models/pair*")})]


def summed(places=(*PLACES, "/etc/pai")):
    """One number over all that lies in the people's places: names, rights, owners and every byte. Nothing of it is shown."""
    whole = hashlib.sha256()
    for place in sorted(places):
        for folder, inner, files in os.walk(place):
            inner.sort()
            for path in [folder, *(os.path.join(folder, name) for name in sorted(files + [one for one in inner if os.path.islink(os.path.join(folder, one))]))]:
                told = os.lstat(path)
                whole.update(json.dumps([path, told.st_mode, told.st_uid, told.st_gid]).encode())
                if stat.S_ISLNK(told.st_mode):
                    whole.update(os.readlink(path).encode())
                elif stat.S_ISREG(told.st_mode):
                    whole.update(hashlib.sha256(pathlib.Path(path).read_bytes()).digest())
    return whole.hexdigest()


def people_changed(folder):
    return [] if summed() == json.loads((folder / "people.json").read_text())["sum"] else ["the people's own places aren't what they were when the folder was laid"]


def hinders(folder, there=CHILD, robot=ROBOT, words=WORDS, drop=FILM_IN):
    """Why it doesn't begin, each in words."""
    why = [f"something stands at {there} already"] if there.exists() else []
    if not (robot.exists() and words.exists()):
        why.append(f"{robot} and {words.name} aren't both there")
    if drop.exists():
        why.append("a film is in already: stop it first")
    if not (folder / "people.json").exists():
        return why + [f"{folder} isn't a films' folder that `memory` has made"]
    return why + new_ear() + going_out() + not_in(folder) + people_changed(folder)


def tell(*words):
    """A line for whoever sits there. With the line to them cut, all else goes on."""
    try:
        print(*words, flush=True)
    except OSError:
        os.dup2(os.open(os.devnull, os.O_WRONLY), 1)


def ends_well():
    """Told to end from outside, or with the line to the lamp cut, it goes its way back all the same, and once."""
    ways = (signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT, signal.SIGINT)

    def ended(*_):
        for one in ways:
            signal.signal(one, signal.SIG_IGN)
        sys.exit(0)

    for one in ways:
        signal.signal(one, ended)


def run(*command):
    subprocess.run(command, check=True)


def root():
    if os.geteuid() != 0:
        raise SystemExit("as root, please")
    # The eyes aren't root and have to read what is laid for them.
    os.umask(0o022)


def memory_in(folder, places):
    return "[Service]\n" + "".join(f"BindPaths={folder / place.lstrip('/')}:{place}\n" for place in places)


def own_binds(told):
    """{unit: [what it lays over itself, but the people's places]}, of the units that lay one of those (pai-light): theirs would win over ours. An empty line takes both kinds away."""
    found = {}
    for block in told.strip().split("\n\n"):
        lines = dict(line.split("=", 1) for line in block.splitlines() if "=" in line)
        binds = [(kind, one) for kind in ("BindPaths", "BindReadOnlyPaths") for one in lines.get(kind, "").split()]
        kept = [(kind, one) for kind, one in binds if not any(within(one.split(":")[1] if ":" in one else one.lstrip("-"), place) for place in PLACES)]
        if kept != binds:
            found[lines["Id"]] = [f"{kind}={one}" for kind, one in kept]
    return found


def like(ours, theirs):
    """A folder of the same owner and rights, empty."""
    told = os.stat(theirs)
    ours.mkdir(exist_ok=True)
    os.chown(ours, told.st_uid, told.st_gid)
    os.chmod(ours, stat.S_IMODE(told.st_mode))


def memory(folder):
    root()
    folder = pathlib.Path(folder).absolute()
    if folder.exists() or MEMORY_IN.exists():
        raise SystemExit("not laid: a films' folder is new each time, and the lamp restarted since the last one")
    if any(within(str(folder), place) or within(place, str(folder)) for place in [*PLACES, *OWN]):
        raise SystemExit("not laid: it can't lie in one of the lamp's own places")
    if why := new_ear():
        raise SystemExit("not laid: " + "; ".join(why))
    ends_well()
    try:
        still()
        lay(folder)
    except BaseException:
        for one in (MEMORY_IN, NO_TEXTS, *KEPT_OFF, *UNITS.glob("pai-*.service.d/film-memory-own.conf")):
            one.unlink(missing_ok=True)
        run("systemctl", "daemon-reload")
        run("systemctl", "start", "pai.target")
        tell("not laid: the lamp goes on, on its own memory." + (f" {folder} is half a folder: take another name next time" if folder.exists() else ""))
        raise


def still():
    """Every program of the lamp at rest, so that none holds a place open while it is laid over."""
    run("systemctl", "stop", "pai.target", *(f"{name}.service" for name in ("pai-tasks", "pai-services")))
    if left := sorted({name for name, *_ in parts() if name.startswith("pai-")}):
        run("systemctl", "stop", *left)
    if left := sorted({name for name, *_ in parts()}):
        raise SystemExit("still running: " + ", ".join(left))


def lay(folder):
    # Closed to all but root: a part gets to a place in it by what is laid over its own, and by no other way, an older evening's folder not at all.
    folder.mkdir(mode=0o700)
    laid = [place for place in PLACES if os.path.isdir(place)]
    for place in laid:
        at = folder
        for depth, name in enumerate(place.strip("/").split("/"), 1):
            at = at / name
            like(at, "/" + "/".join(place.strip("/").split("/")[:depth]))
    for one in CARRIED:
        if os.path.exists(one):
            run("cp", "-aT", one, str(folder / one.lstrip("/")))
    (folder / "people.json").write_text(json.dumps({"sum": summed(), "laid": laid}))
    for name in HELD:
        for one in (pathlib.Path("/run") / name).glob("*") if (pathlib.Path("/run") / name).is_dir() else ():
            run("rm", "-r", "--one-file-system", str(one))
    MEMORY_IN.parent.mkdir(parents=True, exist_ok=True)
    MEMORY_IN.write_text(memory_in(folder, laid))
    units = subprocess.run("systemctl show -p Id,BindPaths,BindReadOnlyPaths $(systemctl list-unit-files --no-legend 'pai-*.service' | awk '{print $1}' | grep -v @)", shell=True, check=True, capture_output=True, text=True).stdout
    for unit, kept in own_binds(units).items():
        (UNITS / f"{unit}.d").mkdir(exist_ok=True)
        (UNITS / f"{unit}.d/film-memory-own.conf").write_text("[Service]\nBindPaths=\nBindReadOnlyPaths=\n" + "".join(f"{one}\n" for one in kept) + memory_in(folder, laid))
    NO_TEXTS.parent.mkdir(parents=True, exist_ok=True)
    NO_TEXTS.write_text("[Service]\nEnvironment=PAI_MESSAGES=off PAI_SKILL_MESSAGES=off\n")
    for one in KEPT_OFF:
        one.parent.mkdir(parents=True, exist_ok=True)
        one.write_text("[Unit]\nConditionPathExists=/run/no-film-is-here\n")
    run("systemctl", "daemon-reload")
    run("systemd-tmpfiles", "--create", "--prefix=/run")
    run("systemctl", "start", "pai.target")
    tell(f"{len(laid)} places are the films' now. A restart of the lamp takes them away again.")


def went_out(now=NOW):
    try:
        return [tuple(int(one) for one in line.split()) for line in (now / "went").read_text().splitlines()]
    except FileNotFoundError:
        return []


def start(folder, film, in_s, eyes, bus, window=None):
    root()
    folder, film = pathlib.Path(folder).absolute(), pathlib.Path(film).resolve()
    if why := hinders(folder):
        raise SystemExit("not begun:\n  " + "\n  ".join(why))
    about = json.loads(beside(film).read_text())
    if hashlib.sha256(film.read_bytes()).hexdigest() != about["sha256"]:
        raise SystemExit("not begun: the film isn't the one its .json is of")
    size = (about["width"], about["height"])
    if window and size != TURNING:
        raise SystemExit(f"not begun: the window wants a film of {TURNING[0]} by {TURNING[1]} (`make --window`), and this one is {size[0]} by {size[1]}")
    if not window and size != (WIDTH, HEIGHT) and not eyes:
        raise SystemExit(f"not begun: the lamp's own eyes ask for {WIDTH} by {HEIGHT}, and this film is {size[0]} by {size[1]}")
    NOW.mkdir(mode=0o755)
    ends_well()
    try:
        for ours, its in ((film, "film.mjpeg"), (beside(film), "film.json"), (pathlib.Path(__file__).resolve(), "rpicam-vid")) + (((pathlib.Path(eyes), "pai-eyes"),) if eyes else ()) + (((pathlib.Path(window), "film-window"),) if window else ()):
            run("install", "-m", "0755", str(ours), str(folder / its))
        (folder / "robot.toml").write_text(film_robot(ROBOT.read_text()))
        for one in ("film.mjpeg", "film.json"):
            (NOW / one).touch()
        (NOW / "went").touch()
        (NOW / "went").chmod(0o666)
        if window:
            (NOW / CHILD.name).touch()
            (NOW / "aim").touch()
            (NOW / "aim").chmod(0o666)
        start_us = bus_us() + in_s * 1_000_000
        (NOW / "now.json").write_text(json.dumps({"start_us": start_us, "pid": os.getpid(), "folder": str(folder)}))
        FILM_IN.parent.mkdir(parents=True, exist_ok=True)
        FILM_IN.write_text(drop_in(folder, eyes, window))
        run("systemctl", "daemon-reload")
        run("systemctl", "restart", "pai-eyes.service")
        # The lamp's own log keeps what the parts count. Whoever reads a day out of it has to know which minutes were a film.
        run("logger", "-t", "pai-film", f"a film begins, {film.stem} {about['sha256']}")
        tell(f"it begins in {(start_us - bus_us()) / 1_000_000:.1f} s, at {start_us} us of the bus")
        looked = 0
        while True:
            told = json.dumps(said(film, about, start_us, bus_us(), went_out()))
            subprocess.run([bus, "pub", TOPIC, "latest", told], check=False, stdout=subprocess.DEVNULL)
            looked += 1
            if looked % 10 == 0 and (why := not_in(folder, whole=False) + going_out()):
                tell("the film ends here:\n  " + "\n  ".join(why))
                break
            time.sleep(1)
    finally:
        if not back() or why:
            sys.exit(1)


def lens():
    """Has the lamp's own camera opened? By the line in the log of the eyes that run now: a start that comes back fine says nothing of the second behind it."""
    for _ in range(60):
        run_id = subprocess.run(["systemctl", "show", "-p", "InvocationID", "--value", "pai-eyes.service"], check=False, capture_output=True, text=True).stdout.strip()
        told = subprocess.run(["journalctl", "-o", "cat", "--no-pager", f"_SYSTEMD_INVOCATION_ID={run_id}"], check=False, capture_output=True, text=True).stdout if run_id else ""
        if CAMERA_OPEN in told:
            return True
        time.sleep(0.5)
    return False


NO_LENS = "the lens HASN'T been seen to open in 30 s: with the lamp's sight shut that is right, else look at pai-eyes"


def back():
    """The lens again. What isn't there any more is no hindrance. True if it was seen to open."""
    try:
        folder = pathlib.Path(json.loads((NOW / "now.json").read_text())["folder"])
    except (OSError, ValueError, KeyError):
        folder = None
    FILM_IN.unlink(missing_ok=True)
    try:
        run("systemctl", "daemon-reload")
        run("systemctl", "restart", "pai-eyes.service")
    except subprocess.CalledProcessError:
        tell("THE FILM IS STILL IN, systemd has said why. Mend that and `stop` again, or restart the lamp: that takes it out by itself")
        return False
    for one in ("film.mjpeg", "film.json", "went", "now.json", "aim", CHILD.name):
        (NOW / one).unlink(missing_ok=True)
    if NOW.exists():
        NOW.rmdir()
    # What systemd made to have something to lay ours over. Never a program of somebody's.
    if CHILD.exists() and CHILD.stat().st_size == 0:
        CHILD.unlink()
    if folder:
        for one in ("film.mjpeg", "film.json", "rpicam-vid", "pai-eyes", "robot.toml"):
            (folder / one).unlink(missing_ok=True)
    run("logger", "-t", "pai-film", "the film is out")
    seen = lens()
    tell(("the lens is open again" if seen else NO_LENS) + ". The lamp is still on the films' folder, and what the lens sees now goes there: restart it.")
    if folder:
        tell("the people's own places: " + ("; ".join(people_changed(folder)) or "the same to the byte"))
    return seen


def stop():
    try:
        pid = json.loads((NOW / "now.json").read_text())["pid"]
        ours = b"film.py" in pathlib.Path(f"/proc/{pid}/cmdline").read_bytes()
    except (OSError, ValueError, KeyError):
        ours = False
    if ours:
        os.kill(pid, signal.SIGTERM)
        for _ in range(900):
            if not pathlib.Path(f"/proc/{pid}").exists():
                break
            time.sleep(0.1)
        if not NOW.exists():
            return tell("the film is out; its own window says whether the lens is open")
    if not back():
        sys.exit(1)


def look():
    """Changes nothing, and needs no film: what of this lamp would hinder one, folder or no folder."""
    why, walked = new_ear() + going_out(), {}
    for name, found, uid, groups in parts():
        nowhere = ("nowhere", "/nowhere", False, "")
        why += [f"{name}: {one}" for one in outside(found, nowhere, lambda place: False)]
        why += open_to(name, found, uid, groups, walked)
    return sorted(set(why))


def not_home(folder):
    home = folder_lies(folder)
    why = [f"{one} is still there" for one in (FILM_IN, MEMORY_IN, NO_TEXTS, *KEPT_OFF, NOW, CHILD) if one.exists()]
    running = parts()
    if not any(name == "pai-eyes.service" for name, *_ in running):
        why.append("pai-eyes doesn't run")
    if not lens():
        why.append(NO_LENS)
    for name, found, _, _ in running:
        why += [f"{name}: {place} is still the films'" for place in PLACES if (lain := lies(place, found))[0] == home[0] and within(lain[1], home[1])]
    return why


def test_lists():
    """The lists against the code: what a reset wipes, and what the units may write to."""
    os_folder = pathlib.Path(__file__).resolve().parents[2]
    plan = os_folder / "crates/setup/fixtures/reset-plan-product.json"
    # The lamp's own log is journald's; the first meeting's page is the setup's, that doesn't run beside a film.
    known = {"/var/lib/pai-journal", "/var/lib/pai-setup/meeting.json"}
    wiped = {one for one in json.loads(plan.read_text())["wipe"] if one.startswith("/var/lib/")} - known
    assert not [one for one in wiped if not any(within(one, place) for place in PLACES)], "a reset wipes it, and the films' list doesn't know it"
    assert not [place for place in PLACES if not any(within(one, place) for one in wiped)]
    kept = set()
    for unit in (os_folder / "deploy/product").glob("pai-*.service"):
        lines = unit.read_text().splitlines()
        kept |= {f"/var/lib/{one}" for line in lines if line.startswith("StateDirectory=") for one in line.partition("=")[2].split() if "%" not in one}
        kept |= {one.lstrip("-") for line in lines if line.startswith("ReadWritePaths=") for one in line.partition("=")[2].split() if one.lstrip("-").startswith("/var")}
    assert len(kept) > 15 and not [one for one in kept if not any(within(one, place) for place in [*PLACES, *OWN])], sorted(kept)


def test_mounts():
    lamp = "21 1 8:2 / / rw - ext4 /dev/a rw\n22 21 0:5 / /run rw - tmpfs t rw\n"
    walled = "21 1 8:2 / / ro - ext4 /dev/a rw\n22 21 0:5 / /run ro - tmpfs t rw\n"
    film = "30 21 8:2 /films/a/eyes /p/eyes rw - ext4 /dev/a rw\n31 21 8:2 /films/a/seen /p/seen rw - ext4 /dev/a rw\n"
    lists = {"places": {"/p/eyes": "", "/p/seen": ""}, "own": {"/p/body": ""}}

    def why(text, there=lambda place: True):
        return outside(mounts(text), lies("/films/a", mounts(lamp)), there, **lists)

    assert lies("/p/eyes/x", mounts(walled + film)) == ("8:2", "/films/a/eyes/x", True, "ext4") and lies("/run/x", mounts(lamp))[3] == "tmpfs"
    assert why(walled + film) == []
    # Its own folder is the lamp's own again: by the later mount over the earlier.
    assert why(walled + film + "32 21 8:2 /p/seen /p/seen rw - ext4 /dev/a rw\n") == ["/p/seen isn't the film's"]
    assert len(why(walled)) == 2 and why(walled, lambda place: False) == []
    # Hidden from it is as good. Another evening's folder isn't.
    assert why(walled + film + "32 21 0:9 /x /p/seen ro - tmpfs t rw\n") == []
    assert why(walled + film.replace("/films/a/seen", "/films/ab/seen")) == ["/p/seen isn't the film's"]
    # Laid inside a place of the film's, it is looked at for itself.
    assert why(walled + film + "33 30 8:2 /old /p/eyes/sub rw - ext4 /dev/a rw\n") == ["/p/eyes/sub isn't the film's"]
    assert why(lamp + film + "33 30 8:2 /old /p/eyes/sub ro - ext4 /dev/a rw\n") == ["/p/eyes/sub isn't the film's"]
    assert why(walled + film + "33 30 8:2 /films/a/sub /p/eyes/sub rw - ext4 /dev/a rw\n34 30 0:9 / /p/eyes/t rw - tmpfs t rw\n") == []
    assert why(walled + film + "32 21 0:9 /x /p/seen ro - tmpfs t rw\n33 32 8:2 /old /p/seen/sub rw - ext4 /dev/a rw\n") == ["/p/seen/sub isn't the film's"]
    # On neither list, it is a no; the lamp's own and what may not be written are none.
    assert why(walled + film + "33 21 8:2 /p/new /p/new rw - ext4 /dev/a rw\n") == ["it may write to /p/new, and nobody has that on a list"]
    assert why(walled + film + "33 21 8:2 /p/body /p/body rw - ext4 /dev/a rw\n34 21 8:2 /p/new /p/new ro - ext4 /dev/a rw\n") == []
    assert mounts("30 21 8:2 / /a\\040b rw - ext4 /dev/a ro")[0] == ("/a b", "8:2", "/", False, "ext4")
    # No wall: its mounts say nothing of what it may write to, and all else as before.
    assert why(lamp + film + "33 21 8:2 /p/new /p/new rw - ext4 /dev/a rw\n") == []
    told = "Id=a.service\nBindPaths=\n\nId=pai-light.service\nBindPaths=/run/b:/run/b:rbind /var/lib/pai/light:/var/lib/pai/light:rbind -/run/w:/run/w:rbind\nBindReadOnlyPaths=-/etc/localtime:/etc/localtime:rbind\n\nId=c.service\nBindPaths=/run/b:/run/b:rbind\n"
    assert own_binds(told) == {"pai-light.service": ["BindPaths=/run/b:/run/b:rbind", "BindPaths=-/run/w:/run/w:rbind", "BindReadOnlyPaths=-/etc/localtime:/etc/localtime:rbind"]}
    with tempfile.TemporaryDirectory() as folder:
        for name, mode in (("ours", 0o755), ("theirs", 0o555), ("all", 0o777), ("listed", 0o777)):
            pathlib.Path(folder, name).mkdir()
            pathlib.Path(folder, name).chmod(mode)
        pathlib.Path(folder).chmod(0o555)
        lists = {"places": {f"{folder}/listed": ""}, "own": {}}
        assert sorted(writable(os.getuid(), set(), [folder], **lists)) == [f"{folder}/all", f"{folder}/ours"]
        assert writable(os.getuid() + 1, set(), [folder], **lists) == [f"{folder}/all"]
        pathlib.Path(folder).chmod(0o500)
        assert writable(os.getuid() + 1, set(), [folder], **lists) == [] and len(writable(os.getuid(), set(), [folder], **lists)) == 2
        pathlib.Path(folder).chmod(0o555)
        before = summed([folder])
        pathlib.Path(folder).chmod(0o755)
        assert summed([folder]) != before
        before = summed([folder])
        pathlib.Path(folder, "ours", "x").write_text("a")
        one = summed([folder])
        pathlib.Path(folder, "ours", "x").write_text("b")
        assert len({before, one, summed([folder])}) == 3
        pathlib.Path(folder, "ours", "x").unlink()
        assert summed([folder]) == before


def test():
    one, two = b"\xff\xd8first\xff\x00\xff\xd9", b"\xff\xd8second\xff\xd9"
    assert frames_of(b"x" + one + two + b"\xff\xd8cut") == [(1, 1 + len(one)), (1 + len(one), 1 + len(one) + len(two))]
    # The first before the beginning, the last behind the end; each on the film's own beat, and an uneven rate drifts by nothing in an hour.
    ntsc = (30000, 1001)
    assert [place(us, 1000, (25, 1), 3) for us in (0, 999, 1000, 40_999, 41_000, 81_000, 121_000, 10**9)] == [0, 0, 0, 0, 1, 2, 2, 2]
    at = 1000
    for which in range(108_000):
        assert place(at, 1000, ntsc, 200_000) == which
        at = next_us(at, 1000, ntsc, 200_000)
    assert at == 1000 + -(-108_000 * 1001 * 1_000_000 // 30000)
    assert next_us(0, 1000, (25, 1), 3) == 1000 and next_us(90_000, 1000, (25, 1), 3) == 130_000
    about = {"width": 1280, "height": 960, "rate": [1, 1], "sha256": "ab", "frames": frames_of(one + two)}
    assert [said("/x/a-cup.mjpeg", about, 1_000_000, us)["state"] for us in (999_999, 1_000_000, 2_999_999, 3_000_000)] == ["waits", "runs", "runs", "ended"]
    assert said("/x/a-cup.mjpeg", about, 1_000_000, 2_500_000, [(0, 1_000_020)]) == {
        "film": "a-cup", "sha256": "ab", "rate": [1, 1], "start_us": 1_000_000, "seconds": 2.0, "at_s": 1.5, "state": "runs", "went_out": [{"picture": 0, "at_us": 1_000_020}]}
    robot = 'id = "lamp"\n\n[eyes]\nusb = "01da:5875"\nother = 1\n\n[body]\ndevice = "/dev/x"\nusb = "stays"\n'
    assert film_robot(robot) == 'id = "lamp"\n\n[eyes]\ndriver = "rpicam"\nother = 1\n\n[body]\ndevice = "/dev/x"\nusb = "stays"\n'
    assert film_robot('[eyes]\nusb = "a"') == '[eyes]\ndriver = "rpicam"\n'
    here = pathlib.Path("/f")
    assert EYES not in drop_in(here) and drop_in(here, "/x").count("BindReadOnlyPaths=/f/") == 5
    assert "Environment" not in drop_in(here) and f"/f/film-window:{CHILD}\n" in drop_in(here, None, "/w") and "PAI_FILM_SIZE=2088x876\n" in drop_in(here, None, "/w")
    assert sends_texts(b"A=1\0PAI_MESSAGES=on\0") and not sends_texts(b"PAI_MESSAGES=off\0XPAI_MESSAGES=on\0")
    test_lists()
    test_mounts()
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        (folder / "film.mjpeg").write_bytes(one + two)
        (folder / "film.json").write_text(json.dumps(about))
        (folder / "now.json").write_text(json.dumps({"start_us": 10_000_000}))
        now = [8_500_000]

        def sleep(seconds):
            now[0] += int(seconds * 1_000_000)

        def given(arguments, most):
            ours, theirs = os.pipe()
            code = child(arguments, folder, theirs, lambda: now[0], sleep, most)
            os.close(theirs)
            with open(ours, "rb") as pipe:
                return code, pipe.read()

        asked = ["--codec", "mjpeg", "--width", "1280", "--height", "960", "--framerate", "15", "-t", "0", "--nopreview", "-o", "-"]
        assert given(asked, 5) == (0, one + one + one + two + two)
        # Begun anew in the middle it is where the clock is, and not at the beginning; and the record knows both.
        now[0] = 11_200_000
        assert given(asked, 1) == (0, two)
        assert went_out(folder) == [(0, 10_000_000), (1, 11_200_000)]
        assert given(["--width", "320", "--height", "240"], 1) == (3, b"")
    print("test: green")


def main():
    if pathlib.Path(sys.argv[0]).name == CHILD.name:
        sys.exit(child(sys.argv[1:]))
    if sys.argv[1:] == ["--test"]:
        return test()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    does = parser.add_subparsers(dest="does", required=True)
    making = does.add_parser("make")
    making.add_argument("source")
    making.add_argument("out")
    size = making.add_mutually_exclusive_group()
    size.add_argument("--height", type=int, choices=(HEIGHT, LENS), default=HEIGHT)
    size.add_argument("--window", action="store_true")
    making.add_argument("--whole", action="store_true")
    does.add_parser("places")
    does.add_parser("look")
    does.add_parser("memory").add_argument("folder")
    starting = does.add_parser("start")
    starting.add_argument("folder")
    starting.add_argument("film")
    starting.add_argument("--in", type=int, default=15, dest="in_s")
    starting.add_argument("--eyes")
    starting.add_argument("--window")
    starting.add_argument("--bus", default="pai-bus")
    does.add_parser("stop")
    does.add_parser("home").add_argument("folder")
    given = parser.parse_args()
    if given.does == "make":
        about = make(given.source, given.out, *(TURNING if given.window else (WIDTH, given.height)), keep=given.whole)
        rate = fractions.Fraction(*about["rate"])
        print(f"{len(about['frames'])} pictures at {float(rate):.2f}, {len(about['frames']) / rate + 0.0:.1f} s, {about['sha256']}")
    elif given.does == "places":
        print("in the films' folder:", *(f"  {place}: {what}" for place, what in PLACES.items()), "the lamp's own, stays:", *(f"  {place}: {what}" for place, what in OWN.items()), sep="\n")
    elif given.does == "memory":
        memory(given.folder)
    elif given.does == "start":
        start(given.folder, given.film, given.in_s, given.eyes, given.bus, given.window)
    else:
        root()
        if given.does == "stop":
            return stop()
        why = look() if given.does == "look" else not_home(pathlib.Path(given.folder).absolute())
        print("\n".join(why) or ("nothing of the lamp's own hinders a film here. Whose memory it is on this can't tell: `memory` covers it, `start` looks" if given.does == "look" else f"the lamp is on its own memory again, and its lens is open. {given.folder} holds what was seen of the films, and of the room between the last of them and the restart: whoever made it removes it now"))
        sys.exit(1 if why else 0)


if __name__ == "__main__":
    main()
