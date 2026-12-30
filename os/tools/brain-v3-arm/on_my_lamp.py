"""Select an ARM64 build, prepare arm.py's inputs and drive one lamp over SSH."""
import argparse
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import arm

REPO = "autonomous-ai/physical-ai"
TESTED = "first/brain-v3-lamp"
NEWEST = "first/brain-v3"
ACTS_LATER = "os/acts/later.json"
# What is the same for every lamp of one build: its artifact, source and fetched models, by sha.
CACHE = Path(os.environ.get("ON_MY_LAMP_CACHE", "~/.cache/lampos-brain-v3-arm")).expanduser()
MARKER = ".lampos-brain-v3-arm-cache"


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args], text=True).strip()


def choices(branch, commits, runs):
    """History order, including second parents. Only native runs in this repository."""
    by_sha = {}
    for run in runs:
        if (run["event"] in ("workflow_dispatch", "push") and run["conclusion"] == "success"
                and run["head_repository"] and run["head_repository"]["full_name"] == REPO):
            by_sha.setdefault(run["head_sha"], run["id"])
    for sha in commits:
        if sha in by_sha:
            yield sha, by_sha[sha]
        if branch == TESTED:
            break  # A missing tested build must never silently select an older one.


def select(branch):
    ref = "refs/remotes/origin/" + branch
    try:
        git("fetch", "--quiet", "--no-tags", "origin", "+refs/heads/" + branch + ":" + ref)
    except subprocess.CalledProcessError:
        sys.exit(f"Could not fetch {branch}. Check access and that the team has published it.")
    head = git("rev-parse", ref)
    commits = [head] if branch == TESTED else git("rev-list", "--date-order", head).splitlines()
    url = f"repos/{REPO}/actions/workflows/lampos-arm64.yml/runs?status=success&per_page=100"
    if branch == TESTED:
        url += "&head_sha=" + head
    # Artifacts expire after seven days. Do not walk the repository's entire Actions history.
    runs = []
    for page in range(1, 11):
        batch = json.loads(subprocess.check_output(["gh", "api", url + f"&page={page}"]))["workflow_runs"]
        runs.extend(batch)
        if len(batch) < 100 or next(choices(branch, commits, runs), (None,))[0] == head:
            break
        # Runs are newest first. Stop once even the earliest remaining run predates the candidate commit.
        candidate = next(choices(branch, commits, runs), None)
        if candidate and batch[-1]["created_at"] < datetime.fromtimestamp(
                int(git("show", "-s", "--format=%ct", candidate[0])), timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"):
            break
    for sha, run in choices(branch, commits, runs):
        items = json.loads(subprocess.check_output(["gh", "api",
                            f"repos/{REPO}/actions/runs/{run}/artifacts?per_page=100"]))["artifacts"]
        if any(a["name"] == "lampos-arm64-" + sha and not a["expired"] for a in items):
            return sha, run
    sys.exit(f"No available green ARM64 build for {branch}. Ask for a fresh run, or fetch full history if shallow.")


def checked(path, spec):
    if path.stat().st_size != spec["bytes"] or arm.sha256(path) != spec["sha256"]:
        raise arm.Refused(f"wrong size or SHA-256 for {path.name}")


def model(entry, dest):
    """Only a listed, verified file ever goes to the lamp. Archives are verified twice."""
    spec = entry.get("archive", entry)
    raw = dest.with_suffix(dest.suffix + f".{os.getpid()}.download")
    part = dest.with_suffix(dest.suffix + f".{os.getpid()}.part")
    if not entry["url"].startswith("https://"):
        raise arm.Refused("expected an HTTPS model URL")
    with urllib.request.urlopen(entry["url"], timeout=120) as src, raw.open("wb") as out:
        shutil.copyfileobj(src, out)
    checked(raw, spec)
    if "archive" in entry:
        with tarfile.open(raw) as archive, part.open("wb") as out:
            member = archive.getmember(spec["member"])
            if not member.isfile() or member.size != entry["bytes"]:
                raise arm.Refused(f"invalid member for {dest.name}")
            shutil.copyfileobj(archive.extractfile(member), out)
        raw.unlink()
    else:
        raw.rename(part)
    checked(part, entry)
    part.rename(dest)  # Only a verified file ever has the final name.


def cached_model(entry, cache, dest):
    """A cached model is used only once it passes the same check, else it is fetched again."""
    try:
        checked(cache, entry)
    except (OSError, arm.Refused):
        model(entry, cache)
    shutil.copyfile(cache, dest)


def intact(build):
    """Every file the cached artifact's SHA256SUMS lists is there with its hash."""
    try:
        names = [line.split()[1].lstrip("*") for line in (build / "SHA256SUMS").read_text().splitlines()
                 if line.strip()]
        arm.sums(build, names)
        return True
    except (OSError, IndexError, arm.Refused):
        return False


def artifact(cache, sha, run):
    """The build's artifact, downloaded once; a partial download never takes the final name."""
    build = cache / "build"
    if not intact(build):
        shutil.rmtree(build, ignore_errors=True)
        part = Path(tempfile.mkdtemp(dir=cache, prefix="build."))
        subprocess.run(["gh", "run", "download", str(run), "-R", REPO, "-n", "lampos-arm64-" + sha,
                        "-D", part], check=True)
        part.rename(build)
    return build


def source(cache, sha):
    """The chosen commit's product files, archived once without changing the developer's checkout."""
    tar = cache / "source.tar"
    if not tar.is_file():
        part = cache / f"source.tar.{os.getpid()}"
        with part.open("wb") as out:
            subprocess.run(["git", "-C", ROOT, "archive", sha, arm.PRODUCT, arm.INSTALL, arm.SDK_LIST,
                            arm.BRIEFS, "os/crates/tasks/script-helper", "sdk/python/src/pai", "skills"],
                           check=True, stdout=out)
        part.replace(tar)
    return tar


def remote(lamp, command, *args, data=None, capture=False):
    host = lamp if "." in lamp else lamp + ".local"
    script = (HERE / "lamp_side.py").read_text()
    cmd = shlex.join(["sudo", "-n", "python3", "-IBc", script, command, *args])
    return subprocess.run(["ssh", "-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=15",
                           "orangepi@" + host, cmd], stdin=data or subprocess.DEVNULL,
                          stdout=subprocess.PIPE if capture else None, check=True).stdout


def prepare(tmp, branch, sha, run, lamp):
    """One arm at a time uses the cache; a second waits, then reuses what the first fetched."""
    CACHE.mkdir(parents=True, exist_ok=True)
    # The cache removes old builds, so it must be a folder this tool made, never one it was pointed at.
    marker = CACHE / MARKER
    if not marker.is_file():
        if any(CACHE.iterdir()):
            raise arm.Refused(f"{CACHE} is not empty and has no {MARKER}. Name a new folder for the cache.")
        marker.touch()
    with (CACHE / ".lock").open("a+") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            lock.seek(0)
            print(f"Another arm (pid {lock.read().strip() or '?'}) is fetching this build. "
                  "Waiting for it to finish.", flush=True)
            fcntl.flock(lock, fcntl.LOCK_EX)
        lock.truncate(0)
        lock.write(str(os.getpid()))
        lock.flush()
        return gather(tmp, branch, sha, run, lamp)


def gather(tmp, branch, sha, run, lamp):
    src, art = tmp / "source", tmp / "build"
    cache, models = CACHE / sha, CACHE / "models"
    # Keep only the build being armed; every lamp of it reuses it, an older one is not needed again.
    # Only folders named as a commit are this tool's builds.
    for old in CACHE.iterdir():
        if old.is_dir() and old != cache and re.fullmatch(r"[0-9a-f]{40}", old.name):
            shutil.rmtree(old)
    cache.mkdir(exist_ok=True)
    models.mkdir(exist_ok=True)
    for part in [*cache.glob("build.*"), *cache.glob("source.tar.*")]:
        shutil.rmtree(part) if part.is_dir() else part.unlink()  # Left by an interrupted arm.
    src.mkdir()
    # This run writes its lamp's script and files beside the binaries, so it works on a copy.
    shutil.copytree(artifact(cache, sha, run), art)
    if (art / "TREE").read_text().strip() != git("rev-parse", sha + "^{tree}"):
        raise arm.Refused("the artifact was built from a different source tree")
    subprocess.run(["tar", "-xf", source(cache, sha), "-C", src], check=True)
    script, binaries, required = arm.plan(art, src, take=("pai-body",), home=True)
    if not {"pai-body", "pai-act"}.issubset(binaries):
        raise arm.Refused("the trial requires both pai-act and pai-body from this build")
    (art / "switch.sh").write_text(script)
    manifest = json.loads((src / arm.PRODUCT / "models.json").read_bytes())["models"]
    entries = {e["path"].removeprefix("/opt/pai/"): e for e in manifest}
    if len({Path(row.split()[1]).name for row in required}) != len(required):
        raise arm.Refused("two required models share a filename")
    # Models are kept by their own SHA-256, one copy for every build that lists them.
    listed = {e["sha256"] for e in manifest}
    for old in models.iterdir():
        made = re.fullmatch(r"[0-9a-f]{64}(\.\d+\.(download|part))?", old.name)
        if made and old.is_file() and old.name not in listed:
            old.unlink()  # Unlisted by this build, or a partial download.
    found = json.loads(remote(lamp, "inventory", json.dumps(required), capture=True))
    files = art / "files"
    files.mkdir()
    for row in required:
        digest, path = row.split()
        if digest not in found:
            print("Fetching", Path(path).name, flush=True)
            name = Path(path).name
            cached_model(entries[path], models / entries[path]["sha256"], files / name)
    info = {"branch": branch, "sha": sha, "run": run, "date": git("show", "-s", "--format=%cI", sha)}
    (art / "build.json").write_text(json.dumps(info))
    shutil.copyfile(HERE / "lamp_side.py", art / "lamp_side.py")
    bundle = tmp / "send.tar"
    with tarfile.open(bundle, "w") as out:
        for name in binaries + ["switch.sh", "build.json", "lamp_side.py"] + ["files/" + p.name for p in files.iterdir()]:
            out.add(art / name, arcname=name, recursive=False)
    return bundle


def main(argv):
    p = argparse.ArgumentParser(prog="on-my-lamp.sh", description="Try Brain v3 until the lamp restarts.")
    sub = p.add_subparsers(dest="action", required=True)
    for action in ("on", "check", "back"):
        cmd = sub.add_parser(action, allow_abbrev=False)
        cmd.add_argument("lamp", metavar="LAMP", help="lamp-XXXX, its .local name or IP address")
        if action == "on":
            cmd.add_argument("--newest", action="store_true", help="use the newest green developer build")
    args = p.parse_args(argv)
    lamp = args.lamp
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.-]*", lamp):
        p.error("give the lamp's name or IPv4 address")
    if args.action == "check":
        remote(lamp, "check")
        return
    if args.action == "on":
        branch = NEWEST if args.newest else TESTED
        sha, run = select(branch)
        # The checked-out library and the selected build must agree, even for a green
        # second parent. A missing file in both trees must never count as agreement.
        policy = git("ls-tree", "HEAD", "--", ACTS_LATER)
        if not policy or git("ls-tree", sha, "--", ACTS_LATER) != policy:
            raise arm.Refused(f"Cannot verify the acts withheld in {sha[:10]}. "
                              "Update your checkout and wait for a build with the same act list.")
        print(f"Try {branch} {sha[:10]} on {lamp} until you switch back or restart.")
        print("The lamp will keep one private backup of its data before the first switch.")
    else:
        print(f"Return {lamp} to its installed software.")
        print("Keep what changed during the trial. The private backup stays on the lamp.")
    print("The arm stays on and moves by itself. Stay a metre beyond its reach. Mute stays as set.")
    if input("Continue? [y/N] ").strip().lower() not in ("y", "yes"):
        print("No change.")
        return
    if args.action == "back":
        remote(lamp, "back")
        return
    with tempfile.TemporaryDirectory() as tmp:
        bundle = prepare(Path(tmp), branch, sha, run, lamp)
        print("Sending the checked build to", lamp, flush=True)
        with bundle.open("rb") as data:
            remote(lamp, "on", arm.sha256(bundle), str(bundle.stat().st_size), data=data)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except subprocess.CalledProcessError as error:
        sys.exit(f"{error.cmd[0]} failed ({error.returncode}). Use check to see what is running.")
    except (OSError, EOFError, ValueError, arm.Refused, tarfile.TarError) as error:
        sys.exit(f"on-my-lamp: {error}")
