"""Reject a partial checkout or stale inputs, including when building from sdist."""
import hashlib
from pathlib import Path

from setuptools import setup

root = Path(__file__).resolve().parent / "src/physical_ai_reachy_mini"
manifest = hashlib.sha256()
for file in sorted(p for p in root.rglob("*") if p.is_file()):
    manifest.update(file.relative_to(root).as_posix().encode() + b"\0")
    manifest.update(hashlib.sha256(file.read_bytes()).digest())
if manifest.hexdigest() != "1afa7c8f41f18967bb54106b1dfead356e5ee0e165334d1270ef895f56a3055a":
    raise RuntimeError("Missing or unexpected model inputs. Run python prepare.py before building.")
setup()
