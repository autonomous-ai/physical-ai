#!/usr/bin/env python3
"""Put the two front-end models pai-stop needs into the image, as the product pins them.

    python3 -I stop-models.py MODELS_JSON FOLDER

The image has no curl, so pai-sim can't fetch them in a container as it does on a laptop. Each file is kept only if its
size and SHA-256 are the ones in deploy/product/models.json.
"""

import hashlib
import json
import pathlib
import sys
import urllib.request

NAMES = ("melspectrogram.onnx", "embedding_model.onnx")


def main(pins, folder):
    files = {pathlib.PurePosixPath(f["path"]).name: f for f in json.loads(pathlib.Path(pins).read_text())["models"]}
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for name in NAMES:
        pin = files[name]
        with urllib.request.urlopen(pin["url"], timeout=60) as answer:
            data = answer.read(pin["bytes"] + 1)
        if len(data) != pin["bytes"] or hashlib.sha256(data).hexdigest() != pin["sha256"]:
            sys.exit("%s does not match its pinned size and SHA-256" % name)
        (folder / name).write_bytes(data)
        print("%s: %d bytes, as pinned" % (name, len(data)))


if __name__ == "__main__":
    main(*sys.argv[1:])
