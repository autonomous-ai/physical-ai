#!/usr/bin/env python3
"""A change that adds a deciding rule not in the register fails (#12820, os/docs/design-rules.md).

    check.py --base REF [--head REF] [--repo DIR]

Compares two commits and finds what the change ADDS to the programs (os/crates/*/src, tests left out) that could be a
rule:

- number: a named number, time or list of words (`const LONGEST_US: u64`, `const STOPS: &[&str]`);
- bare:   a time written straight into the code (`Duration::from_secs(5)`), which has no name to list: name it;
- prompt: a line given to a model that says never, always, at most, do not (prompt files, and strings in the crates
          that talk to a model).

No tool can tell which of these decide something, so the author says it: each needs a row in the register beside this
script, `place<TAB>kind<TAB>why`. The place is printed ready to paste, as `crate/file NAME`; its row goes into
register/<crate>.tsv, in sorted order (a file per crate, so two pull requests seldom meet in one). A line in a prompt
file goes into register/prompts.tsv. The kinds are design-rules.md's section 2:

- safety, signal, reflex, plumbing: the rules that stay;
- judgment: one a person in the room might ask "why did it do that?" about. The register holds the ones the 24 Dec
  audit found. A NEW judgment row fails, unless its why cites the PM's ruling as `ruled c<comment id>`.

A reviewer reads the new rows: calling a judgment "plumbing" is there to be seen in the diff. A rule that moved (the
same name gone from another place in the same change) isn't new. A changed value is printed and doesn't fail.
Left out: a message type's VERSION, and the crates that never run on a robot (sim, voice-eval).
Not found: a bare number in a comparison (`if n > 3`), and a rule written as plain code. Those stay the reviewer's.

Exit 0 when it passes, 1 when it doesn't, 2 on an error.
"""
import argparse
import re
import subprocess
import sys
from collections import Counter

REGISTER = "os/tools/rules-check/register"
OFF_THE_ROBOT = {"sim", "voice-eval"}
STAY = ("safety", "signal", "reflex", "plumbing")
KINDS = STAY + ("judgment",)
RULED = re.compile(r"\bruled c[0-9]{6,}\b")
NUMBER = r"(?:u8|u16|u32|u64|u128|i8|i16|i32|i64|i128|usize|isize|f32|f64)"
NAMED = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:\s*([^=]+?)\s*=\s*(.*)$")
RULE_TYPE = re.compile(rf"^(?:{NUMBER}|(?:std::time::|core::time::)?Duration|&?(?:'static )?\[.*(?:str|\b{NUMBER}\b|Duration).*\])$")
BARE = re.compile(r"Duration::from_(?:secs|millis|micros|nanos|mins|hours)(?:_f32|_f64)?\(\s*[0-9][0-9_.]*\s*\)")
STRING = re.compile(r'"((?:[^"\\]|\\.)*)"', re.S)
SAYS = re.compile(r"\b(?:never|always|at most|no more than|do not|don't)\b", re.I)
TALKS_TO_A_MODEL = {"thought", "mind", "learn", "memory", "skills"}
PROMPT_FILE = re.compile(r"^os/(?:deploy/(?:robots/[^/]+/thought|character)/.*|crates/[^/]+/src/.*prompt[^/]*)\.(?:md|txt)$")


def is_test(path):
    return "/tests/" in path or path.endswith(("/tests.rs", "_test.rs", "_tests.rs"))


def without_tests(text):
    """The source without its `#[cfg(test)]` items and its comment lines (rustfmt closes an item at its own indent)."""
    kept, indent, waiting = [], None, False
    for line in text.splitlines():
        body = line.strip()
        lead = len(line) - len(line.lstrip())
        if indent is not None:
            if waiting:
                if body.startswith("#["):
                    continue
                waiting = False
                if body.endswith((";", "}")):
                    indent = None
            elif lead == indent and body.startswith("}"):
                indent = None
            continue
        if body.startswith("#[cfg(test)]"):
            indent, waiting = lead, True
            continue
        if not body.startswith("//"):
            kept.append(line)
    return "\n".join(kept)


def sentences(text):
    """The sentences that tell a model never, always, at most: spaces folded, so re-wrapping a prompt adds none."""
    folded = " ".join(re.sub(r"\\\s*\n\s*", "", text).split())
    for sentence in re.split(r"(?<=[.!?:;])\s+", folded):
        if SAYS.search(sentence) and len(sentence.split()) >= 4:
            yield sentence.strip()


def rules(files):
    """{path: text} -> (Counter of (kind of finding, where, what), {(where, name): value})."""
    found, values = Counter(), {}
    for path, text in files.items():
        if PROMPT_FILE.match(path):
            found.update(("prompt", "prompts/" + path.split("/")[-1], s) for s in sentences(text))
            continue
        if not path.endswith(".rs") or is_test(path):
            continue
        crate, code = path.split("/")[2], without_tests(text)
        if crate in OFF_THE_ROBOT:
            continue
        where = crate + "/" + path.split("/src/", 1)[1]
        for line in code.splitlines():
            named = NAMED.match(line)
            if named and RULE_TYPE.match(named[2]) and named[1] != "VERSION":
                found[("number", where, named[1])] += 1
                values[(where, named[1])] = named[3]
            elif not named:
                found.update(("bare", where, re.sub(r"\s", "", hit)) for hit in BARE.findall(line))
        if crate in TALKS_TO_A_MODEL or "prompt" in path:
            for string in STRING.findall(code):
                found.update(("prompt", where, s) for s in sentences(string))
    return found, values


def added(base, head):
    """What head has more of than base, a rule that only moved to another place left out."""
    gone = Counter()
    for (kind, _, what), n in (base - head).items():
        gone[(kind, what)] += n
    new = []
    for (kind, where, what), n in sorted((head - base).items()):
        moved = min(n, gone[(kind, what)])
        gone[(kind, what)] -= moved
        if n > moved:
            new.append((kind, where, what))
    return new


def place(where, what):
    return f"{where} {what}"


def parse(name, text):
    """One register file's rows as {place: (kind, why)}; a bad line raises ValueError."""
    rows, last = {}, ""
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        at, fields = f"register/{name}.tsv line {number}", line.split("\t")
        if len(fields) != 3 or fields[1] not in KINDS or not fields[2].strip():
            raise ValueError(f"{at}: want place<TAB>kind<TAB>why, kind one of {', '.join(KINDS)}: {line!r}")
        if not fields[0].startswith(name + "/"):
            raise ValueError(f"{at}: {fields[0]} belongs in register/{fields[0].split('/')[0]}.tsv")
        if fields[0] <= last:
            raise ValueError(f"{at}: {fields[0]} is listed twice or out of order; keep the rows sorted")
        last = fields[0]
        rows[last] = (fields[1], fields[2])
    return rows


def problems(new, rows, base_rows):
    """What fails, one line each."""
    why = []
    for kind, where, what in new:
        at = place(where, what)
        if kind == "bare":
            why.append(f"{where}: a bare {what}. Give it a name (a const), so the register can hold it")
        elif at not in rows:
            why.append(f"{at}: not in the register")
    for at, (kind, reason) in sorted(rows.items()):
        if kind == "judgment" and base_rows.get(at, ("",))[0] != "judgment" and not RULED.search(reason):
            why.append(f"{at}: a new judgment. A judgment is the model's: give it the fact, the action or the contract "
                       "line it was missing (design-rules.md, section 1), or cite the PM's `ruled c<comment id>`")
    return why


def git(repo, *args, stdin=None):
    return subprocess.run(["git", "-C", repo, *args], input=stdin, capture_output=True, check=True).stdout


def tree(repo, ref, wanted):
    """{path: text} of the wanted files at a commit, read in one batch."""
    listed = git(repo, "ls-tree", "-r", "-z", "--name-only", ref, "os/crates", "os/deploy").decode().split("\0")
    paths = [p for p in listed if p and wanted(p)]
    data = git(repo, "cat-file", "--batch", stdin="".join(f"{ref}:{p}\n" for p in paths).encode())
    files, at = {}, 0
    for path in paths:
        end = data.index(b"\n", at)
        size = int(data[at:end].split()[-1])
        files[path] = data[end + 1:end + 1 + size].decode("utf-8", "replace")
        at = end + 2 + size
    return files


def register(repo, ref):
    rows = {}
    for path in git(repo, "ls-tree", "-r", "--name-only", ref, REGISTER + "/").decode().split():
        if path.endswith(".tsv"):
            rows.update(parse(path.split("/")[-1][:-4], git(repo, "show", f"{ref}:{path}").decode()))
    return rows


def main(argv=None):
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--base", required=True)
    ask.add_argument("--head", default="HEAD")
    ask.add_argument("--repo", default=".")
    args = ask.parse_args(argv)
    try:
        base = git(args.repo, "merge-base", args.base, args.head).decode().strip()
        changed = git(args.repo, "diff", "--name-only", "--no-renames", "-z", base, args.head).decode().split("\0")
        crates = tuple({"/".join(p.split("/")[:3]) + "/" for p in changed if p.startswith("os/crates/")})

        def wanted(path):
            return PROMPT_FILE.match(path) or (path.endswith(".rs") and "/src/" in path
                                               and path.startswith(crates) and not is_test(path))
        (was, old), (now, new) = (rules(tree(args.repo, ref, wanted)) for ref in (base, args.head))
        rows, base_rows = register(args.repo, args.head), register(args.repo, base)
    except subprocess.CalledProcessError as error:
        print(f"rules-check: {error.stderr.decode().strip()}", file=sys.stderr)
        return 2
    except ValueError as error:
        print(f"rules-check: {error}", file=sys.stderr)
        return 2
    more = added(was, now)
    for key in sorted(k for k in old if k in new and old[k] != new[k]):
        print(f"note: {place(*key)} changed: {old[key][:60]} -> {new[key][:60]}")
    why = problems(more, rows, base_rows)
    for line in why:
        print(f"FAIL {line}")
    to_paste = [place(w, t) for k, w, t in more if k != "bare" and place(w, t) not in rows]
    if to_paste:
        print(f"\nRows for {REGISTER}/, sorted; put in the kind ({', '.join(STAY)}) and the reason:")
        for name in sorted({at.split("/")[0] for at in to_paste}):
            print(f"# {name}.tsv")
            print("\n".join(f"{at}\tKIND\tWHY" for at in sorted(to_paste) if at.startswith(name + "/")))
    left = sum(kind == "judgment" for kind, _ in rows.values())
    print(f"\nrules-check: {len(more)} possible rule(s) added, {len(why)} to answer; {left} judgment(s) in the register")
    return 1 if why else 0


if __name__ == "__main__":
    sys.exit(main())
