#!/usr/bin/env python3
"""Somebody said something to the lamp and heard no word back. What had it done?

    done_and_silent.py --test
    done_and_silent.py JOURNAL.txt[.gz] [MORE ...]     # the journal of pai-mind, one file a day; no model, seconds; ids, codes and functions' names, no word

An empty first answer still gets a look back; what that did was told to nobody (#13122 8188850537). This says how often it happens to people, by the journal's own lines ("the look back: …", "decision … for …: said …, quiet …"). Of the lines whose answer was decided:
- **done, and nobody told**: a look back called something, and the answer had no word. The mend is for these
- **nothing at all**: no word, and nothing done (`model_empty`). Whoever asked heard and saw nothing; why the answer was empty is another question, and this says how large it is
- done as it was asked, no word: its first round called it (`acted`). A nod or a light may need none, so they are only counted
- its words were lost: written, and never heard (`unsaid`)
- the rest had words, or gave way to a newer line, a stop or a mute

**Bar, set before the first run:** "done, and nobody told" none in a day. "Nothing at all" more than 1 in 100 decided lines: the next piece is why, and those are looked at one by one."""
import collections
import gzip
import re
import sys
import tempfile

WHEN = re.compile(r"\d\d:\d\d:\d\d")
LOOKED = re.compile(r"pai-mind: line (\S+): the look back: (.+?)\s*$")
LINE = re.compile(r"pai-mind: line (\S+): ")
DECIDED = re.compile(r"pai-mind: decision \S+ for (\S+): said (true|false), quiet (\S+)")
KINDS = {"told": "done, and nobody told", "empty": "nothing at all", "acted": "done as asked, no word", "unsaid": "its words were lost", "other": "gave way, or not to be answered", "said": "it had words"}


def called(looks):
    """The functions the look backs really asked."""
    names = [name for look in looks if look.startswith("called ") for name in look[7:].split(", ")]
    return [name for name in names if not name.endswith("(left out)") and name != "no function"]


def lines(path):
    looks, out, heard = collections.defaultdict(list), {}, set()
    with (gzip.open if str(path).endswith("gz") else open)(path, "rt", errors="replace") as stream:
        for text in stream:
            if found := LINE.search(text):
                heard.add(found[1])
            if found := LOOKED.search(text):
                looks[found[1]].append(found[2])
            elif found := DECIDED.search(text):
                line, said, quiet = found[1], found[2] == "true", found[3]
                did, clock = called(looks[line]), WHEN.search(text)
                if said:
                    kind = "said"
                elif did and quiet in ("model_empty", "acted"):
                    kind = "told"
                else:
                    kind = {"model_empty": "empty", "acted": "acted", "unsaid": "unsaid"}.get(quiet, "other")
                # Told once more as its words are over: the first with a word stands.
                if line not in out or out[line]["kind"] != "said":
                    out[line] = {"line": line, "at": clock[0] if clock else "?", "kind": kind, "did": did, "look": looks[line][-1] if looks[line] else "no look back"}
    # A thought or a job of its own has a decision too, and nobody said anything to that one.
    return [one for one in out.values() if one["line"] in heard]


def report(paths):
    held = True
    for path in paths:
        all_of = lines(path)
        by = collections.Counter(one["kind"] for one in all_of)
        print(f"{len(all_of)} decided" + ("" if all_of else ": nothing to say by this journal"))
        for kind, name in KINDS.items():
            print(f"  {name:32} {by[kind]}")
        functions = collections.Counter(name for one in all_of if one["kind"] == "told" for name in one["did"])
        print("  what was done and not told: " + (", ".join(f"{name} {count}" for name, count in functions.most_common()) or "-"))
        print("  after nothing at all, the look back: " + (", ".join(f"{look} {count}" for look, count in collections.Counter(one["look"] for one in all_of if one["kind"] == "empty").most_common()) or "-"))
        for one in all_of:
            if one["kind"] in ("told", "empty"):
                print(f"    {one['at']}  {one['line']}  {KINDS[one['kind']]}  {', '.join(one['did'])}")
        good = bool(all_of) and not by["told"]
        held &= good
        print(f"  {'held' if good else 'MISSED' if all_of else 'no verdict'}: done and nobody told {by['told']}, bar none" + (f"; nothing at all {by['empty']} of {len(all_of)}, " + ("to be looked at" if by["empty"] * 100 > len(all_of) else "under 1 in 100") if all_of else "") + "\n")
    return held


def test():
    def line(name, looks, said, quiet):
        head = "Dec 29 11:02:03.120 lamp pai-mind[7]: pai-mind: "
        return "".join(f"{head}line {name}: the look back: {look}\n" for look in looks) + f"{head}line {name}: whole; first words none, the end 9 ms after it came; 0 acts\n{head}decision d-{name} for {name}: said {said}, quiet {quiet}\n"
    fine = (line("a", ["nothing left to do"], "true", "-") + line("b", ["called set_reminder"], "true", "-") + line("b", [], "true", "-") + line("c", [], "false", "superseded")
            + line("d", ["nothing left to do"], "false", "acted") + line("e", ["called act (left out)", "nothing left to do"], "false", "model_empty") + line("f", ["none, it was stopped"], "false", "unsaid"))
    silent = line("g", ["called forget", "nothing left to do"], "false", "model_empty")
    fine += "11:02:03 pai-mind: decision d-9 for s-7-1: said false, quiet model_empty\n"
    for text, held, want in ((fine, True, {"said": 2, "other": 1, "acted": 1, "empty": 1, "unsaid": 1}), (fine + silent, False, {"told": 1, "empty": 1}), ("", False, {})):
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write(text)
            file.flush()
            assert report([file.name]) is held
            by = collections.Counter(one["kind"] for one in lines(file.name))
            assert all(by[kind] == count for kind, count in want.items()), by
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2:
        sys.exit("which journal?")
    else:
        report(sys.argv[1:])
