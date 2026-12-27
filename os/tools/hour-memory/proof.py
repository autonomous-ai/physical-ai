"""Run only on an ephemeral, hosted Linux runner. No real state paths or personal data."""

import hashlib
import os
import re
import subprocess as sp
import sys
import tempfile
from pathlib import Path

from isolation import stores

if (
    os.environ.get("GITHUB_ACTIONS") != "true"
    or os.getuid() == 0
    or not Path("/run/systemd/system").is_dir()
):
    sys.exit("Requires a disposable Ubuntu Actions runner with systemd.")
os.umask(0o077)
here = Path(__file__).resolve().parent
target = Path(os.environ["CARGO_TARGET_DIR"]).resolve()
work = Path(tempfile.mkdtemp(prefix="h-", dir=Path.home())).resolve()
root = work / "l"
bind = Path("/run/pai-hour") / work.name
runner = os.getuid()
sp.run(["sudo", "install", "-d", "-m", "700", "-o", str(runner), str(bind)], check=True)
for name, path in stores.items():
    (root / path).mkdir(parents=True, exist_ok=True)
    (bind / name).mkdir()
    # Check inactive simulator folders too, even if there are no user files.
    (root / path / ".before-hour").write_bytes(os.urandom(16))


def files():
    out = {}
    for path in stores.values():
        for f in (root / path).rglob("*"):
            assert not f.is_symlink(), f
            if f.is_file():
                out[f.relative_to(root)] = f.read_bytes()
    return out


def show(data):
    h = hashlib.sha256()
    for k, v in sorted(data.items()):
        h.update(str(k).encode() + b"\0" + hashlib.sha256(v).digest())
    print(
        "regular files",
        len(data),
        "bytes",
        sum(map(len, data.values())),
        "tree SHA256",
        h.hexdigest(),
        flush=True,
    )


def phase(mode):
    props = ["ProtectSystem=strict", "ReadWritePaths=" + str(work), "UMask=0077"]
    if mode == "hour":
        props += [
            "BindPaths="
            + " ".join(
                str(bind / name) + ":" + str(root / path)
                for name, path in stores.items()
            ),
            "InaccessiblePaths=-/run/pai-setup-change -/var/lib/pai-peek",
            "ReadWritePaths=" + str(bind),
        ]
    args = [
        "sudo",
        "systemd-run",
        "--wait",
        "--pipe",
        "--collect",
        "--quiet",
        "--uid=" + str(runner),
        "--working-directory=" + str(here),
        "--setenv=CARGO_TARGET_DIR=" + str(target),
    ]
    args += ["--property=" + p for p in props]
    args += [
        sys.executable,
        "-B",
        "-u",
        str(here / "play.py"),
        str(root),
        mode,
        str(bind),
    ]
    print("stage", mode, flush=True)
    return sp.run(args, check=False).returncode


assert phase("before") == 0
before = files()
show(before)
rc = phase("hour")
after = files()
show(after)
same = before == after
print("byte-identical after stop, before restart:", same, flush=True)


def clean(data):
    signature = hashlib.sha256(b"sam").hexdigest()[:16].encode()
    assert all(
        not re.search(rb"\bSam\b|call the bank|[pr]-" + signature, v)
        for v in data.values()
    )
    print("no Sam name, id or bank marker in restored stores", flush=True)


clean(after)
if not same:
    print(
        "changed files",
        [str(f) for f in before.keys() | after.keys() if before.get(f) != after.get(f)],
    )
for name, path in stores.items():
    assert not (root / path).samefile(bind / name)
assert phase("after") == 0
clean(files())
assert same and rc == 0
