"""Local robot selection. Discovery never changes the user's default."""

from __future__ import annotations

import ipaddress
import json
import uuid
from contextlib import contextmanager
import os
from pathlib import Path
import re
import socket
import tempfile
import threading
import time
from typing import Any
from urllib.parse import urlsplit

from . import client
from .errors import LampError, NotConnected

_LABEL = re.compile(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", re.I | re.ASCII)


def environment() -> str:
    return os.environ.get("ROBOT", "").strip()


MODELS = ("lamp", "reachy-mini")


def _file() -> Path:
    from .store.client import home
    return home() / "robots.json"


def valid(name):
    if not isinstance(name, str) or not _LABEL.fullmatch(name):
        raise ValueError("Use a robot name of up to 63 letters, digits and internal hyphens.")
    return name


def add(db, model, name=None, host=None):
    items = db["robots"]
    if name is None:
        name = model
        index = 1
        while name in items:
            index += 1
            name = f"{model}-{index}"
    if valid(name) in items:
        raise ValueError(f"Robot {name} already exists. Choose another name.")
    items[name] = {"model": model, **({"host": host} if host else {"id": uuid.uuid4().hex})}
    return name


def _legacy_target():
    """rc9 saved one lamp address, independent of the Store and site credentials."""
    root = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    path = root / "pai" / "robot"
    try:
        address = path.read_text(encoding="utf-8").strip()
    except FileNotFoundError:
        return ""
    except (OSError, UnicodeError) as error:
        raise ValueError(f"Cannot read the previous robot selection at {path}.") from error
    if not address or any(c.isspace() for c in address):
        raise ValueError(f"Check the previous robot selection at {path} before choosing a robot.")
    return address


def read():
    path = _file()
    try:
        db = json.loads(path.read_text(encoding="utf-8"))
        items = db["robots"]
        if not isinstance(items, dict) or db["current"] not in items:
            raise ValueError
        ids = set()
        for name, item in items.items():
            valid(name)
            if item["model"] not in MODELS:
                raise ValueError
            if "id" in item:
                key = item["id"]
                if "host" in item or not re.fullmatch("[a-f0-9]{32}", key) or key in ids:
                    raise ValueError
                ids.add(key)
            elif not isinstance(item["host"], str) or not item["host"]:
                raise ValueError
        return db
    except FileNotFoundError:
        return None
    except (OSError, KeyError, ValueError, TypeError) as error:
        raise ValueError(f"Cannot read robot names. Check {path}.") from error


@contextmanager
def registry():
    """Serialize selection and lifecycle changes, including on Windows."""
    from . import sim_background
    path = _file()
    try:
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with path.with_suffix(".lock").open("a+b") as lock:
            deadline = time.monotonic() + 5
            while True:
                try:
                    sim_background._exclusive(lock.fileno())
                    break
                except BlockingIOError:
                    if time.monotonic() >= deadline:
                        raise ValueError("Another robot command is running. Try again shortly.") from None
                    time.sleep(0.05)
            old = read()
            before = json.dumps(old)
            db = old or {"robots": {}}
            if not old:
                db["current"] = add(db, "lamp")
                address = _legacy_target()
                if address:
                    label = address.partition(":")[0].removesuffix(".local")
                    if not _LABEL.fullmatch(label) or label in db["robots"]:
                        label = "previous-lamp"
                    db["current"] = add(db, "lamp", label, host=address)
            yield db
            if before != json.dumps(db):
                with tempfile.NamedTemporaryFile(dir=path.parent, delete=False, mode="w", encoding="utf-8") as out:
                    temp = Path(out.name)
                try:
                    temp.write_text(json.dumps(db) + "\n", encoding="utf-8")
                    temp.replace(path)
                finally:
                    temp.unlink(missing_ok=True)
    except LampError:
        # Connection and gesture errors can also inherit OSError.
        raise
    except (OSError, sim_background.SimFailed) as error:
        raise ValueError(f"Could not manage robots in {path.parent}: {error}") from error


def simulator(ident=None):
    from . import sim_background
    return sim_background.background_address(ident)


def named_address(host):
    """Resolve a registered name without changing selection or starting a robot."""
    if not isinstance(host, str) or not _LABEL.fullmatch(host):
        return host
    db = read()
    if not db or host not in db["robots"]:
        return host
    item = db["robots"][host]
    if "host" in item:
        return item["host"]
    address = simulator(item["id"])
    if not address:
        raise NotConnected(f"{host} is stopped. Run pai robot start {host}.")
    return address


def selected():
    db = read()
    if not db:
        return _legacy_target()
    item = db["robots"][db["current"]]
    if "host" in item:
        return item["host"]
    return simulator(item["id"])


def default() -> tuple[str, str]:
    """Python programs receive the runtime address in ROBOT, or use the selected robot."""
    if address := environment():
        return address, "environment"
    if address := selected():
        return address, "saved"
    return "", ""


def local(target: str) -> str:
    """A bare local device label is shorthand for its mDNS name. Keep URLs and IPs intact."""
    host, sep, port = target.strip().partition(":")
    if _LABEL.fullmatch(host) and host.lower() != "localhost" and not host.isdecimal() and (not sep or port.isdecimal()):
        return host + ".local" + sep + port
    return target.strip()


def kind(info: dict[str, Any]) -> str:
    metadata = info.get("metadata")
    value = metadata.get("robot_kind") if isinstance(metadata, dict) else None
    if isinstance(value, str) and re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", value):
        return value
    return "unknown"


def identify(target: str) -> str:
    with client.connect(target, timeout=3) as connection:
        info = connection.server_info
        if info.get("name") not in ("lamp-bridge", client.SIMULATED_BRIDGE):
            raise NotConnected(f"{target} did not identify itself as a robot bridge")
        model = kind(info)
        return "lamp" if model == "unknown" and info["name"] == "lamp-bridge" else model


def _look_up(host: str, port: int | None) -> list[tuple[Any, ...]]:
    """``host``'s IPv4 addresses, or, where it has none, its IPv6 ones. On a Mac a robot's IPv6
    address takes 5 s to come (measured on 2 January), so both are asked for side by side and
    IPv4's answer doesn't wait for the other. OSError, as the lookup said it, where neither is found."""
    def ask(family: int) -> list[tuple[Any, ...]]:
        return socket.getaddrinfo(host, port, family, socket.SOCK_STREAM)

    ipv6: list[tuple[Any, ...]] = []

    def beside() -> None:
        try:
            ipv6.extend(ask(socket.AF_INET6))
        except OSError:
            pass  # what IPv4's lookup says is said

    asking = threading.Thread(target=beside, name="robot lookup", daemon=True)
    asking.start()
    try:
        return ask(socket.AF_INET)
    except OSError:
        asking.join()
        if not ipv6:
            raise
        return ipv6


def probe(name: str) -> tuple[str, str]:
    target = local(name)
    if not target or any(c.isspace() or c in "/?#@" for c in target):
        raise ValueError("use a robot name or address with an optional port")
    parts = urlsplit(client._url(target, client.DEFAULT_PORT))
    host = parts.hostname or ""
    at = target
    try:
        ipaddress.ip_address(host)
    except ValueError:
        if not all(_LABEL.fullmatch(part) for part in host.split(".")):
            raise ValueError("invalid robot name") from None
        try:
            entries = _look_up(host, parts.port)
        except OSError as error:
            raise NotConnected(f"cannot resolve {host}: {error}") from error
        # A robot's name often has an IPv6 address beside its one IPv4 address: still one robot.
        found = {entry[4][0] for entry in entries}
        if len({each for each in found if ":" not in each} or found) > 1:
            raise ValueError(f"{host} has multiple addresses; select one explicitly")
        address = entries[0][4][0]
        if ":" not in address:  # found once, never looked up again to connect
            at = f"{address}:{parts.port or client.DEFAULT_PORT}"
    profile = identify(at)
    if profile not in MODELS:
        raise ValueError(f"Unsupported robot model {profile} at {target}.")
    return target, profile
