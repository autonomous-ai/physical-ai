#!/usr/bin/env python3
# Host test for body-v2/put.sh file: how a Mac gets the kit's own lamp-body. No lamp, no network: the release is a file:// address.
#   python3 body-v2-test.py
import hashlib, os, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__)); bad = []


def check(name, ok, said):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else "\n     " + repr(said)))
    if not ok: bad.append(name)


def go(there=None, release=b"the program"):
    """put.sh file on a Mac whose ~/.factory-lamp has this lamp-body (None: none), with this in the release (None: not there)."""
    with tempfile.TemporaryDirectory() as d:
        kit = d + "/body-v2"; os.mkdir(kit); shutil.copy(HERE + "/body-v2/put.sh", kit)
        open(kit + "/lamp-body.sha256", "w").write(hashlib.sha256(b"the program").hexdigest() + "  abc123/lamp-body\n")
        at = d + "/home/.factory-lamp/body-v2/abc123/lamp-body"
        if there is not None: os.makedirs(os.path.dirname(at)); open(at, "wb").write(there)
        if release is not None: open(d + "/asset", "wb").write(release)
        r = subprocess.run(["bash", kit + "/put.sh", "file"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True, env={**os.environ, "HOME": d + "/home", "BODY_V2_URL": "file://" + d + "/asset"})
        folder = os.path.dirname(at); left = sorted(os.listdir(folder)) if os.path.isdir(folder) else []
        return r.returncode, r.stdout.strip() == at, open(at, "rb").read() if os.path.exists(at) else None, os.path.exists(at) and os.access(at, os.X_OK), left, r.stdout.strip()


r = go(there=b"the program", release=None); check("there already: no download", r[:3] == (0, True, b"the program"), r)
r = go(); check("not there: downloaded, checked, runnable, and only its path is said", r[:4] == (0, True, b"the program", True) and r[4] == ["lamp-body"], r)
r = go(release=b"another program"); check("another program in the release: not taken, nothing left behind", r[0] == 1 and r[2] is None and r[4] == [] and "did not come from" in r[5], r)
r = go(release=None); check("no release or no internet: it says so", r[0] == 1 and r[2] is None and r[4] == [] and "copy it from the bench Mac" in r[5], r)
r = go(there=b"changed", release=b"the program"); check("a changed file on this Mac is refused, not replaced", r[0] == 1 and r[2] == b"changed" and "is not the lamp-body" in r[5], r)
print("\n" + ("all passed" if not bad else "FAILED: " + "; ".join(bad))); sys.exit(bool(bad))
