"""Run over the owner's SSH connection. No persistent service or credentials."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

TRIAL = Path("/opt/pai-brain-trial")
STATE = Path("/run/pai-home-trial")
MARK = Path("/run/pai-b-arm")
MASK = Path("/run/systemd/system.control/pai-body.service")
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


def same_mute():
    # On first use the gate inherits the installed voice's setting. On a later try the two
    # records can differ. Do not start software which might reopen a muted lamp.
    if OLD.exists() and (GATE.exists() or (GATE.parent / "carried-over").exists()):
        require(muted(VOICE) == muted(GATE),
                "The two versions disagree about mute. No switch made. Check privacy on the lamp.")


def backup():
    # Never stream personal data to the computer. Publish only a complete archive.
    BACKUP.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    require(not BACKUP.is_symlink(), "Unexpected backup link.")
    if not BACKUP.exists():
        paths = [str(p.relative_to("/")) for pattern in ("etc/pai*", "etc/lamp*", "var/lib/pai*", "var/lib/lamp*")
                 for p in Path("/").glob(pattern)]
        require("var/lib/pai" in paths, "Cannot find the lamp's data.")
        with tempfile.NamedTemporaryFile(dir=BACKUP.parent) as tmp:
            subprocess.run(["tar", "--acls", "--xattrs", "--numeric-owner", "-cf", "-", "-C", "/", *paths],
                           stdout=tmp, check=True)
            os.fsync(tmp.fileno())
            subprocess.run(["tar", "-tf", tmp.name], stdout=subprocess.DEVNULL, check=True)
            os.link(tmp.name, BACKUP)
    require(BACKUP.is_file() and BACKUP.stat().st_size > 0, "Check the private backup before switching.")
    print(f"First backup on this lamp: {BACKUP}", flush=True)


def receive(expected):
    TRIAL.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TRIAL) as tmp:
        packet = Path(tmp) / "upload"
        with packet.open("wb") as out:
            shutil.copyfileobj(sys.stdin.buffer, out)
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
        info = json.loads((dest / "build.json").read_bytes())
        require((dest / "switch.sh").is_file(), "Missing switch.")
        # Reuse a slot only when there is no trial on. Keep arm.py's bench runs separate.
        slot = TRIAL / "home"
        if slot.exists():
            require((slot / "build.json").is_file(), "Cannot reuse the staging folder.")
            shutil.rmtree(slot)
        dest.rename(slot)
        return info


def body_off():
    def prop(name):
        return subprocess.check_output(["systemctl", "show", "-p", name, "--value", MASK.name], text=True).strip()
    require(prop("LoadState") == "masked" and prop("ActiveState") in ("inactive", "failed") and prop("MainPID") == "0",
            "Cannot confirm the arm is off. Stop here.")


def hold_body():
    MASK.parent.mkdir(exist_ok=True)
    if not MASK.is_symlink():
        require(not MASK.exists(), "The arm has a different override.")
        MASK.symlink_to("/dev/null")
    require(os.readlink(MASK) == "/dev/null", "The arm has a different override.")
    subprocess.run(["systemctl", "daemon-reload"], check=True)
    subprocess.run(["systemctl", "stop", MASK.name], check=True)
    body_off()


def switch(action):
    slot = TRIAL / "home"
    result = subprocess.run(["sh", slot / "switch.sh", action, slot], stdout=subprocess.PIPE, text=True)
    if result.returncode:
        if action == "back":
            raise SystemExit("Could not confirm a complete return. Check the messages above before restarting.")
        raise SystemExit("The switch did not fully succeed. Use back or restart the lamp, then check.")
    for line in result.stdout.splitlines():
        if line.startswith("mute: "):
            print(line.replace("as B found it", "unchanged").replace("B found it", "at the start:"))
    body_off()


def installed():
    require(subprocess.run(["systemctl", "is-active", "--quiet", "pai.target"]).returncode == 0,
            "The trial is off, but the installed lamp is not active.")
    print("The installed software is running. No trial is on.")


def run(action, *args):
    live = (MARK / "placed").exists()
    foreign = any(Path("/run/systemd/system").glob("*.service.d/*b-arm.conf"))
    require(not foreign and (not live or STATE.exists()), "Another trial is on. Use its own back command first.")
    if action in ("inventory", "on"):
        require(not STATE.exists() and not MARK.exists(), "A trial already started. Use back first.")
        same_mute()
        if action == "inventory":
            print(json.dumps(inventory(json.loads(args[0]))))
            return
        info = receive(args[0])
        backup()
        same_mute()
        hold_body()
        STATE.write_text(json.dumps(info))
        switch("on")
        print("Brain v3 is on. Use check once the lamp has settled.")
    elif not STATE.exists():
        require(not MARK.exists(), "An interrupted trial needs attention. Restart the lamp.")
        installed()
    elif action == "check":
        info = json.loads(STATE.read_bytes())
        print(f"Brain v3: {info['branch']} {info['sha'][:10]} from {info['date']}", flush=True)
        require(live, "The switch was interrupted. Use back or restart.")
        body_off()
        switch("check")
        print(f"The build is running. Arm off. First backup: {BACKUP}")
    elif action == "back":
        same_mute()
        hold_body()
        switch("back")
        STATE.unlink()
        installed()


if __name__ == "__main__":
    require(os.geteuid() == 0 and PARTS.is_dir() and Path("/etc/systemd/system/pai.target").exists(),
            "A lamp with sudo access is required.")
    try:
        lock = os.open("/run", os.O_RDONLY)  # released on exit, including an interrupted transfer
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        run(*sys.argv[1:])
    except BlockingIOError:
        sys.exit("Another lamp command is in progress.")
    except (OSError, ValueError, tarfile.TarError, subprocess.CalledProcessError) as error:
        sys.exit(f"on-my-lamp: {error}")
