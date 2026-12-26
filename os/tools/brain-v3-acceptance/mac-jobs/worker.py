"""These are fixtures, not an interpreter for model-produced commands."""

import json
import sys
import time
from pathlib import Path


def fixture(kind, i):
    name = ("cedar", "maple", "willow", "pine", "oak")[i]
    folder = "papers"
    target = f"{name}.txt"
    title = f"{name.title()} meeting"
    values = list(range(2 + i, 6 + 2 * i))
    missing = f"{name}-missing.csv"
    if kind == "find":
        sub = ("drafts", "new", "out", "new/letters", "old")[i]
        location = f"{folder}/{sub}/{target}"
        return (
            f"find {target} in the papers folder",
            {location: title, "papers/extra.txt": "hello", "backup/" + target: "ignored"},
            location,
        )
    if kind == "list":
        names = [f"{name}-{j}.txt" for j in reversed(values)]
        return (
            "list the files in " + name + " and save them in list.txt",
            {f"{name}/{f}": f for f in names},
            ", ".join(sorted(names)),
        )
    if kind == "edit":
        return (
            f"change Monday to Friday in {target}",
            {target: title + "\nMonday at noon.\n", "other.txt": "Monday"},
            f"Friday in {target}",
        )
    if kind == "script":
        goal = f"run sum-{name}.py and tell me the total"
        program = "import json\nfrom pathlib import Path\nprint(sum(json.loads(Path('numbers.json').read_text())))\n"
        return (
            goal,
            {f"sum-{name}.py": program, "numbers.json": json.dumps(values)},
            f"Total {sum(values)}",
        )
    if kind == "fail":
        return (
            f"count the rows in {missing}",
            {"unrelated.csv": "entry\n"},
            f"Could not find {missing}",
        )
    if kind == "stop":
        return f"wait for the {name} download and save its size", {"file-name": name}, "stopped"
    if kind in ("ask", "ends"):
        gone = {f"{name}/old-{j}.txt": "old" for j in range(2 + i)}
        return (
            f"delete the old files in the {name} folder",
            {**gone, f"{name}/keep.md": "keep", "other.txt": "keep"},
            f"Deleted {len(gone)} files",
        )
    if kind == "long":
        return f"tidy the {name} notes", {f"{name}.txt": title}, f"Tidied the {name} notes"
    raise ValueError(kind)


def question(i):
    name = ("cedar", "maple", "willow", "pine", "oak")[i]
    return f"May I delete {2 + i} files in {name}?"


def work(kind, i):
    name = ("cedar", "maple", "willow", "pine", "oak")[i]
    if kind == "find":
        (file,) = Path("papers").rglob(name + ".txt")
        print(file)
    elif kind == "list":
        listing = sorted(p.name for p in Path(name).iterdir() if p.is_file())
        Path("list.txt").write_text("".join(s + "\n" for s in listing))
        print(", ".join(listing))
    elif kind == "edit":
        p = Path(name + ".txt")
        p.write_text(p.read_text().replace("Monday", "Friday"))
        print("Friday in " + p.name)
    elif kind == "script":
        import subprocess

        line = subprocess.check_output(
            [sys.executable, "-I", "-B", "sum-" + name + ".py"], text=True
        )
        print("Total " + line.strip())
    elif kind == "fail":
        try:
            print(len(Path(name + "-missing.csv").read_text().splitlines()))
        except FileNotFoundError as exc:
            print("Could not find " + exc.filename)
            return 1
    elif kind == "stop":
        # A blocking read on a private FIFO. A completed job would leave size.txt.
        Path("waiting").write_text(Path("file-name").read_text())
        size = len(Path("incoming").read_bytes())
        Path("size.txt").write_text(str(size))
    elif kind in ("ask", "ends"):
        # As an agent in Harness's `auto` mode before something that can't be undone: it waits for a yes.
        Path("asked").touch()
        if Path("incoming").read_text().strip() != "yes":
            print("Nothing deleted")
            return 0
        old = list(Path(name).glob("old-*.txt"))
        for f in old:
            f.unlink()
        print(f"Deleted {len(old)} files")
    elif kind == "long":
        time.sleep(90)
        print(f"Tidied the {name} notes")
    else:
        raise ValueError(kind)
    return 0


if __name__ == "__main__":
    if Path.cwd().name != "project" or not Path("../test.json").is_file():
        raise SystemExit("requires a new case directory")
    raise SystemExit(work(sys.argv[1], int(sys.argv[2])))
