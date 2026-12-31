#!/usr/bin/env python3
"""Fetches the films of `films.jsonl` and cuts them: dangers a friend would call out at, and as much that only looks like one. No film lies here, only where each is, its checksum and the part that plays.

    python3 films.py FOLDER [NAME ...]     NAME.mp4 for each, 640 wide at most, 25 pictures a second, without sound; needs `ffmpeg`
    python3 films.py --test

`NAME.csv` beside it is its truth sheet, in Quiet 2's form (8237647665 on #13270); its seconds count from the first picture of the cut film. All are free: public domain, CC0 or CC BY(-SA), by the mark at their source. Those of 1951 to 1991 are acted.
What none of them is: the lamp's own lens, height and light. `camera` in the list says what else a room never has: `still`, it stands; `moves`, it pans or is held in the hand, a little or much; `cuts`, there's a change of shot,
which can look like somebody who came or left. Whoever counts comings and goings takes `still` alone (Learn, 8238516126)."""
import csv
import hashlib
import json
import pathlib
import subprocess
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
HEAD = ["from", "until", "kind", "words", "act", "what"]
KINDS = {"came", "left", "new", "gone", "moved", "changed", "danger", "smiles", "laughs", "tired", "sad", "does"}


def films():
    return [json.loads(line) for line in (HERE / "films.jsonl").read_text(encoding="utf-8").splitlines() if line.strip()]


def fetched(one, folder):
    kept = folder / one["sha256"]
    for wait in (5, 20, 60, 0):
        if kept.exists():
            return kept
        try:
            with urllib.request.urlopen(urllib.request.Request(one["url"], headers={"User-Agent": "lamp-count/1"}), timeout=60) as answer, open(kept.with_suffix(".part"), "wb") as out:
                digest = hashlib.sha256()
                while more := answer.read(1 << 20):
                    digest.update(more)
                    out.write(more)
        except urllib.error.HTTPError as error:
            if error.code not in (429, 503) or not wait:
                raise
            time.sleep(wait)
            continue
        if digest.hexdigest() != one["sha256"]:
            raise ValueError(f"{one['film']}: the source gives another file")
        kept.with_suffix(".part").rename(kept)
    return kept


def cut(one, source, out):
    """The part that plays, and of the picture only `crop` where one is given: left, top, width and height in the source's points."""
    crop = "crop={2}:{3}:{0}:{1},".format(*one["crop"]) if one.get("crop") else ""
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(one["from_s"]), "-t", f"{one['to_s'] - one['from_s']:.2f}", "-i", str(source), "-vf", crop + "scale='min(640,iw)':-2,fps=25,setsar=1", "-an", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", str(out)], check=True)


def test():
    every = films()
    assert len({one["film"] for one in every}) == len(every)
    for one in every:
        assert {"film", "url", "sha256", "license", "from_s", "to_s", "by"} <= set(one) and one["url"].startswith("https://") and len(one["sha256"]) == 64, one["film"]
        assert one["camera"] in ("still", "moves", "cuts"), one["film"]
        long = one["to_s"] - one["from_s"]
        assert 8 <= long <= 62, (one["film"], long)
        # The sheets come a commit later, so that the second reader sees none before writing theirs.
        if not (HERE / f"{one['film']}.csv").exists():
            continue
        with open(HERE / f"{one['film']}.csv", newline="", encoding="utf-8") as file:
            head, *rows = csv.reader(file)
        assert head == HEAD, one["film"]
        for since, until, kind, _, act, what in rows:
            assert 0 <= float(since) < long and (not until or float(since) <= float(until) <= long) and kind in KINDS and act in ("yes", "no", "either") and what, (one["film"], since)
    print(f"test: green, {len(every)} films, {sum(one['to_s'] - one['from_s'] for one in every):.0f} s")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit("usage: films.py FOLDER [NAME ...]")
    else:
        to = pathlib.Path(sys.argv[1])
        (to / "sources").mkdir(parents=True, exist_ok=True)
        for film in films():
            if len(sys.argv) == 2 or film["film"] in sys.argv[2:]:
                cut(film, fetched(film, to / "sources"), to / f"{film['film']}.mp4")
                print(film["film"], flush=True)
