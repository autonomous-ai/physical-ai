#!/usr/bin/env python3
"""How many thoughts an hour does a face begin that shows no smile, when somebody sits there for an hour? By film, with the lamp's own question (`them.py`) in the program's own rhythm (`face.rs`).

    python3 films.py --long FILMS                          the four films, 500 MB, by `os/tools/brain-counts/films/moves/films.py` of `23508a46ad`; needs `ffmpeg`
    URL=... KEY=... python3 -B smiles_in_films.py FILMS                   some 410 calls, one at a time. A refusal or two failures in a row end it
    python3 -B smiles_in_films.py --dry FILMS                             cuts the pictures, asks nobody
    python3 -B smiles_in_films.py --test

**Why:** by single pictures it said "smiles" wrongly in 5 of 86 (print 4551). Asked every ten seconds that could be some twenty thoughts an hour about nothing, and in the hour from 9:45 on 31 December somebody was near for 1.2 minutes only.
**How:** one picture in ten seconds, as `face.rs` asks while somebody is near. A thought begins where an answer has a smile or a laugh and the one before had none; where nobody is there it forgets, and isn't asked.
**What it's held against:** `smiles_in_films.json`, read from the same pictures before any model was asked.

**Bars, before any run:** begun at a face that shows none (`n`): at most 15 an hour (the PM's, 8226228006 on #13270) · a plain smile (`s`) named: 8 of 10, as before · readable: 49 of 50. What may be a smile (`?`) counts for neither side and stands beside it.
**It can't show:** a face at the desk's distance through the lamp's own lens, these are nearer; "looks at you", as that hangs on the eyes; and the program skips a picture that shows nothing new, so here it's asked a little more often than there.
Four people in meetings, one of them smiles most of the time. It prints the film, the second and the kinds, and no word of the answer."""
import argparse, base64, json, os, pathlib, subprocess, sys, tempfile, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import them  # noqa: E402

EVERY = 10  # seconds, `describe::EVERY`
GLAD = {"smiles", "laughs"}


def sheet():
    return {name: marks for name, marks in json.loads((HERE / "smiles_in_films.json").read_text(encoding="utf-8")).items() if set(marks) <= set("s?n-") and len(marks) > 20}


def pictures(films, name, folder):
    """The film's pictures at 0, 10, 20 s and on, 320 wide as the lamp sends them."""
    out = folder / name
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-i", str(films / f"{name}.mp4"), "-vf", f"fps=2:round=up,select='not(mod(n\\,{2 * EVERY}))',scale=320:-2", "-fps_mode", "passthrough", "-q:v", "3", str(out / "%03d.jpg")], check=True)
    return sorted(out.glob("*.jpg"))


def run(shown, ask, wait=20):
    """[(film, second, mark, the kinds or None where it can't be read, whether a thought begins)]; None behind them where it ended early."""
    rows, failed = [], 0
    for name, marks, files in shown:
        glad = False
        for number, (mark, file) in enumerate(zip(marks, files)):
            if mark == "-":
                glad = False
                continue
            try:
                has, failed = them.kinds(ask(file)), 0
            except (OSError, KeyError, ValueError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return rows, False
                time.sleep(wait)
                continue
            begins = has is not None and bool(has & GLAD) and not glad
            # An answer that can't be read takes nothing back.
            glad = glad if has is None else bool(has & GLAD)
            rows.append((name, number * EVERY, mark, has, begins))
            print(f"{name} · {number * EVERY} s · {mark} · {'?' if has is None else ' '.join(sorted(has)) or 'no'}{' · begins' if begins else ''}", flush=True)
    return rows, True


def verdict(rows, whole):
    hours = len(rows) * EVERY / 3600
    begun = sum(begins for *_, mark, _, begins in rows if mark == "n")
    smiles = [bool((has or set()) & GLAD) for _, _, mark, has, _ in rows if mark == "s"]
    read = sum(has is not None for *_, has, _ in rows)
    enough = whole and len(rows) >= 380
    return {f"begun at a face that shows no smile: {begun} in {hours:.2f} h, {begun / hours if hours else 0:.0f} an hour, 15": begun <= 15 * hours if enough else None,
            f"a plain smile named: {sum(smiles)} of {len(smiles)}, 8 of 10": sum(smiles) * 10 >= len(smiles) * 8 if enough else None,
            f"readable: {read} of {len(rows)}, 49 of 50": read * 50 >= len(rows) * 49 if enough else None}


def show(rows, whole):
    print("\n| film | shows | pictures | called a smile or a laugh | begins a thought |\n|---|---|---:|---:|---:|")
    for name in dict.fromkeys(row[0] for row in rows):
        for mark, says in (("s", "a smile"), ("?", "may be one"), ("n", "none")):
            some = [row for row in rows if row[0] == name and row[2] == mark]
            print(f"| {name} | {says} | {len(some)} | {sum(bool((row[3] or set()) & GLAD) for row in some)} | {sum(row[4] for row in some)} |")
    print("\n| bar | |\n|---|---|\n" + "\n".join(f"| {bar} | {'ended early or too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(rows, whole).items()))


def test():
    marks = sheet()
    assert {name: len(one) for name, one in marks.items()} == {"TS3003a-0495": 101, "TS3012d-1171": 116, "IB4002-0655": 120, "TS3007a-0000": 120}
    shown = [(name, one, list(one)) for name, one in marks.items()]
    right = lambda mark: "them: smiles" if mark == "s" else "them: no"
    rows, whole = run(shown, right)
    show(rows, whole)
    assert whole and all(verdict(rows, whole).values())
    held = lambda ask: list(verdict(*run(shown, ask)).values())
    assert held(lambda mark: "no") == [True, False, True] and held(lambda mark: "a nice person") == [True, False, False]
    turn = iter(range(10_000))
    assert held(lambda mark: "laughs" if next(turn) % 2 or mark == "s" else "no")[0] is False
    # It goes on smiling: one thought. Somebody goes and another comes: a second one. One that can't be read takes nothing back.
    one = lambda marks, says: [row[4] for row in run([("a", marks, says)], lambda say: say)[0]]
    assert one("nnn", ["smiles", "laughs", "smiles"]) == [True, False, False] and one("n-n", ["smiles", "", "smiles"]) == [True, True] and one("nnn", ["smiles", "a nice person", "smiles"]) == [True, False, False]

    def refused(_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert run(shown, refused) == ([], False) and None in verdict([], False).values()

    def down(_):
        raise TimeoutError
    assert run(shown, down, wait=0) == ([], False)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.films:
        sys.exit("the folder of the films, please")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = pathlib.Path(tempfile.mkdtemp(prefix="smiles-"))
    shown = [(name, marks, pictures(given.films, name, folder)) for name, marks in sheet().items()]
    for name, marks, files in shown:
        if len(files) != len(marks):
            sys.exit(f"{name}: {len(files)} pictures, {len(marks)} marks: another cut")
    print(f"{sum(len(marks) - marks.count('-') for _, marks, _ in shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(*run(shown, lambda file: them.asked(base64.b64encode(file.read_bytes()).decode())))


if __name__ == "__main__":
    sys.exit(main())
