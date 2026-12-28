#!/usr/bin/env python3
"""Writes released.json: every name a released package has, which the tests hold the bridge and the
libraries to. Topics, services and `pai.__all__` are those of every wheel in the folder. The rest is the
newest package's of each language: what its modules export, its types with their shape, and the
commands and options of `pai`. Nothing is installed; of the newest wheel `pai` alone is asked what it takes.

    python3 -I sdk/reference/released_names.py <folder with every released wheel and npm package>
"""

import ast
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path


def names(api: str, made: str) -> set[str]:
    return set(re.findall(r'\b%s\(\s*"([^"]+)"' % made, api))


def exported(init: str) -> set[str]:
    for node in ast.walk(ast.parse(init)):
        if isinstance(node, ast.Assign) and any(getattr(t, "id", "") == "__all__" for t in node.targets):
            return set(ast.literal_eval(node.value))
    return set()


def number(name: str) -> tuple[int, ...]:
    """A package's version out of its file's name, to order by."""
    return tuple(int(n) for n in re.findall(r"\d+", re.search(r"-(\d+\.\d+\.\d+[-.]?rc\.?\d+)", name)[1]))


def python_names(root: Path) -> dict[str, list[str]]:
    """Each public name of the modules under `root`, a class's own after its dot, with the arguments it takes."""
    found: dict[str, list[str]] = {}
    for file in sorted(root.rglob("*.py")):
        parts = file.relative_to(root).with_suffix("").parts
        if any(p.startswith("_") and p != "__init__" for p in parts):
            continue
        module = ".".join(p for p in parts if p != "__init__")

        def look(body: list, at: str) -> None:
            for node in body:
                taken: list[str] = []
                if isinstance(node, (ast.If, ast.Try)):
                    look(node.body + node.orelse, at)
                    continue
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                    args, called = node.args, [node.name]
                    taken = [a.arg for a in args.posonlyargs + args.args + args.kwonlyargs if a.arg != "self"]
                elif isinstance(node, ast.ClassDef):
                    called = [node.name]
                elif isinstance(node, ast.Assign):
                    called = [t.id for t in node.targets if isinstance(t, ast.Name)]
                elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
                    called = [node.target.id]
                elif isinstance(node, ast.ImportFrom) and file.name == "__init__.py":
                    called = [a.asname or a.name for a in node.names]
                else:
                    continue
                for name in called:
                    if not name.startswith("_"):
                        found[at + name] = taken
                        if isinstance(node, ast.ClassDef):
                            look(node.body, f"{at}{name}.")

        look(ast.parse(file.read_text()).body, f"{module}:")
    return found


def javascript_names(root: Path) -> set[str]:
    """What the files under `root` export: values and types, and the members of a class or an interface."""
    found = set()
    for file in sorted([*root.rglob("*.js"), *root.rglob("*.d.ts")]):
        text, inside = file.read_text(), None
        for listed in re.findall(r"(?ms)^export\s+(?:type\s+)?\{(.*?)\}", text):
            found |= {one.split(" as ")[-1].strip() for one in listed.split(",") if one.strip()}
        for line in text.splitlines():
            if made := re.match(r"export (?:declare |abstract |async )*(type|interface|class|const|let|function\*?|enum) (\w+)",
                                line):
                found.add(made[2])
                inside = made[2] if made[1] in ("interface", "class") and file.name.endswith(".d.ts") else None
            elif line.startswith("}"):
                inside = None
            elif inside and (member := re.match(r"  (?:static |readonly |get |set |async )*([a-z]\w*)\??\s*[(:<]", line)):
                found.add(f"{inside}.{member[1]}")
    return found


def types(declared: str) -> dict[str, str]:
    """Each type of an `api.d.ts` with its shape."""
    return dict(re.findall(r"(?m)^export type (\w+) = (.*);$", declared))


def topic_types(declared: str) -> dict[str, str]:
    """Each topic of an `api.d.ts` with its message's type."""
    return dict(re.findall(r'(?m)^  readonly \w+: Topic<"([^"]+)", (.*)>;$', declared))


def within(shape: str) -> set[str]:
    """The fields and the values a type's shape has."""
    return set(re.findall(r"[{;] ?(\w+)\??:", shape)) | set(re.findall(r'"[^"]+"', shape))


COMMANDS = """
import argparse, os, sys
sys.path.insert(0, sys.argv[1])
sys.argv = ["pai", "status"]
def walk(parser, at):
    for action in parser._actions:
        if isinstance(action, argparse._SubParsersAction):
            for name, sub in action.choices.items():
                print(at, name)
                walk(sub, f"{at} {name}")
        else:
            for name in action.option_strings or [f"<{action.dest}>"]:
                print(at, name)
def told(parser, *_, **__):
    walk(parser, "pai")
    sys.stdout.flush()
    os._exit(0)
argparse.ArgumentParser.parse_args = argparse.ArgumentParser.parse_known_args = told
from pai.cli import main
main()
"""


def commands(source: Path) -> set[str]:
    """Every command, option and argument that `pai` takes, as its own parser has them. Its home is an empty one."""
    with tempfile.TemporaryDirectory() as home:
        own = {"HOME": home, "PAI_HOME": home, "XDG_CONFIG_HOME": home, "XDG_CACHE_HOME": home, "XDG_DATA_HOME": home}
        said = subprocess.run([sys.executable, "-c", COMMANDS, str(source)], env=os.environ | own, check=True,
                              capture_output=True, text=True).stdout
    return set(said.splitlines())


def main(folder: str) -> None:
    out = Path(__file__).resolve().parent / "released.json"
    had = json.loads(out.read_text()) if out.exists() else {}
    found = {key: set(had.get(key, [])) for key in ("wheels", "topics", "services", "pai")}
    wheels = sorted(Path(folder).glob("physical_ai_sdk-*.whl"), key=lambda one: number(one.name))
    for wheel in wheels:
        with zipfile.ZipFile(wheel) as z:
            api = z.read("pai/api.py").decode()
            found["topics"] |= names(api, "Topic")
            found["services"] |= names(api, "Service")
            found["pai"] |= exported(z.read("pai/__init__.py").decode())
        found["wheels"].add(wheel.name.split("-")[1])
    # A released name is never taken out, whatever the folder lacks.
    kept: dict = {key: sorted(value) for key, value in found.items()}
    with tempfile.TemporaryDirectory() as unpacked:
        root = Path(unpacked)
        zipfile.ZipFile(wheels[-1]).extractall(root / "py")
        kept["python"] = dict(sorted(python_names(root / "py").items()))
        kept["commands"] = sorted(commands(root / "py"))
        npm = max(Path(folder).glob("autonomous-ai-physical-ai-*.tgz"), key=lambda one: number(one.name))
        with tarfile.open(npm) as packed:
            packed.extractall(root / "js", filter="data")
        source = root / "js/package/src"
        declared = (source / "api.d.ts").read_text()
        kept["npm"] = json.loads((root / "js/package/package.json").read_text())["version"]
        kept["javascript"] = sorted(javascript_names(source))
        kept["types"], kept["topic_types"] = types(declared), topic_types(declared)
    out.write_text(json.dumps(kept, indent=1) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
