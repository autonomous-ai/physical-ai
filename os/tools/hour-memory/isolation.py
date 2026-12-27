"""How the persistent directories in Pipeline's systemd plan are named by pai-sim."""

import os
from pathlib import Path

# In a single private namespace the parent and the children adopt the same mounts.
# The last three directories are witnesses only. The simulator has no such services.
stores = {
    "pai-memory": "memory",
    "pai-eyes": "faces",
    "pai-schedule": "schedule",
    "pai-thought": "brain/seen",
    "pai-tasks": "tasks",
    "pai-skills-state": "skills-state",
    "pai-seen": "seen",
    "pai-hermes": "hermes",
    "pai-openclaw": "openclaw",
}


def check(root, hour):
    assert not (root / "owner").exists()
    for name, path in stores.items():
        here = root / path
        assert (
            here.is_mount()
            or os.path.ismount(here)
            or any(
                line.split()[4] == str(here)
                for line in Path("/proc/self/mountinfo").read_text().splitlines()
            )
        ), name
        assert here.samefile(hour / name), name
        assert not list(here.iterdir()), name
    print("all nine bind targets verified empty, before first start", flush=True)


def check_open_files(root, bind):
    """Before speech, inspect every member of this transient unit from its own namespace."""
    assert (root / "memory/Pages/forgot").read_bytes() == (
        root / "brain/seen/forgot"
    ).read_bytes()
    group = Path("/sys/fs/cgroup") / Path(
        "/proc/self/cgroup"
    ).read_text().strip().split("::")[-1].lstrip("/")
    members = (group / "cgroup.procs").read_text().split()
    observed = set()
    for pid in members:
        p = Path("/proc") / pid
        try:
            observed.add((p / "comm").read_text().strip())
            for name, path in stores.items():
                target = p / "root" / str(root / path).lstrip("/")
                assert target.samefile(bind / name), name
            for f in (p / "fd").iterdir():
                try:
                    dest = Path(os.readlink(f))
                except FileNotFoundError:
                    continue
                if dest.is_relative_to(root) and dest.exists():
                    assert f.samefile(dest), "open descriptor holds underlying file"
        except FileNotFoundError:
            if p.exists():
                raise
    assert {
        "pai-memory",
        "pai-thought",
        "pai-world",
        "pai-schedule",
        "pai-mind",
        "hour-people",
    } <= observed, observed
    print("mounts and descriptors checked on", len(members), "processes", flush=True)
