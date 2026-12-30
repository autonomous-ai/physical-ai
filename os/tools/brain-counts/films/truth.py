#!/usr/bin/env python3
"""Check the source and time range behind each film sheet before reading model answers."""
import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path
from urllib.parse import urlsplit

# The lamp runs scripts with -I. Use the reader beside this file in either mode.
if sys.flags.isolated:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
from told_by_a_film import sheet


def finite(value):
    return type(value) in (int, float) and math.isfinite(value)


def sources(paths):
    """One name per cut. Different cuts of one source may share a checksum."""
    films, cuts = {}, {}
    for path in paths:
        for n, line in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
                if not isinstance(row, dict):
                    raise ValueError("expected a JSON object")
                for key in ("film", "url", "sha256", "license", "by"):
                    if not isinstance(row.get(key), str) or not row[key].strip():
                        raise ValueError(f"missing {key}")
                name = row["film"]
                if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", name):
                    raise ValueError("use a film name without spaces or directories")
                url = urlsplit(row["url"])
                if url.scheme not in ("http", "https") or not url.hostname or url.username:
                    raise ValueError("expected a public source URL")
                digest = row["sha256"].lower()
                if not re.fullmatch("[0-9a-f]{64}", digest):
                    raise ValueError("expected the source SHA-256")
                start, stop = row.get("from_s"), row.get("to_s")
                if not (finite(start) and finite(stop) and 0 <= start < stop):
                    raise ValueError("expected 0 <= from_s < to_s")
                if not 10 <= round(stop - start, 9) <= 60:
                    raise ValueError("choose a clip of 10 to 60 seconds")
                second = row.get("second")
                if second is not None and not isinstance(second, str):
                    raise ValueError("expected a reviewer name for second")
                if second and second.strip().casefold() == row["by"].strip().casefold():
                    raise ValueError("two readings need two people")
                if name in films:
                    raise ValueError(f"repeated film name {name}")
                cut = digest, start, stop
                if cut in cuts:
                    raise ValueError(f"same cut as {cuts[cut]}")
                films[name] = row
                cuts[cut] = name
            except ValueError as exc:
                raise ValueError(f"{path}:{n}: {exc}") from exc
    if not films:
        raise ValueError("no sources")
    return films


def verify(folder, row):
    """Check bytes locally. Never download or upload a film."""
    matches = [p for p in folder.glob(row["film"] + ".*") if p.is_file() and p.stem == row["film"]]
    if len(matches) != 1:
        raise ValueError("expected one original file named " + row["film"] + ".*")
    digest = hashlib.sha256()
    with matches[0].open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != row["sha256"].lower():
        raise ValueError("source bytes differ from the recorded SHA-256")


def read_sheet(folder, name, length):
    path = folder / (name + ".csv")
    rows, errors = sheet(path)
    for row in rows:
        if row["from"] >= length or (row["until"] != math.inf and row["until"] > length):
            errors.append(f"{row['from']:g}s: outside the {length:g}s clip")
        if not row["what"]:
            errors.append(f"{row['from']:g}s: describe the visible event")
    if errors:
        raise ValueError(f"{path}: " + ", ".join(errors))
    return rows


def compare(left, right, length):
    """Flag disagreements for a joint viewing. Each moment can be paired once."""
    remaining = list(right)
    for a in left:
        candidates = [b for b in remaining if a["kind"] == b["kind"]]
        if not candidates:
            yield f"first only at {a['from']:g}s: {a['what']}"
            continue
        b = min(candidates, key=lambda r: abs(r["from"] - a["from"]))
        remaining.remove(b)
        end_a, end_b = (min(row["until"], length) for row in (a, b))
        differences = []
        if round(abs(a["from"] - b["from"]), 9) > 1 or round(abs(end_a - end_b), 9) > 1:
            differences.append("timing")
        if a["act"] != b["act"]:
            differences.append("act")
        if a["words"] and b["words"] and set(a["words"]).isdisjoint(b["words"]):
            differences.append("words")
        if differences:
            yield (f"{', '.join(differences)}: "
                   f"{a['from']:g}–{end_a:g}s {a['what']} ({a['act']}) / "
                   f"{b['from']:g}–{end_b:g}s {b['what']} ({b['act']})")
    for b in remaining:
        yield f"second only at {b['from']:g}s: {b['what']}"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path, help="one or more JSONL source lists")
    parser.add_argument("--sheets", type=Path, required=True, help="folder with NAME.csv for each clip")
    parser.add_argument("--second", type=Path, help="independent sheets to compare before scoring")
    parser.add_argument("--media", type=Path, help="verify local NAME.ext originals by SHA-256")
    args = parser.parse_args(argv)
    try:
        films = sources(args.sources)
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    quiet = moments = review = invalid = 0
    # The scorer takes the whole directory. Never let an unlisted sheet into that set.
    for folder in (args.sheets, args.second):
        if folder is None:
            continue
        for path in sorted(folder.glob("*.csv")):
            if path.stem not in films:
                print(f"{path}: no matching source", file=sys.stderr)
                invalid += 1
    for name, row in films.items():
        length = round(row["to_s"] - row["from_s"], 9)
        try:
            if args.media:
                verify(args.media, row)
            first = read_sheet(args.sheets, name, length)
            if args.second:
                if not (row.get("second") or "").strip():
                    raise ValueError("a comparison needs the second reviewer's name")
                if (args.sheets / (name + ".csv")).samefile(args.second / (name + ".csv")):
                    raise ValueError("the two readings are the same file")
                other = read_sheet(args.second, name, length)
                issues = list(compare(first, other, length))
                if issues:
                    review += 1
                    for issue in issues:
                        print(f"{name}: {issue}")
        except (OSError, ValueError) as exc:
            print(f"{name}: {exc}", file=sys.stderr)
            invalid += 1
            continue
        quiet += not first
        moments += len(first)
    print(f"{len(films)} films, {quiet} quiet, {moments} moments, {invalid} invalid, {review} to review")
    return int(bool(invalid or review))


if __name__ == "__main__":
    sys.exit(main())
