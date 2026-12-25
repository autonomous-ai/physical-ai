#!/usr/bin/env python3
"""Gives three programs the agreed design's names: `pai-mind` is `pai-talk`, `pai-thought` is `pai-think`
and `pai-expression` is `pai-mood` (the PM on #12831, 25 Dec 2026).

    rename.py            what is left of the old names; exit 1 if anything is
    rename.py --apply    renames, in a clean checkout; then `cargo fmt --all`, and the generated pages

Every open branch runs it once on its own files before it merges the renamed tree, so both sides made the
same change and git sees none. Run again, it finds nothing to do.

It renames the programs, their crates, units, folders and pages. **It leaves** the topics (`mind/state`,
`expression/state`), who an ask is `from` and the settings (`PAI_EXPRESSION_BODY`,
`/etc/pai/expression/expression.json`): released programs, kept days and older updaters know them by these.
What a lamp saw in its day stays in `/var/lib/pai-thought`, where every lamp's reset wipes it.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parents[1]))
from rename_records import is_record  # noqa: E402

NEW = {"mind": "talk", "thought": "think", "expression": "mood"}
OLD = "(" + "|".join(NEW) + ")"
# Folders and files that carry a program's name. `docs/mood.md` is a page already, of what the lamp feels, so
# `docs/expression.md`, of how it shows it, keeps its name.
MOVES = [(f"os/crates/{old}/", f"os/crates/{new}/") for old, new in NEW.items()]
MOVES += [("os/crates/mind-eval/", "os/crates/talk-eval/"), ("os/deploy/robots/lamp/thought/", "os/deploy/robots/lamp/think/")]
for old, new in NEW.items():
    MOVES += [(f"os/deploy/product/pai-{old}.service", f"os/deploy/product/pai-{new}.service"),
              (f"os/docs/programs/pai-{old}.md", f"os/docs/programs/pai-{new}.md")]
MOVES += [("os/docs/mind.md", "os/docs/talk.md"), ("os/docs/thought.md", "os/docs/think.md"),
          ("os/docs/vi/mind_vi.md", "os/docs/vi/talk_vi.md"), ("os/docs/vi/thought_vi.md", "os/docs/vi/think_vi.md")]
WORDS = [
    # The program, its crate, its unit and what is named after them; never a longer word (`pai-mindful`), nor
    # the folder of kept data.
    (re.compile(rf"(?<!/var/lib/)(?<!StateDirectory=)pai([-_]){OLD}(?![a-z])"), lambda m: f"pai{m[1]}{NEW[m[2]]}"),
    (re.compile(rf"(?<![\w-])((?:os/)?crates/){OLD}(?![a-z_])"), lambda m: m[1] + NEW[m[2]]),
    (re.compile(rf"(/opt/pai/){OLD}(?![a-z_-])"), lambda m: m[1] + NEW[m[2]]),
    (re.compile(r"(robots/lamp/)thought(?=/)"), lambda m: m[1] + "think"),
    # The same path, put together from words: `os.path.join("os", "crates", "mind")`.
    (re.compile(rf'("crates", ?"){OLD}(?=")'), lambda m: m[1] + NEW[m[2]]),
]
# Where a unit is named by its last word alone. The health report's part `expression` and the robot's
# (`/etc/pai/parts/expression`) are no units: they stay.
SHORT = {
    "os/tools/unit-smoke/smoke.py": (re.compile(rf'(?<=actions control ){OLD}(?= health)|(?<=^    "){OLD}(?=": "provisioned)', re.M),
                                     lambda m: NEW[m[1] or m[2]]),
}
# A path beside another crate, in a manifest or an `include_str!`.
BESIDE = (re.compile(rf"(\.\./){OLD}(?=[/\"])"), lambda m: m[1] + NEW[m[2]])
PAGES = (re.compile(r"(?<![\w-])(mind|thought)(_vi)?\.md(?![a-z])"), lambda m: NEW[m[1]] + (m[2] or "") + ".md")
# These speak of the old names themselves: this tool, the rename of October and its records, and Robot Monitor,
# which reads lamps of both.
SKIP = re.compile(r"monitor/|os/tools/(program-names/|rename|test_rename|check_rename|resume-installed|test_resume)|os/(vendor|third_party)/|os/crates/[^/]+/tests/fixtures/21233/")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True)


def files():
    names = git("ls-files", "-z").split("\0")
    return [name for name in names if name and not SKIP.match(name) and not is_record(name)]


def moved(name):
    for old, new in MOVES:
        if name == old or old.endswith("/") and name.startswith(old):
            return new + name[len(old):]
    return name


def rules(name):
    code = name.endswith((".rs", ".toml", ".py", ".sh", ".yml"))
    page = name.endswith((".md", ".rs", ".toml", ".py", ".html", ".service"))
    return WORDS + ([SHORT[name]] if name in SHORT else []) + [BESIDE] * (code and name.startswith("os/crates/")) + [PAGES] * page


def lines(name, text):
    """Each line and what it becomes. Between a line that says "old names from here" and one that says "old names
    to here", and on a line that says "old name", they are meant: what the updater takes off a lamp."""
    put, meant = rules(name), False
    for line in text.splitlines(keepends=True):
        meant = meant or "old names from here" in line
        new = line
        if not meant and "old name" not in line:
            for find, with_ in put:
                new = find.sub(with_, new)
        meant = meant and "old names to here" not in line
        yield line, new


def renamed(name, text):
    return "".join(new for _, new in lines(name, text))


def read(name):
    path = ROOT / name
    if path.is_symlink() or not path.is_file():
        return None
    try:
        return path.read_bytes().decode()
    except UnicodeDecodeError:
        return None


def left(names):
    found = [f"{name}: is {moved(name)}" for name in names if moved(name) != name]
    for name in names:
        text = read(name)
        if text is None:
            continue
        found += [f"{name}:{at}: {line.strip()[:140]}" for at, (line, new) in enumerate(lines(name, text), 1) if new != line]
    return found


def apply(names):
    if git("status", "--porcelain", "--untracked-files=no").strip():
        sys.exit("rename.py: the checkout has changes of its own: commit them first")
    # Text first, under the names it has: then git moves what is already written.
    texts = 0
    for name in names:
        text = read(name)
        if text is not None and (new := renamed(name, text)) != text:
            (ROOT / name).write_bytes(new.encode())
            texts += 1
    moves = 0
    for old, new in MOVES:
        source, target = ROOT / old, ROOT / new
        if not source.exists():
            continue
        if target.exists():
            sys.exit(f"rename.py: both {old} and {new} are there: settle that by hand")
        target.parent.mkdir(parents=True, exist_ok=True)
        git("mv", old.rstrip("/"), new.rstrip("/"))
        moves += 1
    print(f"rename.py: {texts} files rewritten, {moves} files or folders moved")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--apply", action="store_true")
    if parser.parse_args().apply:
        apply(files())
    found = left(files())
    print("\n".join(found[:200]))
    print(f"rename.py: {len(found)} old name(s) left")
    return bool(found)


if __name__ == "__main__":
    sys.exit(main())
