# The lanes check

Brain v3's owners page ([brain-v3-owners.md](../../docs/brain-v3-owners.md))
gives each program a team, and its rule 3 says a draft that touches another
team's program says so in its first line and gets that team's read. This check
does the saying-so part on every pull request into `first/brain-v3`
(`.github/workflows/lampos-lanes.yml`):

1. It reads the owners table. Each row names programs (`pai-sim`, `pai_msgs`)
   and a few plain words (the SDK, the bridge, the bus, the updater, the
   camera), and a team.
2. A program's files are its crate (the crate whose package or binary has its
   name) and its product unit, `deploy/product/NAME.*`.
3. Each changed file goes to its program's team. A crate or unit that no row
   names is listed and not counted: it belongs to the team that owned it on
   `main`.
4. The PM's builders are the branch's home team. Every other team the draft
   changes must be named in the pull request's title or the first line of its
   description, for example "touches the laptop team's pai-sim". Otherwise the
   check fails and names the team. The match ignores case and the leading
   "the".

A team's own draft on its own programs names its own team the same way, so
the PM sees whose draft it is. Editing the description reruns the check.

The owners page's shared lists (rule 5) take a line from any draft. One of
them sits inside a program: `pai-cloud`'s list of units for reports (`UNITS`
in `os/crates/cloud/src/reports.rs`), where each new unit adds its name. Given
the change's diff (`--diff`, as CI gives it), a file whose changed lines are
all entries of its list is not counted as a change to its program
(`SHARED_LISTS` in `lanes.py`). Any other line in that file still is.

    python3 os/tools/lanes/lanes.py --files changed.txt --diff change.diff --first-line "LINE"
    python3 os/tools/lanes/lanes-test.py

It only says who must read a draft. The PM refuses a crossing draft at the
merge until that team's read is on it.
