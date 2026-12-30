#!/usr/bin/env python3
"""Did a merge lose a name, or bring one back that a side had taken out?
usage: lost.py MERGE...        each of these merges by itself
       lost.py BASE..HEAD      every merge on the way

For each program: the names of fields, messages and topics (`os/crates/msgs`) that its code uses, and for `msgs` which message has which field, as
they stand in the merge, against what both sides and their common base had. It reads git alone and builds nothing.
- **lost**: a side has it, the merge doesn't, and no side had taken it out.
- **came back**: the base has it and the merge too, though a side had taken it out.
A hit is a place to look at and no fault yet: a function of the same name counts as well. And it can't see two changes joined wrongly while
every name still stands: that wants a reader.
Exit: 0 nothing, 1 hits, 2 it couldn't look."""
import collections, concurrent.futures, re, subprocess, sys

SHOWN = 40


def git(*args):
    done = subprocess.run(("git", *args), capture_output=True, text=True, errors="replace")
    if done.returncode:
        sys.stderr.write(done.stderr)
        sys.exit(2)
    return done.stdout


def code(text):
    return re.sub(r"^\s*//.*$", "", text.split("#[cfg(test)]\nmod ")[0], flags=re.M)


def words(commit):
    """({program: the words of its code}, the names of the messages)."""
    paths = [path for path in git("ls-tree", "-r", "--name-only", commit, "os/crates", "sdk").split("\n")
             if path.endswith(".rs") and "/tests/" not in path and "/examples/" not in path and not path.endswith(("tests.rs", "_test.rs"))]
    asked = "".join(f"{commit}:{path}\n" for path in paths).encode()
    out = subprocess.run(("git", "cat-file", "--batch"), input=asked, capture_output=True, check=True).stdout
    by, names, at = collections.defaultdict(set), set(), 0
    for path in paths:
        begins = out.index(b"\n", at) + 1
        ends = begins + int(out[at:begins].split()[-1])
        text, at = code(out[begins:ends].decode(errors="replace")), ends + 1
        program = path.split("/")[2] if path.startswith("os/") else "sdk"
        by[program] |= set(re.findall(r"[A-Za-z_][A-Za-z0-9_]+", text)) | set(re.findall(r'"([a-z0-9_]+(?:/[a-z0-9_]+)+)"', text))
        if program == "msgs":
            names |= set(re.findall(r"^\s+pub ([a-z_0-9]+):", text, flags=re.M)) | set(re.findall(r"pub (?:struct|enum) (\w+)", text))
            # Many a field's name stands in more than one message: which message has it is told by itself.
            for message, inside in re.findall(r"^pub struct (\w+)[^{;]*\{\n(.*?)^\}", text, flags=re.M | re.S):
                its = {f"{message}.{field}" for field in re.findall(r"^    pub (?:r#)?([a-z_0-9]+):", inside, flags=re.M)}
                by[program] |= its
                names |= its
            names |= set(re.findall(r'const [A-Z_]*TOPIC[A-Z_]*: &str = "([^"]+)"', text))
    return by, names


def of(merge):
    """(lost, came back), each a list of (program, name, which side)."""
    parents = git("log", "-1", "--format=%P", merge).split()
    if len(parents) != 2:
        sys.stderr.write(f"{merge}: a merge of two is asked for, this has {len(parents)} before it\n")
        sys.exit(2)
    base = git("merge-base", *parents).strip()
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        looked = list(pool.map(words, (base, *parents, merge)))
    names = looked[1][1] | looked[2][1]
    if not names:
        sys.stderr.write(f"{merge}: no message found on either side\n")
        sys.exit(2)
    was, first, second, joined = ({(program, name) for program, its in by.items() for name in its & names} for by, _ in looked)
    wanted = {one for one in first | second if one not in was or one in first and one in second}
    lost = [(*one, "both" if one in first & second else "the first" if one in first else "the second") for one in sorted(wanted - joined)]
    back = [(*one, "the first" if one not in first else "the second") for one in sorted((joined & was) - (first & second))]
    return lost, back


def main(args):
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return 0 if args else 2
    merges = [merge for arg in args for merge in (git("log", "--merges", "--format=%H", arg).split() if ".." in arg else [arg])]
    hits = 0
    for merge in merges:
        lost, back = of(merge)
        hits += len(lost) + len(back)
        print(f"{git('log', '-1', '--format=%h %s', merge).strip()[:90]} | lost {len(lost)}, came back {len(back)}", flush=True)
        for what, its, how in (("lost", lost, "had by"), ("came back", back, "taken out by")):
            for program, name, side in its[:SHOWN]:
                print(f"  {what}: {program} `{name}`, {how} {side}")
            if len(its) > SHOWN:
                print(f"  and {len(its) - SHOWN} more")
    print(f"{len(merges)} merges, {hits} to look at.")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
