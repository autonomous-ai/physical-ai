#!/usr/bin/env python3
"""A witness for the hours in which two ways of thinking are held against each other: what was to be seen, every three seconds, whatever the lamp looked at or left out. For the readers' lists (the PM on #13270, 30 Dec).

    KEY=... python3 -B witness.py VIDEO --begins 2026-12-31T08:29:00.000+07:00 --out FILE [--every 3]
    KEY=... python3 -B witness.py FOLDER --out FILE          the pictures in it are named by when they were taken: 1798680540000.jpg, ms
    python3 -B witness.py VIDEO --begins ... --dry           how many it would ask, and asks none
    python3 -B witness.py --test

It reads a recording and never the lamp: nothing of it runs there, asks its camera, takes from its thinking or makes it slower, and what is on the recording it can be asked twice. Each picture goes by itself, 320 wide as the
lamp's thinking has it, with `describe.md` to the letter, to the same model by the same address (`models`, pai-thought's line; URL and MODEL over it).

FILE, for its owner alone (0600), has a line for each picture, in order: {"at_ms", "seen"}, or "same": no cell of it was other than in the last one asked, by the lamp's own measure of a cell, but not laid on each other first, so it asks rather too often; or "failed": no answer in
three tries, so nobody knows. {"gap_ms"} stands where the recording has no picture for more than twice --every: **a gap is no quiet minute, the readers have to see it.** No picture is kept, and only counts are printed.

What it can't: see what the camera wasn't turned to. And it's the lamp's own model, so what that one never sees nobody here sees either.
"""
import argparse, base64, concurrent.futures, datetime, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy" / "robots" / "lamp"
WORDS = "What you see now:"  # `describe.rs`, of a picture alone
WIDE, HIGH, CELL, STEP = 160, 120, 10, 8  # `another.rs`: how small it is held against the last, and how far a cell's mean has to move
TRIES, AT_ONCE, WITHIN = 3, 2, 60


def ffmpeg(*given, **more):
    done = subprocess.run(["ffmpeg", "-hide_banner", "-nostdin", *map(str, given)], capture_output=True, **more)
    if done.returncode:
        sys.exit("ffmpeg: " + done.stderr.decode(errors="replace").strip().split("\n")[-1])
    return done


def of_video(video, begins, every, folder):
    """[(ms, file)], by each frame's own time in the recording, and not by counting: a recording may leave frames out."""
    chosen = f"select='isnan(prev_selected_t)+gte(t-prev_selected_t\\,{every})',showinfo,scale=320:-2"
    said = ffmpeg("-i", video, "-an", "-vf", chosen, "-fps_mode", "passthrough", "-q:v", 3, folder / "%06d.jpg").stderr.decode(errors="replace")
    times = [float(one) for one in re.findall(r"Parsed_showinfo.*? pts_time:\s*(-?[\d.]+)", said)]
    files = sorted(folder.glob("*.jpg"))
    if len(times) != len(files):
        sys.exit(f"{len(files)} pictures and {len(times)} times: nobody knows which is when")
    return [(begins + round(at * 1000), file) for at, file in zip(times, files)]


def of_folder(given, every, folder):
    out = []
    for file in sorted((one for one in given.iterdir() if re.fullmatch(r"\d{13}\.jpe?g", one.name)), key=lambda one: int(one.stem)):
        if not out or int(file.stem) - out[-1][0] >= every * 1000:
            small = folder / f"{file.stem}.jpg"
            ffmpeg("-i", file, "-vf", "scale=320:-2", "-q:v", 3, small)
            out.append((int(file.stem), small))
    return out


def cells(file):
    grey = ffmpeg("-i", file, "-vf", f"scale={WIDE}:{HIGH}:flags=area,format=gray", "-f", "rawvideo", "-").stdout
    return [sum(sum(grey[row * WIDE + left:row * WIDE + left + CELL]) for row in range(top, top + CELL)) / CELL ** 2 for top in range(0, HIGH, CELL) for left in range(0, WIDE, CELL)]


def ask(file):
    model, base = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    shown = "data:image/jpeg;base64," + base64.b64encode(file.read_bytes()).decode()
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": (LAMP / "thought" / "describe.md").read_text(encoding="utf-8").strip()},
                         {"role": "user", "content": [{"type": "text", "text": WORDS + "\n/no_think"}, {"type": "image_url", "image_url": {"url": shown}}]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=WITHIN) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def seen(answer):
    """Its line `seen:`, on one line. None where there's none."""
    found = re.search(r"^\W*seen\W*:\W*(.+)", answer, re.I | re.M | re.S)
    return " ".join(found[1].split()) if found else None


def witness(pictures, every, asks, wait=2.0):
    """Lines in order, each as soon as it's its turn."""
    def one(file):
        for n in range(TRIES):
            try:
                if text := seen(asks(file)):
                    return text
            except (urllib.error.URLError, OSError, ValueError, KeyError, IndexError):
                pass
            time.sleep(wait * (n + 1) if n + 1 < TRIES else 0)
        return None

    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as pool:
        last, before, rows = None, None, []
        for at, file in pictures:
            if before is not None and at - before > 2_000 * every:
                rows.append(({"at_ms": before, "gap_ms": at - before}, None))
            before, now = at, cells(file)
            other = last is None or any(abs(a - b) > STEP for a, b in zip(now, last))
            rows.append(({"at_ms": at}, pool.submit(one, file) if other else "same"))
            last = now if other else last
        for row, answer in rows:
            if answer == "same":
                row["same"] = True
            elif answer:
                text = answer.result()
                row.update({"seen": text} if text else {"failed": True})
            yield row


def told(rows, took=None):
    count = lambda name: sum(name in row for row in rows)
    return f"{len(rows) - count('gap_ms')} pictures: {count('seen')} told, {count('same')} the same, {count('failed')} failed; {count('gap_ms')} gaps, {sum(row.get('gap_ms', 0) for row in rows) / 1000:.0f} s" + (f"; {took:.0f} s" if took else "")


def test():
    prompt = (LAMP / "thought" / "describe.md").read_text(encoding="utf-8")
    assert "seen:" in prompt and WORDS in (HERE.parents[2] / "crates" / "thought" / "src" / "describe.rs").read_text(encoding="utf-8")
    assert seen("seen: A cup,\nand a lamp.") == "A cup, and a lamp." and seen("**Seen:** a desk") == "a desk" and seen("I see a desk") is None
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        video = folder / "hour.mp4"
        # Half a minute of a desk. A cup comes after 10 s, stays for 6 and goes.
        ffmpeg("-f", "lavfi", "-i", "color=c=gray:s=640x480:r=10:d=30", "-vf", "drawbox=x=300:y=200:w=60:h=80:color=white:t=fill:enable='between(t,10,16)'", "-y", video)
        begins, tries = 1_798_680_540_000, {}

        def asks(file):
            tries[file] = tries.get(file, 0) + 1
            if len(tries) == 1 and tries[file] == 1:
                raise OSError("the line is down once")
            return "seen: " + ("a desk with a white cup" if max(cells(file)) > 200 else "an empty desk")
        for name, pictures in (("video", lambda to: of_video(video, begins, 3, to)), ("folder", None)):
            to = folder / name
            to.mkdir()
            if pictures:
                shown = pictures(to)
            else:
                given = folder / "given"
                given.mkdir()
                for at, file in shown:
                    (given / f"{at}.jpg").write_bytes(file.read_bytes())
                shown = of_folder(given, 3, to)
            rows = list(witness(shown, 3, asks, wait=0))
            cup = [(row["at_ms"] - begins) / 1000 for row in rows if "cup" in row.get("seen", "")]
            assert cup and all(10 <= at <= 16.1 for at in cup), (name, rows)
            assert [row["at_ms"] for row in rows] == sorted(row["at_ms"] for row in rows) and len(rows) == 10, rows
            after = [row for row in rows if row["at_ms"] > begins + 17_000]
            assert "empty" in after[0]["seen"] and all("same" in row for row in after[1:]), after
        # Frames that are missing are a gap, and no answer is no quiet picture.
        rows = list(witness(shown[:2] + shown[6:], 3, lambda file: "no line", wait=0))
        assert [row.get("gap_ms") for row in rows if "gap_ms" in row] == [15_000] and "failed" in rows[0], rows
        assert told(rows) == "6 pictures: 0 told, 5 the same, 1 failed; 1 gaps, 15 s", told(rows)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("pictures", nargs="?", type=pathlib.Path)
    parser.add_argument("--begins", help="the video's first frame, with its zone")
    parser.add_argument("--every", type=float, default=3)
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--test", action="store_true")
    given = parser.parse_args()
    if given.test:
        return test()
    if not given.pictures or not (given.dry or given.out):
        parser.error("PICTURES and --out, please, or --dry")
    if given.out and given.out.exists():
        parser.error("--out is there already: another name, please")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    began = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="witness-") as folder:
        folder = pathlib.Path(folder)
        if given.pictures.is_dir():
            pictures = of_folder(given.pictures, given.every, folder)
        else:
            begins = datetime.datetime.fromisoformat(given.begins) if given.begins else None
            if not begins or not begins.tzinfo:
                parser.error("--begins with its zone, please: 2026-12-31T08:29:00.000+07:00")
            pictures = of_video(given.pictures, round(begins.timestamp() * 1000), given.every, folder)
        if not pictures:
            sys.exit("NOTHING READ: no picture in it")
        if given.dry:
            return print(told(list(witness(pictures, given.every, lambda file: "seen: -"))).replace("told", "to ask"))
        rows = []
        with open(os.open(given.out, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w", encoding="utf-8") as out:
            for row in witness(pictures, given.every, ask):
                rows.append(row)
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                out.flush()
        print(told(rows, time.monotonic() - began))


if __name__ == "__main__":
    main()
