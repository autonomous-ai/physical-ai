#!/usr/bin/env python3
"""Does every new wire have two ends? For each head: the fields and topics it adds to `pai-msgs`, and who writes and reads each.

    python3 -B -I os/tools/wires/wires.py BASE HEAD [HEAD …]

BASE is a commit that runs already; HEADs are what is to go over it. It reads git alone: nothing is built, fetched or changed.
An end is a crate outside `pai-msgs` whose code names the field or topic, or its constant: without tests, examples, comments, the virtual
lamp (`sim`), `vision-eval` and the old voice (`voice`). Each naming is told as a write, a read or either, by how the line looks:
`field: value` and `.field = ` write, `.field`, `["field"]` and "/…/field" read.

**OPEN** is a field that nothing outside `pai-msgs` reads, or nothing writes. It is a place to look at, not a verdict: one program may hand
a whole message on without naming its fields. An everyday name ("person", "at") is named by many who mean another: those are for the eye,
and the tool says so. And two ends don't say that it is read rightly.
Also told: contract numbers whose page has another title in one of the heads. Ends with 1 when something is open or a number is taken twice."""
import collections, re, subprocess, sys

LEFT_OUT = ("sim", "vision-eval", "voice", "msgs")
COMMON = 60  # a name that more lines than this have in BASE already says little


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


def named(name, source):
    """How `name` is used in each crate: {crate: set of "writes", "reads"}."""
    write = re.compile(rf"(?<![\w.]){name}: (?!&?(?:mut )?(?:Option|Vec|String|u\d|i\d|f\d|bool|str)\b)|\.{name} (?:[|&+]?)= |\.{name}\.(?:clone_from|push|insert|extend|get_or_insert)|\[\"{name}\"\] = |\"{name}\": |^\s*{name},$|&mut [\w.]+\.{name}\b", re.M)
    read = re.compile(rf"\.{name}\b(?! = )(?!\.clone_from)|\[\"{name}\"\](?! = )|\"[\w/]*/{name}\"|\.get\(\"{name}\"\)")
    ends = {}
    for crate, text in source.items():
        if crate in LEFT_OUT or name not in text:
            continue
        how = {"writes"} if write.search(text) else set()
        # what is given away to be filled in isn't read there
        if read.search(re.sub(rf"&mut [\w.]+\.{name}\b", "", text)):
            how.add("reads")
        if not how and re.search(rf"\b{name}\b", text):
            how = {"names"}
        if how:
            ends[crate] = how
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


def main(base, heads):
    before = sources(base)
    had_fields, had_topics = wires(before["msgs"])
    all_before = "\n".join(text for crate, text in before.items() if crate not in LEFT_OUT)
    opened, pages, old = 0, collections.defaultdict(dict), titles(base)
    for head in heads:
        source = sources(head)
        fields, topics = wires(source["msgs"])
        new = sorted(fields - had_fields, key=lambda f: (f[0], f[1]))
        made = {t: c for t, c in topics.items() if t not in had_topics}
        print(f"\n## {git('log', '-1', '--format=%h %s', head).strip()[:90]}\n{len(new)} fields and {len(made)} topics new over {base[:10]}")
        if new or made:
            print("\n| | writes | reads | |\n|---|---|---|---|")
        for (own, name), ends in [((("topic", t)), topic_ends(t, c, source)) for t, c in sorted(made.items())] + [(f, named(f[1], source)) for f in new]:
            who = lambda what: ", ".join(sorted(c for c, how in ends.items() if what in how))
            others = who("names")
            # what stands in pai-msgs itself may be the reader: a function that all ask
            inside = len(re.findall(rf"self\.{name}\b", source["msgs"])) if own != "topic" else 0
            common = own != "topic" and len(re.findall(rf"\b{name}\b", all_before)) > COMMON
            lacks = not ends if own == "topic" else not (who("writes") and who("reads"))
            word = "OPEN" if lacks and not (own == "topic" and others) else ""
            if word == "OPEN" and inside:
                word = f"OPEN outside; pai-msgs asks it {inside} times"
            opened += word.startswith("OPEN") and not common
            if common:  # half the lamp would stand here, and most of it means another
                print(f"| `{own}.{name}` | | | an everyday name: by hand |")
                continue
            print(f"| `{own}.{name}` | {who('writes') or '–'} | {who('reads') or '–'}{' · named: ' + others if others else ''} | {word} |")
        for number, page in titles(head).items():
            if number not in old:
                title = next((l for l in git("show", f"{head}:{page}").split("\n")[1:] if l.strip()), "")
                pages[number].setdefault(title[:70], []).append(head[:40])
    twice = {n: t for n, t in pages.items() if len(t) > 1}
    print("\n## Contract numbers\n" + ("each new one has one page" if not twice else "\n".join(
        f"- **{n}** has {len(t)}: " + " · ".join(f"\"{title}\" ({', '.join(h[:10] for h in hs)})" for title, hs in t.items()) for n, t in sorted(twice.items()))))
    print(f"\n{opened} to look at.")
    return 1 if opened or twice else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2:]) if len(sys.argv) > 2 else __doc__)
