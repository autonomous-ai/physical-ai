#!/usr/bin/env python3
"""The lanes check (Brain v3, os/docs/brain-v3-owners.md, rule 3).

Each team builds its own programs. The branch is the PM's builders' (the home
team): a draft that changes any other team's programs crosses into them, and
its first line (in CI: the pull request's title and the first line of its
description) must say so by naming each such team, so that the team gets to
read it before the merge. A draft of another team on its own programs names its
own team the same way, which tells the PM whose draft it is.

The owners come from the table on the owners page: each row names programs
(the backticked names, and a few plain words such as "the SDK") and a team.
A program's files are its crate (the crate whose package or binary has the
program's name) and its product unit (deploy/product/NAME.service and its
companions). A file no row owns is not counted: it belongs to the team that
owned it on main, and is listed as such.

    lanes.py --root OS_DIR --files CHANGED.txt --first-line "LINE"

CHANGED.txt holds one changed path a line, from the repository's root
(git diff --name-only). Exit 0 when every team other than the home team that
the draft changes is named in its first line, 1 when one is not, 2 on wrong
use.
"""
import argparse
import os
import re
import sys

# Plain words in the owners table that name files rather than a program.
# Paths are from the repository's root.
PLAIN = {
    "the SDK": ["sdk/"],
    "the bridge": ["sdk/bridge/"],
    "the bus": ["os/crates/bus/"],
    "the updater": ["os/crates/update/"],
    "the camera": ["os/crates/camera/"],
}

# The team whose branch this is: its programs are changed without naming it.
HOME = "the PM's builders"

TEAM_SUFFIX = re.compile(r"\s*\([^)]*\)\s*$")


def team_name(cell):
    """'the voice team (the Vision lead)' -> 'the voice team'."""
    return TEAM_SUFFIX.sub("", cell.strip())


def team_key(team):
    """What a first line must hold to name the team: its name without 'the'."""
    return re.sub(r"^the\s+", "", team, flags=re.I).lower()


def read_owners(text):
    """Each row of the table under '## The owners': (team, program names, plain words)."""
    rows = []
    section = text.split("## The owners", 1)
    if len(section) < 2:
        raise ValueError("the owners page has no '## The owners' table")
    for line in section[1].split("\n## ", 1)[0].splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) < 2 or not line.lstrip().startswith("|") or set(cells[0]) <= {"-", " "}:
            continue
        if cells[0].lower() == "programs":
            continue
        names = re.findall(r"`([^`]+)`", cells[0])
        plain = [words for words in PLAIN if words in cells[0]]
        rows.append((team_name(cells[1]), names, plain))
    if not rows:
        raise ValueError("the owners table has no rows")
    return rows


def crates(root):
    """Each crate under os/crates and sdk: its folder from the repository's root, and the names it answers to."""
    found = []
    repo = os.path.dirname(os.path.abspath(root))
    for top in (os.path.join(root, "crates"), os.path.join(repo, "sdk")):
        if not os.path.isdir(top):
            continue
        for folder, dirs, files in os.walk(top):
            dirs[:] = [d for d in dirs if d not in ("target", "node_modules", ".git")]
            if "Cargo.toml" not in files:
                continue
            with open(os.path.join(folder, "Cargo.toml"), encoding="utf-8") as manifest:
                text = manifest.read()
            names = set(re.findall(r'^name\s*=\s*"([^"]+)"', text, re.M))
            names |= {name.replace("-", "_") for name in names}
            found.append((os.path.relpath(folder, repo).replace(os.sep, "/") + "/", names))
    return found


def owned_paths(root, rows):
    """Each owned path prefix, with its team and what it is (a program's name or plain words)."""
    known = crates(root)
    owned = []
    for team, names, plain in rows:
        for name in names:
            for folder, answers in known:
                if name in answers:
                    owned.append((folder, team, name))
            owned.append(("os/deploy/product/%s." % name, team, name))
            owned.append(("os/deploy/product/%s@" % name, team, name))
        for words in plain:
            for prefix in PLAIN[words]:
                owned.append((prefix, team, words))
    # The longest prefix wins: sdk/bridge/ is the bridge, not the SDK.
    owned.sort(key=lambda row: len(row[0]), reverse=True)
    return owned


def owner(path, owned):
    for prefix, team, what in owned:
        if path.startswith(prefix):
            return team, what
    return None


def lanes(paths, owned):
    """The teams a draft changes, each with what of theirs it changes, and the paths no row owns."""
    teams, unowned = {}, []
    for path in paths:
        found = owner(path, owned)
        if found is None:
            if path.startswith(("os/crates/", "os/deploy/product/")):
                unowned.append(path)
            continue
        teams.setdefault(found[0], set()).add(found[1])
    return teams, unowned


def unnamed(teams, first_line, home=HOME):
    """The teams other than the home team that a draft changes and its first line does not name."""
    line = first_line.lower()
    return sorted(team for team in teams if team != home and team_key(team) not in line)


def main(argv=None):
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", default=os.path.dirname(os.path.dirname(here)), help="the os folder")
    parser.add_argument("--owners", help="the owners page (default ROOT/docs/brain-v3-owners.md)")
    parser.add_argument("--files", required=True, help="the changed paths, one a line ('-' for stdin)")
    parser.add_argument("--first-line", default="", help="the draft's first line")
    args = parser.parse_args(argv)
    owners = args.owners or os.path.join(args.root, "docs", "brain-v3-owners.md")
    try:
        with open(owners, encoding="utf-8") as page:
            rows = read_owners(page.read())
        if args.files == "-":
            paths = [line.strip() for line in sys.stdin if line.strip()]
        else:
            with open(args.files, encoding="utf-8") as listed:
                paths = [line.strip() for line in listed if line.strip()]
    except (OSError, ValueError) as error:
        print("lanes: %s" % error, file=sys.stderr)
        return 2
    teams, unowned = lanes(paths, owned_paths(args.root, rows))
    first_line = args.first_line.strip().splitlines()[0] if args.first_line.strip() else ""
    for team in sorted(teams):
        print("changes programs of %s: %s" % (team, ", ".join(sorted(teams[team]))))
    for path in unowned:
        print("not in the owners table (its team on main reads it): %s" % path)
    missing = unnamed(teams, first_line)
    if missing:
        print("first line: %r" % first_line)
        for team in missing:
            print(
                "NOT NAMED: the first line does not name %s; say \"%s\" in the title or the description's first line"
                " (its own draft names itself; a draft into its programs from another team also needs its read)"
                % (team, team_key(team))
            )
        return 1
    named = sorted(team for team in teams if team != HOME)
    if named:
        print("named in the first line: %s" % ", ".join(named))
    else:
        print("the home team's programs only: nothing to name")
    return 0


if __name__ == "__main__":
    sys.exit(main())
