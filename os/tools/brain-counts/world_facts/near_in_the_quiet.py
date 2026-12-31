#!/usr/bin/env python3
"""Asked by itself, and told to nobody: does the lamp's own model say that somebody is near, in a room where nobody is? (`witness --page near.md`, #13331, 31 December)

    near_in_the_quiet.py WITNESS.jsonl [--empty STRETCHES.json]      STRETCHES: what `empty_stretches.py` found; without it the whole file counts as empty, by whoever says so
    near_in_the_quiet.py --somebody WITNESS.jsonl                    the other half: somebody sat there without a face all the while
    near_in_the_quiet.py --test

WITNESS.jsonl is on the lamp, a line for each picture; of it only "yes", "no" and how many faces and bodies the eyes had then are read, and nothing but numbers printed.
**Two in a row:** the lamp counts somebody only by a second picture, so a wrong one is a pair of answers next to each other that both say yes. A line without an answer breaks the pair.
**Bars, set on 31 December before any run:** nobody there, both yes in at most 1 pair of 100 · somebody there, yes to 9 of 10 pictures. Under a hundred answers no verdict.
"""
import argparse, json, sys

FEW = 100


def answers(lines, stretches=None):
    """[(when, True/False/None for no answer that can be read, faces, bodies)]"""
    out = []
    for line in lines:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if "text" not in row or stretches is not None and not any(began <= row["at_ms"] <= until for began, until in stretches):
            continue
        said = next((part.split(":", 1)[1].strip(" *\"'").lower() for part in reversed(row["text"].splitlines()) if part.strip(" *").lower().startswith("near") and ":" in part), "")
        out.append((row["at_ms"], True if said.startswith("yes") else False if said.startswith("no") else None, row.get("faces"), row.get("bodies")))
    return sorted(out, key=lambda one: one[0])


def show(found, somebody):
    read = [one for one in found if one[1] is not None]
    yes = sum(one[1] for one in read)
    pairs = [(one[1], other[1]) for one, other in zip(found, found[1:]) if None not in (one[1], other[1])]
    both = sum(one and other for one, other in pairs)
    seen = sum(bool(one[2]) for one in read)
    lines = ["| `near`, asked by itself | |", "|---|---:|", f"| answers · without one that can be read | {len(read)} · {len(found) - len(read)} |", f"| yes | {yes} |", f"| **two in a row, both yes** | **{both} of {len(pairs)}** |",
             f"| the eyes had a face then | {seen} |", f"| a body, by the eyes | {sum(bool(one[3]) for one in read)} |", ""]
    held = yes * 10 >= len(read) * 9 if somebody else both * 100 <= len(pairs)
    word = "too few answers to say" if len(read) < FEW else "held" if held else "MISSED"
    if seen and not somebody:
        word = f"no verdict: the eyes had a face in {seen}, so somebody was there"
    return "\n".join(lines + [f"**{'yes to 9 of 10' if somebody else 'both yes in 1 pair of 100 at most'}: {word}**"])


def test():
    row = lambda n, text, faces=0: json.dumps({"at_ms": n * 1000, "text": text, "faces": faces, "bodies": None, "took_ms": 5})
    lines = [row(n, "near: no") for n in range(200)]
    assert show(answers(lines), False).endswith("held**") and "0 of 199" in show(answers(lines), False)
    lines[50:52] = [row(50, "**near:** Yes, a hand"), row(51, "near: yes")]
    assert "| yes | 2 |" in show(answers(lines), False) and show(answers(lines), False).endswith("held**")
    lines[60:63] = [row(n, "near: yes") for n in range(60, 63)]
    told = show(answers(lines), False)
    assert "3 of 199" in told and told.endswith("MISSED**")
    # No answer between two yeses: they aren't next to each other.
    lines[61] = row(61, "(no answer)")
    assert "1 of 197" in show(answers(lines), False) and "199 · 1" in show(answers(lines), False)
    assert show(answers(lines, [[0, 50_000]]), False).endswith("too few answers to say**")
    assert "no verdict: the eyes had a face in 1" in show(answers([*lines, row(300, "near: no", 1)]), False)
    assert show(answers([row(n, "near: yes" if n % 10 else "near: no") for n in range(100)]), True).endswith("held**")
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file", nargs="?")
    parser.add_argument("--empty", metavar="STRETCHES.json")
    parser.add_argument("--somebody", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.file:
        parser.error("WITNESS.jsonl, please")
    stretches = json.load(open(args.empty)) if args.empty else None
    if args.empty and not stretches:
        sys.exit("no stretch with nobody there, so nothing to judge")
    with open(args.file, encoding="utf-8") as lines:
        found = answers(lines, stretches)
    if not found:
        sys.exit("NOTHING READ: no answer in that time")
    print(show(found, args.somebody))


if __name__ == "__main__":
    main()
