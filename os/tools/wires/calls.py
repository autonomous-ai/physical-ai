#!/usr/bin/env python3
"""Does a merge call a function in a way that no longer fits it, or fill in a struct without one of its fields?
usage: calls.py MERGE...       each of these merges by itself
       calls.py BASE..HEAD     every merge on the way

One side gives a function one more argument, or a struct one more field; the other side brings a use of the old form, in another place. Git joins
the two without a clash, and nothing builds. This reads git alone and builds nothing, in the crates that both sides changed.
- **a call**: `f(..)` with a number of arguments that no function `f` of that crate takes.
- **a field**: `Name { .. }` without one of the fields of that crate's `Name`, or of the message `Name` of `pai-msgs`, and without `..`. Every program
  fills in messages by hand, its tests above all: so where one side changed `pai-msgs`, the crates that the other changed are read as well.
Only what neither side has by itself is told, so whatever this reads wrongly in both is left out. It knows no types, so a hit is a place to look
at. And no hit is no proof: a changed type, a macro or a call into another crate it doesn't see. Only the build does.
Exit: 0 nothing, 1 hits, 2 it couldn't look."""
import collections, concurrent.futures, re, subprocess, sys

OUT = re.compile(r'//[^\n]*|/\*.*?\*/|b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\[^\n]{1,8}?|[^\\\'\n])\'', re.S)
MESSAGES = "os/crates/msgs"
NO_CALLS = {"if", "while", "match", "for", "in", "return", "fn", "let", "move", "Some", "Ok", "Err", "loop", "else"}


def git(*args):
    done = subprocess.run(("git", *args), capture_output=True, text=True, errors="replace")
    if done.returncode:
        sys.stderr.write(done.stderr)
        sys.exit(2)
    return done.stdout


def bare(text):
    """The code without its comments, and with every string as `""`; the lines stay where they were."""
    return OUT.sub(lambda hit: ('""' if hit[0][0] != "/" else "") + "\n" * hit[0].count("\n"), text)


def parts(text, at):
    """What stands between the bracket at `at` and its end, cut at its own commas. Those of a closure's `|a, b|` count along."""
    depth, begins, found = 0, at + 1, []
    for place in range(at, len(text)):
        sign = text[place]
        if sign in "([{":
            depth += 1
        elif sign in ")]}":
            depth -= 1
            if not depth:
                last = text[begins:place]
                return found + [last] if last.strip() else found
        elif sign == "," and depth == 1:
            found.append(text[begins:place])
            begins = place + 1
    return None


def structs(files):
    """{name: [its fields, ...]} of one crate's bare code."""
    has = collections.defaultdict(list)
    for text in files.values():
        for hit in re.finditer(r"\bstruct\s+(\w+)[^;{(]*\{", text):
            its = parts(text, hit.end() - 1)
            names = [re.match(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?(?:r#)?(\w+)\s*:", one) for one in its or []]
            has[hit[1]].append({name[1] for name in names if name})
    return has


def misfits(files, messages):
    """{(path, what): line} of one crate, given as {path: text}, beside the structs of `pai-msgs`."""
    files = {path: bare(text) for path, text in files.items()}
    takes, has = collections.defaultdict(set), {**messages, **structs(files)}
    for text in files.values():
        for hit in re.finditer(r"\bfn\s+(\w+)\s*(?:<[^({;]*?>)?\s*\(", text):
            its = parts(text, hit.end() - 1)
            if its is not None:
                me = bool(its) and re.match(r"\s*(?:&\s*(?:'\w+\s+)?)?(?:mut\s+)?self\b", its[0]) is not None
                takes[hit[1]].add((len(its), me))
    found = {}
    for path, text in files.items():
        own = {name for two in re.findall(r"\blet\s+(?:mut\s+)?([a-z_]\w*)|\b([a-z_]\w*)\s*:\s*(?:&\s*)?(?:mut\s+)?(?:impl|dyn)\b", text) for name in two}
        for hit in re.finditer(r"(\.|::)?\b([a-z_]\w*)\s*\(", text):
            how, name = hit[1], hit[2]
            if name not in takes or name in NO_CALLS or re.search(r"\bfn\s+$", text[max(0, hit.start(2) - 12):hit.start(2)]):
                continue
            its = parts(text, hit.end() - 1)
            if its is None:
                continue
            # `x.f(a)` leaves out the `self` that `X::f(x, a)` names.
            fit = {count - (me and how == ".") for count, me in takes[name]}
            if how is None:
                # Nothing before it: a free function, or a closure of this file by that name, of which nothing is known.
                if name in own:
                    continue
                fit = {count for count, me in takes[name] if not me}
            if fit and len(its) not in fit:
                said = f"`{name}` is called with {len(its)}, and takes {' or '.join(map(str, sorted(fit)))}"
                found.setdefault((path, said), text.count("\n", 0, hit.start()) + 1)
        for hit in re.finditer(r"\b([A-Z]\w*)\s*\{", text):
            if hit[1] not in has or re.search(r"\b(?:struct|enum|union|trait|impl|for|mod|dyn)\b[^;{}()=]*$", text[max(0, hit.start() - 90):hit.start()]):
                continue
            if re.search(r"->[^;{}=]*$", text[max(0, hit.start() - 90):hit.start()]):
                continue
            its = parts(text, hit.end() - 1)
            if its is None or any(one.strip().startswith("..") for one in its):
                continue
            names = {name[1] for one in its if (name := re.match(r"\s*(?:#\[[^\]]*\]\s*)*(?:r#)?(?:ref\s+|mut\s+)*(\w+)\s*(?::(?!:)|$)", one))}
            lacks = min((fields - names for fields in has[hit[1]]), key=len)
            if lacks:
                said = f"`{hit[1]}` is filled in without " + ", ".join(f"`{one}`" for one in sorted(lacks))
                found.setdefault((path, said), text.count("\n", 0, hit.start()) + 1)
    return found


def crate(path):
    return "/".join(path.split("/")[:3 if path.startswith("os/crates/") else 2])


def read(commit, crates):
    """{crate: {path: text}}."""
    here = [one for one in crates if subprocess.run(("git", "cat-file", "-e", f"{commit}:{one}"), capture_output=True).returncode == 0]
    paths = [path for path in git("ls-tree", "-r", "--name-only", commit, "--", *here).split("\n") if path.endswith(".rs")] if here else []
    asked = "".join(f"{commit}:{path}\n" for path in paths).encode()
    out = subprocess.run(("git", "cat-file", "--batch"), input=asked, capture_output=True, check=True).stdout
    by, at = collections.defaultdict(dict), 0
    for path in paths:
        begins = out.index(b"\n", at) + 1
        ends = begins + int(out[at:begins].split()[-1])
        by[crate(path)][path], at = out[begins:ends].decode(errors="replace"), ends + 1
    return by


def of(merge):
    """[(path, line, what)]."""
    parents = git("log", "-1", "--format=%P", merge).split()
    if len(parents) != 2:
        sys.stderr.write(f"{merge}: a merge of two is asked for, this has {len(parents)} before it\n")
        sys.exit(2)
    base = git("merge-base", *parents).strip()
    changed = [{crate(path) for path in git("diff", "--name-only", base, side).split("\n") if path.endswith(".rs")} for side in parents]
    crates = changed[0] & changed[1]
    for mine, theirs in (changed, changed[::-1]):
        crates |= theirs if MESSAGES in mine else set()
    crates = sorted(crates)
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        first, second, joined = pool.map(lambda commit: read(commit, sorted({*crates, MESSAGES})), (*parents, merge))
    messages = [structs({path: bare(text) for path, text in side[MESSAGES].items()}) for side in (first, second, joined)]
    hits = []
    for one in crates:
        known = set(misfits(first[one], messages[0])) | set(misfits(second[one], messages[1]))
        hits += [(path, line, said) for (path, said), line in misfits(joined[one], messages[2]).items() if (path, said) not in known]
    return sorted(hits)


def main(args):
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return 0 if args else 2
    merges = [merge for arg in args for merge in (git("log", "--merges", "--format=%H", arg).split() if ".." in arg else [arg])]
    count = 0
    for merge in merges:
        hits = of(merge)
        count += len(hits)
        print(f"{git('log', '-1', '--format=%h %s', merge).strip()[:90]} | {len(hits)}", flush=True)
        for path, line, said in hits:
            print(f"  {path}:{line}: {said}")
    print(f"{len(merges)} merges, {count} to look at.")
    return 1 if count else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
