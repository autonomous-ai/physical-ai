"""Make a fresh local virtual lamp on Apple silicon, including its pinned turn model."""

import hashlib
import io
import json
import os
import platform
import re
import runpy
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path


def download(url):
    return subprocess.check_output(
        [
            "curl",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fsSL",
            "--max-time",
            "180",
            url,
        ]
    )


def verified(data, target, size, digest):
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected size or digest for " + str(target))
    with target.open("xb") as out:
        out.write(data)


def models(dest):
    pins = json.loads(Path("deploy/product/models.json").read_text())["models"]
    for pin in pins:
        name = Path(pin["path"]).name
        if name in (
            "smart-turn-v3.2-gpu.onnx",
            "yamnet.onnx",
            "yamnet.data",
            "name.onnx",
            "melspectrogram.onnx",
            "embedding_model.onnx",
        ):
            verified(download(pin["url"]), dest / name, pin["bytes"], pin["sha256"])
    rust = Path("crates/turn-end/src/fast.rs").read_text()
    asset = rust.split('#[cfg(all(target_os = "macos", target_arch = "aarch64"))]', 1)[
        1
    ].split("});", 1)[0]
    fields = dict(re.findall(r'(\w+): "(.*?)",', asset))
    size = int(re.search(r"bytes: ([0-9_]+)", asset)[1])
    name = fields["file_name"]
    with tarfile.open(
        fileobj=io.BytesIO(download(fields["source"])), mode="r:gz"
    ) as tar:
        [member] = [m for m in tar if m.isfile() and m.name.endswith("/lib/" + name)]
        verified(tar.extractfile(member).read(), dest / name, size, fields["sha256"])
    subprocess.run(
        [
            dest / "pai-turn-end",
            "--check-model",
            dest / "smart-turn-v3.2-gpu.onnx",
            "--fast",
        ],
        check=True,
    )


def main():
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit(
            "Use an Apple silicon Mac for the product's pinned fast runtime."
        )
    os.umask(0o077)
    dest = Path(sys.argv[1]).resolve()
    dest.mkdir()
    run = runpy.run_path("tools/brain-v3-acceptance/run-scene.py")
    build, skills = run["build_commands"](str(dest))
    for name in [
        "pai-sound",
        "pai-hear",
        "pai-speak",
        "pai-ears",
        "pai-name",
        "pai-turn-end",
    ]:
        build += ["-p", name]
    subprocess.run(build, check=True)
    target = (
        Path(
            json.loads(
                subprocess.check_output(
                    [
                        "cargo",
                        "metadata",
                        "--locked",
                        "--no-deps",
                        "--format-version",
                        "1",
                    ],
                    text=True,
                )
            )["target_directory"]
        )
        / "release"
    )
    for binary in target.iterdir():
        if (
            binary.is_file()
            and binary.name.startswith(("pai-", "lamp-"))
            and os.access(binary, os.X_OK)
        ):
            shutil.copy2(binary, dest / binary.name)
    subprocess.run(skills, check=True)
    models(dest)


if __name__ == "__main__":
    main()
