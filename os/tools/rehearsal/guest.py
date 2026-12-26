"""One leg of the rehearsal, inside the throwaway guest: starts the lamp by its target, takes notes, and powers off."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time

HERE = Path("/rehearsal")
TRIAL = Path("/opt/pai-brain-trial")
BUS = Path("/run/pai-bus")
KINDS = ("service", "socket", "path", "timer")
FIELDS = "Id ActiveState SubState Result NRestarts ConditionResult ExecMainStatus MainPID UnitFileState".split()
KEPT = ["/etc/pai", "/etc/systemd/system", "/run/systemd/system", "/run/systemd/system.control", "/opt/pai", "/var/lib/pai"]
# Pinned to cores this machine may not have: a drop-in, as a lamp's owner has them, which the switch has to leave in force.
PINNED = ("pai-name", "pai-stop")


def sh(*args, wait=60):
    done = subprocess.run(args, capture_output=True, text=True, timeout=wait)
    return done.returncode, done.stdout + done.stderr


def guest_only():
    if (Path("/run/systemd/container").read_text().strip() != "systemd-nspawn"
            or os.listdir("/sys/class/net") != ["lo"]):
        raise SystemExit("only inside the rehearsal's own guest, without a network")


def provision():
    """What setup leaves on a person's lamp, with a key that opens nothing and the model on loopback."""
    done = Path("/var/lib/pai-setup")
    sh("install", "-d", "-o", "pai", "-g", "pai", "-m", "0700", str(done))
    (done / "done").touch()
    voice = Path("/etc/pai/voice")
    key = voice / "credential"
    key.write_text("rehearsal-opens-nothing")
    key.chmod(0o600)
    second = voice / "second.json"
    said = json.loads(second.read_text())
    said["llm_base_url"] = "http://127.0.0.1:18990/v1"
    second.write_text(json.dumps(said, indent=2) + "\n")
    # The thinking asks where the build says, or where the lamp's owner says in this file.
    models = Path("/etc/pai/models")
    models.write_text("pai-thought standin http://127.0.0.1:18990/v1\n")
    models.chmod(0o644)
    env = Path("/etc/pai/body/lamp.env")
    if not env.exists():
        env.parent.mkdir(parents=True, exist_ok=True)
        env.write_text('BODY_POSES="--home 1772,2057,2034 --folded-arm 2050,2059 --stand 1772,2057,2034,2657,2602 '
                       '--gaze 782,557 --pitch-window 1670,1995 --torque on"\n')
    for name in PINNED:
        folder = Path("/etc/systemd/system/%s.service.d" % name)
        folder.mkdir(exist_ok=True)
        (folder / "rehearsal.conf").write_text("[Service]\nCPUAffinity=\n")
    sh("systemctl", "daemon-reload")
    # This machine's clock is the build machine's, which is set: without this file no alarm can be made.
    Path("/run/systemd/timesync").mkdir(exist_ok=True)
    Path("/run/systemd/timesync/synchronized").touch()
    sh("systemd-run", "--quiet", "--unit=rehearsal-standin", "/usr/bin/python3", "-I", str(HERE / "standin.py"))


def ours(pid, name):
    """Whether a process runs the trial's own file: seen by the file, as its path is the one its unit shows it."""
    try:
        return any(os.path.samefile("/proc/%s/exe" % pid, at) for at in (TRIAL / "shown" / "opt").glob("*/current/" + name))
    except OSError:
        return False


def names():
    found = set()
    for how in ("list-units", "list-unit-files"):
        _, out = sh("systemctl", how, "--all", "--plain", "--no-legend", "--no-pager", "pai-*", "lamp-*", "lampos-*")
        found |= {w[0] for w in (line.split() for line in out.splitlines()) if w}
    return sorted(n for n in found if n.rsplit(".", 1)[-1] in KINDS and "@." not in n)


def units():
    rows = {}
    for name in names():
        _, out = sh("systemctl", "show", "--property=" + ",".join(FIELDS), name)
        row = dict(line.split("=", 1) for line in out.splitlines() if "=" in line)
        pid = row.pop("MainPID", "0")
        try:
            row["exe"] = os.readlink("/proc/%s/exe" % pid) if pid != "0" else ""
        except OSError:
            row["exe"] = ""
        row["trial"] = bool(row["exe"]) and ours(pid, Path(row["exe"].removesuffix(" (deleted)")).name)
        if row.get("ActiveState") != "active":
            row["last"] = sh("journalctl", "-b", "-u", name, "-n", "4", "-o", "cat", "--no-pager")[1].strip().splitlines()
        rows[name] = row
    return rows


def topics():
    """The topics somebody has written or asked for on the bus, by their folders."""
    root = BUS.resolve()
    if not root.is_dir():
        return []
    return sorted({str(Path(at).relative_to(root)) for at, _, files in os.walk(root)
                   if files and "subs" not in Path(at).parts})


def tree():
    found = {}
    roots = KEPT + [str(p) for p in Path("/var/lib").glob("pai-*")] + [str(p) for p in Path("/var/lib").glob("lampos*")]
    for root in roots:
        for at, folders, files in os.walk(root):
            for name in folders + files:
                path = os.path.join(at, name)
                try:
                    st = os.lstat(path)
                    if os.path.islink(path):
                        what = "-> " + os.readlink(path)
                    elif os.path.isfile(path):
                        what = hashlib.sha256(Path(path).read_bytes()).hexdigest()[:12] if st.st_size < 4 << 20 else str(st.st_size)
                    else:
                        what = "folder"
                    found[path] = "%o %d:%d %s" % (st.st_mode & 0o7777, st.st_uid, st.st_gid, what)
                except OSError as error:
                    found[path] = str(error)
    return found


def settled(most):
    """Until no unit of the lamp is still starting, and then as long as a unit may need to fall over."""
    until = time.monotonic() + most
    while time.monotonic() < until:
        time.sleep(5)
        _, out = sh("systemctl", "list-jobs", "--no-legend", "--no-pager")
        if not out.strip() or "No jobs" in out:
            break
    time.sleep(30)


def voices():
    """Every trace of the old voice."""
    found = []
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            exe = os.readlink("/proc/%s/exe" % pid)
        except OSError:
            continue
        if Path(exe).name == "pai-voice":
            found.append("runs: " + exe)
    for path in ("/opt/pai/voice", "/etc/systemd/system/pai-voice.service", "/etc/systemd/system/pai-voice.service.d",
                 "/etc/systemd/system/pai.target.wants/pai-voice.service"):
        if os.path.lexists(path):
            found.append("there: " + path)
    return found


def note(out, name):
    out[name] = {"units": units(), "topics": topics(), "tree": tree(), "old_voice": voices(),
                 "failed": sh("systemctl", "--failed", "--no-legend", "--plain", "--no-pager")[1].splitlines()}
    up = [n for n, r in out[name]["units"].items() if r.get("ActiveState") == "active"]
    print("NOTED", name, len(up), "of", len(out[name]["units"]), "active", flush=True)


def schedule(**asked):
    """One request to whichever pai-schedule runs, answered in one line."""
    with socket.socket(socket.AF_UNIX) as line:
        line.settimeout(10)
        line.connect("/run/pai-schedule/call.sock")
        line.sendall(json.dumps(asked).encode() + b"\n")
        said = b""
        while not said.endswith(b"\n"):
            more = line.recv(65536)
            if not more:
                break
            said += more
    return json.loads(said)


def a_page_of_a_persons():
    """A skill somebody made on the new build, with a time of its own."""
    folder = TRIAL / "shown" / "skills" / "blue-wave"
    folder.mkdir()
    (folder / "SKILL.md").write_text("---\nname: blue-wave\ndescription: A slow blue wave.\n---\n\n# Wave\n")
    (folder / "skill.toml").write_text('[permissions]\ntopics = ["clock/local", "voice/state"]\nlight = true\n'
                                       '[schedule]\nkind = "daily"\ntime = "10:00"\n'
                                       '[[do]]\nlight = { colour = "blue", level = 2, for = "20s" }\n')
    sh("chown", "-R", "--reference=" + str(folder.parent), str(folder))
    sh("systemctl", "restart", "pai-skills.service")
    time.sleep(60)


LOOKS = 6


def alarms(out, name, add=()):
    """Sets ADD, then writes down what the lamp knows of, and what lies in its schedule's folder."""
    said = []
    try:
        for text, when in add:
            now = schedule(op="status")
            guard = {"store_id": now["store_id"], "revision": now["revision"], "request_id": "rehearsal-" + text.replace(" ", "-")}
            answer = schedule(op="set", guard=guard, text=text, when=when)
            if not answer.get("ok"):
                said.append(answer)
        # A page's own times too, which `list` leaves out. They rest for a moment when the skills' heartbeat comes late, so one look can miss them.
        known, looks = {}, {}
        for look in range(LOOKS):
            time.sleep(3 if look else 0)
            now = schedule(op="list_set")
            for item in now.get("items", []):
                looks[str(item["id"])] = looks.get(str(item["id"]), 0) + 1
            known = max(known, now, key=lambda list_: len(list_.get("items", [])))
    except (OSError, ValueError, KeyError) as error:
        known, looks = {"error": repr(error)}, {}
    out[name] = {"known": known, "looks": looks, "refused": said, "files": sorted(os.listdir("/var/lib/pai-schedule/store"))}
    print("ALARMS", name, json.dumps(out[name]), flush=True)


def step(out, name, *args, wait=300):
    began = time.monotonic()
    code, said = sh(*args, wait=wait)
    out[name] = {"exit": code, "seconds": round(time.monotonic() - began, 1), "said": said}
    print("STEP", name, "exit", code, "in", out[name]["seconds"], "s", flush=True)
    print(said[-6000:], flush=True)


def between_tries():
    """What systemd says of a unit whose start fails again and again: `inactive` between two tries, and is its next start's job there?"""
    unit = Path("/run/systemd/system/never-up.service")
    unit.write_text("[Unit]\nStartLimitIntervalSec=0\n[Service]\nType=notify\nExecStart=/bin/false\nExecStopPost=/bin/sleep 0.05\n"
                    "Restart=on-failure\nRestartSec=20ms\n")
    sh("systemctl", "daemon-reload")
    sh("systemctl", "start", "--no-block", unit.name)
    seen, until = {}, time.monotonic() + 40
    while time.monotonic() < until:
        said = dict(line.split("=", 1) for line in sh("systemctl", "show", "-p", "ActiveState", "-p", "Job", unit.name)[1].splitlines() if "=" in line)
        key = said.get("ActiveState", "?") + (" with a job" if said.get("Job", "0") not in ("", "0") else " without one")
        seen[key] = seen.get(key, 0) + 1
    sh("systemctl", "stop", unit.name)
    unit.unlink()
    sh("systemctl", "daemon-reload")
    print("BETWEEN TRIES", seen, flush=True)


def main(leg):
    guest_only()
    out = {}
    try:
        provision()
        step(out, "start", "systemctl", "start", "pai.target")
        settled(90)
        note(out, "started")
        if leg == "switch":
            alarms(out, "alarms, before", [("set before", {"kind": "daily", "time": "07:00"})])
            script = str(TRIAL / "barm-steps.sh")
            step(out, "on", "sh", script, "on", str(TRIAL))
            settled(90)
            step(out, "check", "sh", script, "check")
            note(out, "on it")
            alarms(out, "alarms, switched", [("set on the new build", {"kind": "daily", "time": "08:00"})])
            step(out, "back", "sh", script, "back")
            settled(90)
            note(out, "back")
            alarms(out, "alarms, back")
            # Once more, with an alarm of a kind the old build may not know: what the way back does to all the others.
            step(out, "on again", "sh", script, "on", str(TRIAL))
            settled(90)
            a_page_of_a_persons()
            alarms(out, "alarms, switched again", [
                ("a new kind", {"kind": "weekdays", "time": "09:00"}), ("rings soon", {"kind": "after", "seconds": 150})])
            due = time.monotonic() + 150
            step(out, "back again", "sh", script, "back")
            settled(90)
            time.sleep(max(0, due + 5 - time.monotonic()))
            alarms(out, "alarms, back again")   # "rings soon" is due by now: it waits to be said, or was said
            step(out, "on, the third time", "sh", script, "on", str(TRIAL))
            settled(90)
            alarms(out, "alarms, switched the third time")
        else:
            between_tries()
    finally:
        (HERE / "notes.json").write_text(json.dumps(out))
        with open(HERE / "journal.txt", "w") as journal:
            subprocess.run(["journalctl", "-b", "--no-pager", "-o", "short-monotonic"], stdout=journal, timeout=60)
    (HERE / "whole").touch()


if __name__ == "__main__":
    main(sys.argv[1])
