"""Run over the owner's SSH connection. No persistent service or credentials."""
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

TRIAL = Path("/opt/pai-brain-trial")
STATE = Path("/run/pai-home-trial")
MARK = Path("/run/pai-b-arm")
CONTROL = Path("/run/systemd/system.control")
BODY = "pai-body.service"
BODY_WAIT = 225  # Same stop, retry and start budget as the home switch.
PROC = Path("/proc")
BACKUP = Path("/var/backups/pai-brain-v3/before.tar")
PARTS = Path("/opt/pai")
VOICE = Path("/var/lib/pai/voice/mute/record.json")
GATE = Path("/var/lib/pai-gate/mute.json")
OLD = Path("/etc/systemd/system/pai-voice.service")


def require(ok, why):
    if not ok:
        raise SystemExit(why)


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as src:
        for block in iter(lambda: src.read(1024 * 1024), b""):
            sha.update(block)
    return sha.hexdigest()


def inventory(rows):
    wanted = {Path(row.split()[1]).name: row.split()[0] for row in rows}
    found = set()
    for path in PARTS.rglob("*"):
        sha = wanted.get(path.name)
        if sha and sha not in found and not path.is_symlink() and path.is_file() and digest(path) == sha:
            found.add(sha)
    return sorted(found)


def muted(path):
    if not path.exists():
        return False
    require(not path.is_symlink() and path.is_file(), "Cannot confirm the mute setting.")
    record = json.loads(path.read_bytes())
    require(isinstance(record, dict) and isinstance(record.get("muted"), bool), "Cannot confirm the mute setting.")
    # A running voice writes a crash guard. Only its exact marker identifies it (hand_controls.rs).
    guard = VOICE.with_name("record.json.restart-guard")
    if path == VOICE and guard.is_file() and not record.get("reason"):
        if guard.read_text().splitlines() == [record.get("clock_id"), str(record.get("through_us"))]:
            return False
    return record["muted"]


def same_mute(action):
    # On first use the gate inherits the installed voice's setting. On a later try the two
    # records can differ. Do not start software which might reopen a muted lamp. A side that
    # comes up muted reopens nothing: A's own stop may leave its record muted (a press during
    # its teardown, hand_controls.rs keep_muted_for_press), and A then starts muted by its rules.
    if OLD.exists() and (GATE.exists() or (GATE.parent / "carried-over").exists()):
        now, then = (VOICE, GATE) if action == "on" else (GATE, VOICE)
        require(not muted(now) or muted(then),
                "The two versions disagree about mute. No switch made. Check privacy on the lamp.")


# Program trees the agent installers replace. Keep the neighboring user homes,
# credentials, sessions, hooks, workspace files and locally authored skills.
INSTALLED = (
    "hermes/.hermes/hermes-agent", "hermes/.hermes/tools", "hermes/.hermes/installs",
    "hermes/.local/share/uv/python", "hermes/.cache", "hermes/.npm",
    "openclaw/node", "openclaw/npm", "openclaw/pkg", "openclaw/.npm", "openclaw/.cache",
    "codex/npm", "claude/npm", "tasks/.harness/runtime", "tasks/.local/state/harness/runtime",
    "tasks/.local/share/harness/node", "tasks/.cache", "tasks/.npm",
)
GIB = 1024 ** 3
# Whose agent works all day in the folders that are copied. Nothing else of the lamp needs them to run.
AGENTS = ("pai-hermes-gateway.service", "pai-openclaw-gateway.service")


def exclusions():
    for prefix in ("var/lib/pai-", "var/lib/lampos-"):
        for name in INSTALLED:
            yield prefix + name
            # Installers may leave a previous or staged tree beside the running one.
            engine, subpath = name.split("/", 1)
            if engine in ("hermes", "openclaw"):
                for suffix in (".old", ".new", ".next"):
                    yield prefix + engine + suffix + "/" + subpath
        # The CLI data holds sign-ins. Exclude only the installer files and numbered versions.
        for cli in ("tasks/.harness/cli/", "tasks/.local/share/harness/cli/"):
            for entry in ("[0-9]*", "cli.js", "notify.mjs", "inbox.mjs"):
                yield prefix + cli + entry


def packing():
    paths = [str(p.relative_to("/")) for pattern in ("etc/pai*", "etc/lamp*", "var/lib/pai*", "var/lib/lamp*")
             for p in Path("/").glob(pattern)]
    require("var/lib/pai" in paths, "Cannot find the lamp's data.")
    return ["--acls", "--xattrs", "--numeric-owner", "--anchored",
            *("--exclude=" + path for path in exclusions()), "-C", "/", *paths]


def tar(*args, **kwargs):
    """Runs GNU tar. Says what was written to while it read, by its exit 1: the archive is whole, but such a file or
    folder may be in it as it was a moment earlier or later. Anything else that is wrong is exit 2 and raises."""
    result = subprocess.run(["tar", *args], env=dict(os.environ, LC_ALL="C"), stderr=subprocess.PIPE, text=True, **kwargs)
    if result.returncode not in (0, 1):
        print(result.stderr, end="", file=sys.stderr, flush=True)
        result.check_returncode()
    return result


def written_to(result):
    # The folder below /etc or /var/lib is enough: a file's own name can be private.
    changed = re.findall(r"^tar: ((?:etc|var/lib)/[^/:]+).*: (?:file changed as we read it|File removed before we read it|"
                         r"File shrank by .*)$", result.stderr, re.M) if result.returncode else []
    return sorted(set(changed))


def archive_size():
    if BACKUP.exists():
        require(not BACKUP.is_symlink() and BACKUP.is_file() and BACKUP.stat().st_size > 0,
                "Check the private backup before switching.")
        return 0
    # GNU tar can count even sparse files and archive headers without writing a byte to disk.
    result = tar("--totals", "-cf", "/dev/null", *packing())
    for line in result.stderr.splitlines():
        if line.startswith("Total bytes written: "):
            return int(line.split()[3])
    raise SystemExit("Cannot measure the backup. No change.")


def capacity(build, saved):
    # During upload: packet plus extracted files. During the switch: extracted files plus shown copy.
    # Count both together with the first backup when /opt and /var share a filesystem.
    volumes = {}
    for path, amount in ((TRIAL, 2 * build), (BACKUP.parent, saved)):
        if not amount:
            continue
        while not path.exists():
            path = path.parent
        device = path.stat().st_dev
        _, total = volumes.get(device, (path, 0))
        volumes[device] = (path, total + amount)
    for path, amount in volumes.values():
        free = shutil.disk_usage(path).free
        require(free >= amount + 2 * GIB,
                f"Not enough space on {path}: need {(amount / GIB + 2):.2f} GiB including 2 GiB spare, "
                f"have {free / GIB:.2f} GiB. Nothing switched.")


@contextlib.contextmanager
def agents_rest():
    """The agent writes without a pause, and a database copied in the middle of that may be of no use. The switch
    restarts it a moment later anyway, so it loses no more by this."""
    running = [unit for unit in AGENTS if prop(unit, "ActiveState") in ("active", "activating")]
    try:
        if running:
            print("The agent rests while the lamp's data is copied.", flush=True)
            subprocess.run(["systemctl", "stop", *running], check=True)
        yield
    finally:
        if running:
            subprocess.run(["systemctl", "start", *running], check=True)


def backup():
    # Never stream personal data to the computer. Publish only a complete archive.
    BACKUP.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    require(not BACKUP.is_symlink(), "Unexpected backup link.")
    if not BACKUP.exists():
        with tempfile.NamedTemporaryFile(dir=BACKUP.parent) as tmp, agents_rest():
            changed = written_to(tar("-cf", "-", *packing(), stdout=tmp))
            os.fsync(tmp.fileno())
            subprocess.run(["tar", "-tf", tmp.name], stdout=subprocess.DEVNULL, check=True)
            os.link(tmp.name, BACKUP)
        if changed:
            print("Still written to during the copy: " + ", ".join(changed), flush=True)
    require(BACKUP.is_file() and BACKUP.stat().st_size > 0, "Check the private backup before switching.")
    print(f"First backup on this lamp: {BACKUP}", flush=True)


def receive(expected, size):
    TRIAL.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TRIAL) as tmp:
        packet = Path(tmp) / "upload"
        with packet.open("wb") as out:
            remaining = size
            while remaining:
                data = sys.stdin.buffer.read(min(remaining, 1024 * 1024))
                require(data, "Incomplete transfer. No switch made.")
                out.write(data)
                remaining -= len(data)
        require(digest(packet) == expected, "Incomplete transfer. No switch made.")
        dest = Path(tmp) / "ready"
        dest.mkdir()
        (dest / "files").mkdir()
        with tarfile.open(packet) as bundle:
            for member in bundle:
                path = dest / member.name
                require(member.isfile() and path.parent in (dest, dest / "files"), "Unexpected transfer entry.")
                with bundle.extractfile(member) as src, path.open("xb") as out:
                    shutil.copyfileobj(src, out)
                path.chmod(0o644)
        require((dest / "switch.sh").is_file(), "Missing switch.")
        # Reuse a slot only when there is no trial on. Keep arm.py's bench runs separate.
        slot = TRIAL / "home"
        if slot.exists():
            require((slot / "build.json").is_file(), "Cannot reuse the staging folder.")
            shutil.rmtree(slot)
        dest.rename(slot)


def body_on(trial=False):
    # An active unit alone can still be running the previous build.
    parts = TRIAL / "shown/opt" if trial else PARTS
    for part in (("body", "act") if trial else ("body",)):
        program = "pai-" + part
        unit = program + ".service"
        label = "arm" if unit == BODY else "act"
        require(prop(unit, "LoadState") == "loaded" and prop(unit, "ActiveState") == "active",
                f"Keep clear. The arm may move. Cannot confirm the {label} service is active.")
        pid = prop(unit, "MainPID")
        require(pid.isdecimal() and int(pid) > 0, f"The {label} service has no running process.")
        require((PROC / pid / "exe").samefile(parts / part / "current" / program),
                f"The {label} service is running a different version.")


def switch(action):
    slot = TRIAL / "home"
    result = subprocess.run(["sh", slot / "switch.sh", action, slot], stdout=subprocess.PIPE, text=True)
    if result.returncode:
        if action == "back":
            raise SystemExit("Could not confirm a complete return. Check the messages above before restarting.")
        if not (MARK / "found").exists():
            raise SystemExit("The switch stopped before changing trial units. Check the lamp before continuing.")
        raise SystemExit("The switch did not fully succeed. Use back, then check.")
    for line in result.stdout.splitlines():
        if line.startswith("mute: "):
            print(line.replace("as B found it", "unchanged").replace("B found it", "at the start:"))


def installed():
    require(subprocess.run(["systemctl", "is-active", "--quiet", "pai.target"]).returncode == 0,
            "The trial is off, but the installed lamp is not active.")
    print("The installed software is running. No trial is on.")
    body_on()
    print("The arm service is running.")


UPDATES = ("lamp-update-back.timer", "lamp-update-back.service", "lamp-update.service")
WORKER = "pai-home-switch.service"
LOGS = Path("/run/pai-home-switch")


def prop(unit, name):
    return subprocess.check_output(["systemctl", "show", "-p", name, "--value", unit], text=True).strip()


def updates_off():
    for unit in UPDATES:
        require(prop(unit, "LoadState") == "masked" and prop(unit, "ActiveState") in ("inactive", "failed"),
                f"{unit} is not held off. Use back before another trial.")


def reload_for_updates():
    # Reload can start pai.target, including a motor that stopped during the
    # updater pause. Keep it down across the reload and any cleanup reload.
    mask = CONTROL / BODY
    state = prop(BODY, "ActiveState")
    for elapsed in range(BODY_WAIT):
        if state not in ("activating", "deactivating", "reloading", "refreshing"):
            break
        if not elapsed:
            print("The arm is still starting, stay clear." if state == "activating" else
                  "Waiting for the arm to settle, stay clear.", file=sys.stderr, flush=True)
        time.sleep(1)
        state = prop(BODY, "ActiveState")
    if state in ("inactive", "failed") and not os.path.lexists(mask):
        CONTROL.mkdir(exist_ok=True)
        mask.symlink_to("/dev/null")
    subprocess.run(["systemctl", "daemon-reload"], check=True)


def pause_updates(info):
    CONTROL.mkdir(exist_ok=True)
    made, resume = [], []
    for unit in UPDATES:
        path = CONTROL / unit
        if path.is_symlink():
            require(os.readlink(path) == "/dev/null", f"{unit} has a different override.")
        else:
            require(not path.exists(), f"{unit} has a different override.")
            made.append(unit)
        state = prop(unit, "ActiveState")
        if state == "active" and unit != "lamp-update-back.service":
            resume.append(unit)
        else:
            require(state in ("inactive", "failed"), "An update is in progress. Try again later.")
    require(prop("lamp-update-apply.service", "ActiveState") in ("inactive", "failed"),
            "An update is in progress. Try again later.")
    info.update(made=made, resume=resume)
    STATE.write_text(json.dumps(info))
    # Reloading a running timer as a mask puts it into failed on Debian 12.
    # Quiesce it first, then verify every mask after the reload.
    if "lamp-update-back.timer" in resume:
        subprocess.run(["systemctl", "stop", "lamp-update-back.timer"], check=True)
    for name in made:
        (CONTROL / name).symlink_to("/dev/null")
    reload_for_updates()
    subprocess.run(["systemctl", "stop", *UPDATES], check=True)
    updates_off()


def resume_updates(info):
    for name in info["made"]:
        path = CONTROL / name
        if path.is_symlink() and os.readlink(path) == "/dev/null":
            path.unlink()
    reload_for_updates()
    if info["resume"]:
        subprocess.run(["systemctl", "start", *info["resume"]], check=True)
    STATE.unlink()


def apply(action):
    same_mute(action)
    if action == "on":
        info = json.loads((TRIAL / "home/build.json").read_bytes())
        try:
            body_on()
            pause_updates(info)
            # Here the updater can't start the agent again in the middle of the copy, and a lost connection can't leave
            # it stopped.
            backup()
            body_on()
            switch("on")
            updates_off()
            body_on(trial=True)
        except (Exception, SystemExit):
            # Before the switch touched a unit, put the updater back even on a failed precondition.
            if STATE.exists() and not (MARK / "found").exists():
                resume_updates(info)
            raise
        print("Brain v3 is on. The arm service is running. Use check once the lamp has settled.")
    else:
        info = json.loads(STATE.read_bytes())
        try:
            if (MARK / "found").exists():
                switch("back")
        finally:
            # Once the trial units are gone, a stopped motor must not leave
            # the updater paused even if the installed build reports a fault.
            if not (MARK / "found").exists():
                resume_updates(info)
        installed()


def lay_self():
    """Put the code the computer sent now (python3 -IBc, see on_my_lamp.remote) where the switch runs it from."""
    if "-IBc" not in sys.orig_argv:
        return  # Run from the file itself: it is already the copy the switch uses.
    code = sys.orig_argv[sys.orig_argv.index("-IBc") + 1].encode()
    path = TRIAL / "home/lamp_side.py"
    old = digest(path) if path.exists() else None
    new = hashlib.sha256(code).hexdigest()
    if old == new:
        return
    part = path.with_name(path.name + ".new")
    with part.open("wb") as out:
        out.write(code)
        os.fsync(out.fileno())
    if old:
        st = path.stat()
        os.chown(part, st.st_uid, st.st_gid)
        os.chmod(part, st.st_mode & 0o7777)
        # Keep the copy laid at arm time aside, never deleted.
        os.link(path, path.with_name(f"{path.name}.{time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())}.{old[:12]}"))
    else:
        os.chmod(part, 0o644)
    os.replace(part, path)
    print(f"Lamp side updated for this switch: {old or 'none'} -> {new}", flush=True)


def supervised(action):
    # The switch and its diagnostics belong to systemd, not the SSH session.
    lay_self()
    LOGS.mkdir(mode=0o700, exist_ok=True)
    log = LOGS / "result"
    # The worker owns a file, never the SSH pipe. Show the warning while it
    # waits, even if the connection goes away before the switch finishes.
    command = ["systemd-run", "--quiet", "--wait", "--collect", "--unit=" + WORKER,
               "-p", "StandardOutput=truncate:" + str(log), "-p", "StandardError=inherit",
               "/usr/bin/python3", "-IB", TRIAL / "home/lamp_side.py", "apply", action]
    with log.open("w+", errors="replace") as stream, subprocess.Popen(command) as result:
        while True:
            try:
                result.wait(timeout=0.25)
            except subprocess.TimeoutExpired:
                print(stream.read(), end="", flush=True)
            else:
                print(stream.read(), end="", flush=True)
                break
    require(not result.returncode, "Switch did not complete. Use check to see what is running.")


def run(action, *args):
    live = (MARK / "placed").exists()
    foreign = any(Path("/run/systemd/system").glob("*.service.d/*b-arm.conf"))
    require(not foreign and (not live or STATE.exists()), "Another trial is on. Use its own back command first.")
    if action in ("inventory", "on"):
        require(not STATE.exists() and not MARK.exists(), "A trial already started. Use back first.")
        same_mute("on")
        body_on()
        if action == "inventory":
            print(json.dumps(inventory(json.loads(args[0]))))
            return
        size = int(args[1])
        require(size > 0, "Empty build.")
        capacity(size, archive_size())
        receive(args[0], size)
        supervised("on")
    elif not STATE.exists():
        require(not MARK.exists(), "An interrupted trial needs attention. Restart the lamp.")
        installed()
    elif action == "check":
        info = json.loads(STATE.read_bytes())
        print(f"Brain v3: {info['branch']} {info['sha'][:10]} from {info['date']}", flush=True)
        require(live, "The switch was interrupted. Use back or restart.")
        updates_off()
        switch("check")
        body_on(trial=True)
        print(f"The build is running. The arm service is running. First backup: {BACKUP}")
    elif action == "back":
        supervised("back")


if __name__ == "__main__":
    require(os.geteuid() == 0 and PARTS.is_dir() and Path("/etc/systemd/system/pai.target").exists(),
            "A lamp with sudo access is required.")
    try:
        if sys.argv[1] == "apply":
            apply(sys.argv[2])
            sys.exit(0)
        lock = os.open("/run", os.O_RDONLY)  # released on exit, including an interrupted transfer
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        require(prop(WORKER, "ActiveState") in ("inactive", "failed"), "A switch is still running. Check again later.")
        run(*sys.argv[1:])
    except BlockingIOError:
        sys.exit("Another lamp command is in progress.")
    except (OSError, ValueError, tarfile.TarError, subprocess.CalledProcessError) as error:
        sys.exit(f"on-my-lamp: {error}")
