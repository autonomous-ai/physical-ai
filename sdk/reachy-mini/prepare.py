"""Prepare an offline build from Pollen Robotics' pinned pure Python wheel."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parent
WHEEL = "reachy_mini-1.16.0-py3-none-any.whl"
SHA = "1587129ec518bfbeab7837ba2e43995a621afe6e4be728bb1e0e1d4d6b363d39"
MJCF = "descriptions/reachy_mini/mjcf/"
XML = MJCF + "reachy_mini.xml"
CONFIG = "assets/kinematics_data.json"


def paths(xml):
    names = sorted({mesh.attrib["file"] for mesh in ET.fromstring(xml).iter("mesh")})
    if len(names) != 49 or any(Path(n).is_absolute() or ".." in Path(n).parts or not n.endswith(".stl") for n in names):
        raise ValueError("Unexpected mesh inventory")
    return [XML, CONFIG, *(MJCF + "assets/" + n for n in names)]


def prepare(wheel):
    if hashlib.sha256(wheel.read_bytes()).hexdigest() != SHA:
        raise ValueError("Expected the official reachy-mini 1.16.0 wheel")
    with ZipFile(wheel) as package:
        if package.read("reachy_mini-1.16.0.dist-info/licenses/LICENSE") != (ROOT / "LICENSE").read_bytes():
            raise ValueError("Upstream licence mismatch")
        dest = ROOT / "src/physical_ai_reachy_mini"
        for name in paths(package.read("reachy_mini/" + XML)):
            target = dest / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(package.read("reachy_mini/" + name))


if __name__ == "__main__":
    if len(sys.argv) == 2:
        prepare(Path(sys.argv[1]))
    else:
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, "-m", "pip", "download", "--no-deps",
                            "--only-binary=:all:", "--dest", tmp, "reachy-mini==1.16.0"], check=True)
            prepare(Path(tmp) / WHEEL)
