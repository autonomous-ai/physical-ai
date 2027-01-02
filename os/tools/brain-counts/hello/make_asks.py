#!/usr/bin/env python3
"""Writes `asks.json`: what the lamp's own program asks as somebody comes, from `arrivals.tsv`, each picture by its film and second. Run where the films and a built `arrival_asked` are; asks no model.

    python3 -B make_asks.py FILMS ARRIVAL_ASKED      # FILMS is the folder with Moves' 63 free films"""
import ast
import json
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ACTS = HERE.parents[2] / "acts/acts"
# The time of day for each arrival, in minutes: a working day.
DAY = [8 * 60 + 40, 9 * 60 + 15, 10 * 60 + 5, 11 * 60 + 30, 13 * 60 + 10, 14 * 60 + 45, 16 * 60 + 20, 18 * 60 + 5]


def arrivals():
    lines = (HERE / "arrivals.tsv").read_text(encoding="utf-8").splitlines()
    return [line.split("\t") for line in lines if line and not line.startswith("#")]


def acts():
    """Each act by its name, and the first line of what its file says of it, as `pai-act` lists them."""
    out = []
    for path in sorted(ACTS.glob("*.py")):
        for node in ast.parse(path.read_text(encoding="utf-8")).body:
            if isinstance(node, ast.AsyncFunctionDef) and node.name == path.stem and ast.get_docstring(node):
                out.append({"name": path.stem, "line": ast.get_docstring(node).splitlines()[0], "digest": ""})
    return out


def cut(films, folder, film, second):
    path = pathlib.Path(folder, f"{film}_{second}.jpg")
    if not path.exists():
        subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-ss", second, "-i", str(films / film), "-frames:v", "1", "-vf", "scale=320:-2:out_range=full,format=yuvj420p", "-q:v", "3", str(path)], check=True)
    return str(path)


def main(films, program):
    films = pathlib.Path(films)
    with tempfile.TemporaryDirectory() as folder:
        def look(ago_s, film, second, **more):
            return {"ago_s": ago_s, "picture": cut(films, folder, film, second), "name": f"PICTURE {film} {second}", **more}
        out = []
        for n, (film, come, place, empty, turned, back) in enumerate(arrivals()):
            faces = turned == "yes"
            # A quarter of an hour of an empty place, and somebody has come.
            comes = look(0, film, come, event="arrived", visit="visit-1", since_ago_s=2, facing=faces, nobody_ago_s=1_800)
            out.append({"id": f"a{n:02}", "minute": DAY[n % 8], "looks": [look(900, place, empty), look(300, place, empty), look(4, place, empty), comes]})
            if back:
                # They came twelve minutes ago, it said hello, they sat there, left two minutes ago and are back.
                sat = [look(720, film, come, event="arrived", visit="visit-0", since_ago_s=722, facing=True, nobody_ago_s=1_800), look(714, film, come, visit="visit-0", since_ago_s=722, facing=True, spoken=True, said="Oh, hi there! Nice to see you."),
                       look(400, film, come, visit="visit-0", since_ago_s=722, spoken=True), look(122, film, come, visit="visit-0", since_ago_s=722, spoken=True)]
                out.append({"id": f"b{n:02}", "minute": DAY[n % 8], "looks": [look(900, place, empty), *sat, look(120, place, empty, event="left"), look(4, place, empty), {**comes, "nobody_ago_s": 120}]})
        given = pathlib.Path(folder, "given.json")
        given.write_text(json.dumps({"acts": acts(), "arrivals": out}), encoding="utf-8")
        done = subprocess.run([program, str(given)], check=True, capture_output=True, text=True).stdout.splitlines()
    rows = [json.loads(line) for line in done]
    pages = {row["messages"][0]["content"] if isinstance(row["messages"][0]["content"], str) else json.dumps(row["messages"][0]["content"]) for row in rows}
    print(len(rows), "asked,", len(pages), "page(s); thoughts each:", sorted({(row["id"][0], row["thoughts"]) for row in rows}), "other questions:", sorted({kind for row in rows for kind in row["kinds"]}))
    assert len(pages) == 1
    (HERE / "asks.json").write_text(json.dumps({"page": rows[0]["messages"][0], "asks": [{"id": row["id"], "messages": row["messages"][1:]} for row in rows]}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(*sys.argv[1:])
