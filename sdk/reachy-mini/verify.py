"""Check the distribution contents against the original package after building."""
from hashlib import sha256
from pathlib import Path
import sys
from tarfile import open as tar_open
from zipfile import ZipFile

from prepare import ROOT, SHA, XML, paths


def verify(source, output):
    if sha256(source.read_bytes()).hexdigest() != SHA:
        raise ValueError("Unexpected source wheel")
    with ZipFile(source) as upstream:
        expected = {n: upstream.read("reachy_mini/" + n)
                    for n in paths(upstream.read("reachy_mini/" + XML))}
    wheel, = output.glob("*.whl")
    sdist, = output.glob("*.tar.gz")
    with ZipFile(wheel) as built, tar_open(sdist) as archive:
        for names, read, root in [
            (built.namelist(), built.read, "physical_ai_reachy_mini/"),
            ([m.name for m in archive if m.isfile()], lambda n: archive.extractfile(n).read(),
             sdist.name.removesuffix(".tar.gz") + "/src/physical_ai_reachy_mini/"),
        ]:
            got = {n[len(root):]: read(n) for n in names if n.startswith(root)}
            if got != expected:
                raise ValueError("Packaged assets differ from the pinned upstream model")
            for credit in ("LICENSE", "NOTICE"):
                name, = [n for n in names if n.endswith("/" + credit)]
                if read(name) != (ROOT / credit).read_bytes():
                    raise ValueError(f"Incorrect {credit}")
    print(f"Verified {len(expected)} data files, LICENSE and NOTICE in wheel and sdist")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), ROOT / "dist")
