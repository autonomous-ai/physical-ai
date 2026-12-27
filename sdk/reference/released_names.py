#!/usr/bin/env python3
"""Writes released.json: every topic, service and `pai.__all__` name of the released wheels, which the
tests hold the bridge and the libraries to. Reads the wheels as zips; nothing is installed or run.

    python3 -I sdk/reference/released_names.py <folder with every released physical_ai_sdk wheel>
"""

import ast
import json
import re
import sys
import zipfile
from pathlib import Path


def names(api: str, made: str) -> set[str]:
    return set(re.findall(r'\b%s\(\s*"([^"]+)"' % made, api))


def exported(init: str) -> set[str]:
    for node in ast.walk(ast.parse(init)):
        if isinstance(node, ast.Assign) and any(getattr(t, "id", "") == "__all__" for t in node.targets):
            return set(ast.literal_eval(node.value))
    return set()


def main(folder: str) -> None:
    out = Path(__file__).resolve().parent / "released.json"
    had = json.loads(out.read_text()) if out.exists() else {"wheels": [], "topics": [], "services": [], "pai": []}
    found = {key: set(had[key]) for key in had}
    for wheel in sorted(Path(folder).glob("physical_ai_sdk-*.whl")):
        with zipfile.ZipFile(wheel) as z:
            api = z.read("pai/api.py").decode()
            found["topics"] |= names(api, "Topic")
            found["services"] |= names(api, "Service")
            found["pai"] |= exported(z.read("pai/__init__.py").decode())
        found["wheels"].add(wheel.name.split("-")[1])
    # A released name is never taken out, whatever the folder lacks.
    out.write_text(json.dumps({key: sorted(value) for key, value in found.items()}, indent=1) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
