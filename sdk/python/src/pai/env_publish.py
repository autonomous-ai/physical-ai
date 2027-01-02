"""Send an environment you made to the site, and open one that somebody else sent."""
from __future__ import annotations

import difflib
import functools
import hashlib
import http.client
import io
import json
import re
import shutil
import ssl
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path
from urllib.parse import urlsplit

from . import env_check, env_submit, environments
from .errors import LampError
from .store import client as store

LIMIT, FILES = 20_000_000, 60
GUIDES = {"AGENTS.md", "CLAUDE.md"}
WAIT_S, EVERY_S = 900, 3
SKIP = {"__pycache__", "node_modules", "venv"}


class Unreachable(LampError):
    """The site did not answer."""


class Interrupted(Unreachable):
    """A relay between here and the site answered in its place (502 to 504), or the line broke: safe to ask again."""


# What a broken line raises. No connection at all, a refused one and a timeout are not in it: those are said at once.
BROKEN = (ConnectionResetError, ConnectionAbortedError, BrokenPipeError, ssl.SSLEOFError,
          http.client.IncompleteRead, http.client.BadStatusLine)
RETRY_S = 60                    # no new try begins later than this; the pauses are env_submit.RETRY_PAUSES


def pack(folder):
    from .upload_guard import credential_error

    out, left, count = io.BytesIO(), LIMIT, 0
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(folder.rglob("*")):
            rel = path.relative_to(folder)
            if path.is_dir() or rel.as_posix() in GUIDES or any(p.startswith(".") or p in SKIP for p in rel.parts):
                continue
            with path.open("rb") as stream:
                store.check_upload_file(stream.fileno())
                data = stream.read(left + 1)
            left, count = left - len(data), count + 1
            if left < 0 or count > FILES:
                raise ValueError(f"Keep an environment to {FILES} files and {LIMIT // 1_000_000} MB.")
            if error := credential_error(rel.as_posix(), data):
                raise ValueError(error)
            archive.writestr(rel.as_posix(), data)
    return out.getvalue()


def submit(args, folder):
    """Check the folder, send it, and wait while the site checks that it draws. Then it is its author's to see, until it is approved."""
    folder = folder.resolve()
    name = folder.name
    if not (folder / "environment.json").is_file():
        raise ValueError(f"{folder} has no environment.json. Create an environment with pai env new.")
    try:
        env_check._validate(folder)
        body = pack(folder)
    except (OSError, SyntaxError, KeyError, TypeError) as error:
        raise ValueError(f"Cannot submit {name}: {error}") from error
    with zipfile.ZipFile(io.BytesIO(body)) as archive:
        files = [{"path": f.filename, "bytes": f.file_size} for f in archive.infolist()]
    if args.dry_run:
        if args.json:
            print(json.dumps({"environment": name, "files": files}))
        else:
            print(f"{name} is valid. Dry run. Nothing sent.")
            for item in files:
                print(f"  {json.dumps(item['path'])}  {item['bytes']} bytes")
        return 0
    site, token = env_submit.site(), env_submit.credential()
    answer = env_submit.request("POST", f"/api/environments/{name}", token, body)
    if answer.get("state") == "checking" and not args.json:
        print(f"Sent {name}. Checking that it draws. This can take a few minutes.", file=sys.stderr)
    answer = _checked(name, token, answer)
    state, link = answer.get("state"), f"{site}/{name}"
    if state not in ("waiting", "live"):
        why = _words(answer.get("message") or "The site did not say why.", 500)
        raise LampError(f"{name} was not accepted. {why}" + (" The approved version stays as it was." if answer.get("approved") else ""))
    if args.json:
        print(json.dumps({"environment": name, "url": link, "state": state}))
    elif state == "live":
        print(f"{name} is on the site, and this version is approved: {link}")
    else:
        print(f"{name} works: {link}\n"
              "Only you can see it, signed in, until the site's team approves it. You can already submit programs there. "
              + ("Everyone else keeps the approved version until then. " if answer.get("approved") else "")
              + f"To take it off the site, run pai env submit {name} --remove.")
    return 0


def _checked(name, token, answer):
    """What the site says once it has looked at it. Ctrl-C only stops the waiting."""
    until = time.monotonic() + WAIT_S
    while answer.get("state") == "checking":
        if time.monotonic() > until:
            raise LampError(f"The site is still checking {name}. Open {env_submit.site()}/{name}, signed in, in a few minutes.")
        time.sleep(EVERY_S)
        answer = env_submit.request("GET", f"/api/environments/{name}/status", token)
    return answer


def remove(args, name):
    if not re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", name):
        raise ValueError("Give the environment's ID, such as desk-bell.")
    env_submit.request("DELETE", f"/api/environments/{name}", env_submit.credential())
    print(json.dumps({"environment": name, "removed": True}) if args.json else f"{name} is off the site.")
    return 0


def _patient(ask):
    """`ask`, and when it was interrupted, again after a growing pause, a few times. Only for reading: nothing that
    sends a program or an environment comes through here."""
    @functools.wraps(ask)
    def asked(*args):
        until = time.monotonic() + RETRY_S
        for tried, pause in enumerate(env_submit.RETRY_PAUSES):
            try:
                return ask(*args)
            except Interrupted:
                if time.monotonic() + pause > until:
                    raise
                if not tried:
                    print(f"Could not reach {env_submit.site()}. Trying again…", file=sys.stderr, flush=True)
                time.sleep(pause)
        return ask(*args)
    return asked


def _get(path, most, *, anyone=False):
    """A file of the site, or None when there is no such thing. Signed in, it is asked for as that person: an environment
    that is not approved yet is its author's alone. No redirects, so the sign-in goes nowhere else.
    ``anyone``: what everybody may read, asked for without the sign-in."""
    token = None if anyone else env_submit.signed_in()
    origin = urlsplit(env_submit.site())
    connect = http.client.HTTPSConnection if origin.scheme == "https" else http.client.HTTPConnection
    connection = connect(origin.hostname, origin.port, timeout=45)
    try:
        connection.request("GET", path, headers={"Authorization": f"Bearer {token}"} if token else {})
        response = connection.getresponse()
        if response.status == 404:
            return None
        if response.status == 401:      # (Unreachable, so what is already here still opens)
            raise Unreachable("Your sign-in expired. Run pai login, then retry.")
        if response.status in (502, 503, 504):
            raise http.client.BadStatusLine(str(response.status))
        if response.status != 200:
            raise http.client.HTTPException()
        data = response.read(most + 1)
        if len(data) > most:
            raise http.client.HTTPException()
        if response.length:             # (read() with a size does not say that the line broke before the end)
            raise http.client.IncompleteRead(data, response.length)
        return data
    except (OSError, http.client.HTTPException) as error:
        kind = Interrupted if isinstance(error, BROKEN) else Unreachable
        raise kind(f"Could not reach {env_submit.site()}. Check your connection and try again.") from error
    finally:
        connection.close()


@_patient
def published(name):
    """What the site says of an environment somebody sent it, or None when the site has none. Any other answer, such as
    a sign-in page of the network, does not say that."""
    data = _get(f"/api/environments/{name}", 2_000_000)
    if data is None:
        return None
    try:
        found = json.loads(data)
    except ValueError:
        found = None
    if not isinstance(found, dict) or found.get("id") != name:
        raise Unreachable(f"Could not read what {env_submit.site()} says about {name}. Try again in a few minutes.")
    return found


class Counting(threading.Thread):
    """The environments that count for a total in the hackathon, by the site's own list, asked for beside other work.
    Nobody has to wait for it: no connection, a slow one or a strange answer is no names."""

    def __init__(self):
        super().__init__(name="environments that count", daemon=True)
        self._names = []
        self.start()

    def run(self):
        try:
            said = json.loads(_get("/api/hackathon", 5_000_000, anyone=True) or "{}")
            self._names = [name for name in said["environments"][:50] if re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", name)]
        except Exception:               # (whatever it is, the list of this computer stands by itself)
            pass

    def names(self, within):
        self.join(within)
        return list(self._names)


def _downloads():
    from .sim_background import state_root
    return state_root() / "site-environments"


def from_site(name):
    """Whether the registered environment is a copy the site gave us: it takes programs for a score."""
    return environments.created(name) == (_downloads() / name).resolve()


def _words(value, most=80):
    """Somebody else's words, safe to print in a terminal."""
    return "".join(c for c in str(value) if c.isprintable())[:most]


def fetch(name, trust):
    """Bring the site's copy of `name` here if it has one, and register it. False when the site has none.
    Its room is JavaScript and its starter is Python, both somebody else's: the first time needs --trust."""
    if not re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", name):
        return False
    folder = _downloads() / name
    mine = environments.created(name)
    if mine is not None and mine != folder.resolve():
        return False
    # A copy that is here opens at once, connection or not: then the site is asked only once.
    found = (published if mine is None else published.__wrapped__)(name)
    if found is None:
        return False
    # The version and the site it came from: a change of either is somebody's new code.
    stamp = hashlib.sha256(f"{env_submit.site()} {found.get('digest')}".encode()).hexdigest()
    mark = _downloads() / f"{name}.version"
    if mine is not None and mark.is_file() and mark.read_text("utf-8") == stamp:
        return True
    if not trust:
        raise ValueError(f"{name} was made by {_words(found.get('author'))} and {'has a new version on' if mine else 'comes from'} {env_submit.site()}. "
                         f"It runs their code on your computer. If you trust it, run pai env open {name} --trust.")
    data = _patient(_get)(f"/api/environments/{name}/source", LIMIT + 1_000_000)
    if data is None:
        return False
    _downloads().mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=_downloads()) as temp:
        fresh = Path(temp).resolve() / name
        _unpack(data, fresh)
        if folder.exists():
            folder.rename(Path(temp) / "previous")
        shutil.move(fresh, folder)
    environments.remember(folder)
    mark.write_text(stamp, "utf-8")
    return True


def bring(name, trust):
    """fetch() for pai env open. Only a name this computer does not know, or a copy the site gave us, is asked for, and
    what is already here opens without a connection."""
    from .env_new import bundled
    known = environments.catalog()["entries"]
    ours = name in known and from_site(name)
    if (name in known or bundled(name)) and not ours:
        return False
    try:
        return fetch(name, trust)
    except Unreachable:
        if ours or difflib.get_close_matches(name, known, n=1, cutoff=0.75):
            return ours             # (a misspelled name is told so, connection or not)
        raise


def _unpack(data, folder):
    left = LIMIT
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            entries = archive.infolist()
            if len(entries) > FILES:
                raise ValueError
            for entry in sorted(entries, key=lambda e: not e.filename.startswith("room/" + folder.name + ".ts")):
                rel = Path(entry.filename)
                # The same list the validator keeps, so nothing lands here that an environment may not have.
                if (rel.is_absolute() or ".." in rel.parts or "\\" in entry.filename or entry.filename != rel.as_posix()
                        or entry.file_size > left or not env_check._allowed(rel, folder)):
                    raise ValueError
                with archive.open(entry) as stream:
                    content = stream.read(left + 1)
                left -= len(content)
                if left < 0:
                    raise ValueError
                (folder / rel).parent.mkdir(parents=True, exist_ok=True)
                (folder / rel).write_bytes(content)
        if environments.read(folder / "environment.json").get("name") != folder.name:
            raise ValueError
    except (ValueError, OSError, RuntimeError, NotImplementedError, zipfile.BadZipFile) as error:
        raise LampError(f"The site sent something that is not the environment {folder.name}. Try again later.") from error
