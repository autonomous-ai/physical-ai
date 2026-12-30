#!/usr/bin/env python3
"""Does every new wire have two ends? For each head: the fields and topics it adds to `pai-msgs`, and who writes and reads each.

    python3 -B -I os/tools/wires/wires.py BASE HEAD [HEAD …]

BASE is a commit that runs already; HEADs are what is to go over it. It reads git alone: nothing is built, fetched or changed.
An end is a crate outside `pai-msgs` whose code names the field or topic, or its constant: without tests, examples, comments, the virtual
lamp (`sim`), `vision-eval` and the old voice (`voice`). Each naming is told as a write, a read or either, by how the line looks:
`field: value` and `.field = ` write, `.field`, `["field"]` and "/…/field" read.

Only uses that are new since HEAD left BASE count, as the same word may have stood there for something else.

**OPEN** is a field that nothing outside `pai-msgs` reads, or nobody but its writer, or nothing writes. It is a place to look at, not a verdict: a program may hand a
whole message on, or ask a function of `pai-msgs`, and never name the field. A new use of an everyday word ("at", "of") may still be
another's, a function that reads it may be called by nobody, and two fields of one name in one head look like one: `was` of a face and of
one who has gone (27 December). And two ends don't say that it is read rightly.
Also told: contract numbers whose page has another title in one of the heads. Ends with 1 when something is open or a number is taken twice."""
import collections, concurrent.futures, re, subprocess, sys

LEFT_OUT = ("sim", "vision-eval", "voice", "msgs")


def git(*words):
    return subprocess.run(("git",) + words, capture_output=True, text=True, errors="replace").stdout


def code(text):
    """Without its tests and its comments."""
    return re.sub(r"^\s*//.*$", "", text.split("#[cfg(test)]\nmod ")[0], flags=re.M)


def sources(rev):
    """{crate: its code}, read in one go."""
    names = [n for n in git("ls-tree", "-r", "--name-only", rev, "os/crates").split("\n")
             if re.fullmatch(r"os/crates/[\w-]+/src/.*\.rs", n) and not re.search(r"(^|/)tests?(/|\.rs$)|_tests?\.rs$", n)]
    asked = "".join(f"{rev}:{n}\n" for n in names).encode()
    raw = subprocess.run(("git", "cat-file", "--batch"), input=asked, capture_output=True).stdout
    found, at = collections.defaultdict(list), 0
    for name in names:
        end = raw.index(b"\n", at)
        size = int(raw[at:end].split()[-1])
        found[name.split("/")[2]].append(code(raw[end + 1:end + 1 + size].decode(errors="replace")))
        at = end + 1 + size + 1
    return {crate: "\n".join(parts) for crate, parts in found.items()}


def wires(msgs):
    """{(owner, name)} of public fields, and {topic: constant's owner}."""
    fields, topics, own = set(), {}, None
    for line in msgs.split("\n"):
        if kind := re.match(r"(?:pub )?(?:struct|enum|impl(?:<[^>]*>)?) (?:\w+ for )?(\w+)", line):
            own = kind[1]
        elif (field := re.match(r"    pub (?:r#)?(\w+): ", line)) and own:
            fields.add((own, field[1]))
        elif const := re.match(r"\s*pub const (\w+): &str\s*=\s*\"([a-z_0-9]+(?:/[a-z_0-9]+)+)\"", line):
            topics[const[2]] = f"{own}::{const[1]}" if line.startswith("    ") else const[1]
    return fields, topics


def uses(name, text):
    """How often `name` is written and read in `text`."""
    write = rf"(?<![\w.]){name}: (?!&?(?:mut )?(?:Option|Vec|String|u\d|i\d|f\d|bool|str)\b)|\.{name} (?:[|&+]?)= |\.{name}\.(?:clone_from|push|insert|extend|get_or_insert)|\[\"{name}\"\] = |\"{name}\": |^\s*{name},$|&mut [\w.]+\.{name}\b"
    read = rf"\.{name}\b(?! = )(?!\.clone_from)|\[\"{name}\"\](?! = )|\"[\w/]*/{name}\"|\.get\(\"{name}\"\)|(?<=[{{,] ){name}(?=(?:, [\w.]+)* }})"
    if name not in text:
        return {}
    # what is given away to be filled in isn't read there
    given = re.sub(rf"&mut [\w.]+\.{name}\b", "", text)
    counts = {"writes": len(re.findall(write, text, re.M)), "reads": len(re.findall(read, given)), "names": len(re.findall(rf"\b{name}\b", text))}
    return {how: count for how, count in counts.items() if count}


def named(name, source, before=None):
    """{crate: {"writes", "reads"}}, by the uses that are new since `before`: the same word for another thing was there already."""
    ends = {}
    for crate, text in source.items():
        if crate in LEFT_OUT and crate != "msgs":
            continue
        had = uses(name, (before or {}).get(crate, ""))
        new = {how for how, count in uses(name, text).items() if count > had.get(how, 0)}
        if new:
            ends[crate] = new - {"names"} or new
    return ends


def topic_ends(topic, const, source):
    owner = const.split("::")[0]
    ends = {}
    for crate, text in source.items():
        if crate in LEFT_OUT:
            continue
        if f'"{topic}"' in text or const in text or re.search(rf"\b{owner}\b", text):
            says = re.search(rf"publisher\w*\(\s*(?:pai_msgs::)?{owner}::|{owner}::declaration", text)
            ends[crate] = {"writes"} if says else {"names"}
    return ends


def titles(rev):
    """{contract number: the first line of its page}"""
    pages = [n for n in git("ls-tree", "--name-only", rev, "os/docs/contract/").split("\n") if re.search(r"/0\.\d+\.md$", n)]
    return {n.split("/")[-1][:-3]: n for n in pages}


def table(base, head):
    """The table of one head, how many are open, and its contract pages that BASE hasn't: {number: title}."""
    had_fields, had_topics = wires(sources(base)["msgs"])
    source, forked = sources(head), sources(git("merge-base", head, base).strip())
    fields, topics = wires(source["msgs"])
    new = sorted(fields - had_fields, key=lambda f: (f[0], f[1]))
    made = {t: c for t, c in topics.items() if t not in had_topics}
    opened, told = 0, [f"\n## {git('log', '-1', '--format=%h %s', head).strip()[:90]}\n{len(new)} fields and {len(made)} topics new over {base[:10]}"]
    if new or made:
        told.append("\n| | writes | reads | |\n|---|---|---|---|")
    for (own, name), ends in [(("topic", t), topic_ends(t, c, source)) for t, c in sorted(made.items())] + [(f, named(f[1], source, forked)) for f in new]:
        def who(what):
            return ", ".join(sorted(c for c, how in ends.items() if what in how))
        # what pai-msgs itself does with it, as a function that all ask, is told and doesn't count as an end
        inside = ends.pop("msgs", set()) - {"names"} if own != "topic" else set()
        others = who("names")
        lacks = not ends if own == "topic" else not (who("writes") and who("reads"))
        word = "OPEN" if lacks and not (own == "topic" and others) else ""
        writes, reads = ({c for c, how in ends.items() if what in how} for what in ("writes", "reads"))
        if own != "topic" and not word and len(reads) == 1 and reads <= writes:
            word = "OPEN: only who writes it reads it"
        if inside and word:
            word += f"; pai-msgs {' and '.join(sorted(inside))} it"
        opened += word.startswith("OPEN")
        told.append(f"| `{own}.{name}` | {who('writes') or '–'} | {who('reads') or '–'}{' · named: ' + others if others else ''} | {word} |")
    old, pages = titles(base), {}
    for number, page in titles(head).items():
        if number not in old:
            pages[number] = next((l for l in git("show", f"{head}:{page}").split("\n")[1:] if l.strip()), "")[:70]
    return "\n".join(told), opened, pages


def main(base, heads):
    pages, opened = collections.defaultdict(lambda: collections.defaultdict(list)), 0
    with concurrent.futures.ProcessPoolExecutor(max_workers=6) as pool:
        for head, (told, some, mine) in zip(heads, pool.map(table, [base] * len(heads), heads)):
            print(told, flush=True)
            opened += some
            for number, title in mine.items():
                pages[number][title].append(head)
    twice = {n: t for n, t in pages.items() if len(t) > 1}
    print("\n## Contract numbers\n" + ("each new one has one page" if not twice else "\n".join(
        f"- **{n}** has {len(t)}: " + " · ".join(f"\"{title}\" ({', '.join(hs)})" for title, hs in t.items()) for n, t in sorted(twice.items()))))
    print(f"\n{opened} to look at.")
    return 1 if opened or twice else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2:]) if len(sys.argv) > 2 else __doc__)
