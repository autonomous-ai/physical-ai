#!/usr/bin/env python3
"""A new act's file, put on the lamp while it runs (`act-added`): `act-added.py LAMP_FOLDER PAI_BUS FILE`. A few seconds into the scene it
copies FILE, from beside the scenes, to where an owner's own acts go. Nothing is built and nothing starts again."""
import os
import shutil
import sys
import time

AFTER_S = 5
SCENES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "sim", "scenes")


def main(folder, _pai_bus, name):
    acts = os.path.join(folder, "pai-acts-added", "acts")
    time.sleep(AFTER_S)
    os.makedirs(acts, exist_ok=True)
    # Whole at once: a file half written is no act.
    half = os.path.join(acts, f".{name}.new")
    shutil.copyfile(os.path.join(SCENES, name), half)
    os.replace(half, os.path.join(acts, name))
    print(f"{name}: put on the lamp", flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
