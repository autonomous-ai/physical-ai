#!/usr/bin/env python3
"""Does our Qwen see a smile in a face further back? Today a face is asked about from 14 of 100 of the picture's height on (`pai-world`'s `NEAR_SHARE`).

    python3 -B smile_further_back.py --cut FOLDER          the side camera's pictures, one in ten seconds, some 4 MB; needs `ffmpeg`. Nothing else is kept
    URL=... KEY=... python3 -B smile_further_back.py FOLDER          one call a picture and size, one at a time. A refusal or two failures in a row end it
    python3 -B smile_further_back.py --test

**The pictures:** a meeting of the AMI corpus (CC BY 4.0, volunteers who signed for being filmed), `IS1004d`: a side camera at the table's height that shows two people, and a close camera on each of them at the same second.
**The truth:** `smile_further_back.json`, read from the two close cameras by eye before the side camera's pictures were cut and before any model was asked: `smile`, on whom, plainly; `none`, on neither; `maybe` isn't asked.
**The sizes,** by the middle height of the faces that the Mac's own finder has in these 55 pictures (110, 110 and 107 of 110):

| size | a face is, of 100 of the height | how |
|---:|---:|---|
| 1.5 | 14.3 | the part with the two, cut out and 320 wide: as near as is asked about today, to hold the others against |
| 1.0 | 9.6 | the whole picture, 320 wide as the lamp sends it |
| 0.7 | 6.6 | the same, shrunk on a grey ground of the same size. What lies around it isn't a room, that is this one's weak side |

The question is the lamp's own (`them.md`, by `them.asked`).

**Bars, set before any picture (8248478648 on #13331), each size by itself:** a plain smile named 8 of 10 · a smile where none is at most 6 of 100. The near one has to hold them as well, else nothing is said of the smaller ones.
With 33 of `none` two wrong are the most.
It prints numbers and no word of an answer."""
import argparse, base64, json, os, pathlib, subprocess, sys, tempfile, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import them  # noqa: E402

FILM = "https://groups.inf.ed.ac.uk/ami/AMICorpusMirror/amicorpus/{0}/video/{0}.L.avi"
SIZES, GLAD = (1.5, 1.0, 0.7), {"smiles", "laughs"}


def moments():
    """[(meeting, number of the picture, whether somebody smiles)]"""
    marks = json.loads((HERE / "smile_further_back.json").read_text(encoding="utf-8"))
    out = []
    for name, one in marks.items():
        smile = sorted({n for some in one["smile"].values() for n in some})
        assert not set(smile) & set(one["none"]) and not set(one["maybe"]) & {*smile, *one["none"]}
        out += [(name, n, True) for n in smile] + [(name, n, False) for n in one["none"]]
    return sorted(out)


def cut(folder):
    for name in dict.fromkeys(name for name, *_ in moments()):
        into = folder / f"{name}.L"
        into.mkdir(parents=True, exist_ok=True)
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-user_agent", "film-count/1", "-i", FILM.format(name), "-vf", "fps=1/10:round=up", "-q:v", "3", str(into / "%04d.jpg")], check=True)
        print(f"{name}: {len(list(into.glob('*.jpg')))} pictures")


def sized(file, size, out):
    """`file` 320 wide: the part with the two of them, whole, or shrunk in the middle of a grey one as large"""
    way = "scale=320:-2" if size <= 1 else f"crop=iw/{size}:ih/{size}:iw*0.155:ih*0.31,scale=320:-2"
    if size < 1:
        way += f",scale=trunc(iw*{size}/2)*2:-2,pad=320:ceil(320*{ratio(file)}/2)*2:(ow-iw)/2:(oh-ih)/2:gray"
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-i", str(file), "-vf", way, "-q:v", "3", str(out)], check=True)
    return out


def ratio(file):
    said = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", str(file)], check=True, capture_output=True, text=True).stdout
    width, height = map(int, said.strip().split(",")[:2])
    return height / width


def run(shown, ask, wait=20):
    """[(size, whether somebody smiles, the kinds or None where it can't be read)]"""
    rows, failed = [], 0
    for size, smile, picture in shown:
        try:
            has, failed = them.kinds(ask(picture)), 0
        except (OSError, KeyError, ValueError) as error:
            failed += 1
            print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
            if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                print("ended: refused, or two in a row")
                return rows, False
            time.sleep(wait)
            continue
        rows.append((size, smile, has))
    return rows, True


def show(rows, whole):
    """{size: held, missed (False) or no verdict (None)}"""
    out = {}
    print("\n| size | plain smiles | named | none | called one | can't be read | |\n|---:|---:|---:|---:|---:|---:|---|")
    for size in SIZES:
        some = [row for row in rows if row[0] == size]
        smile, none = ([bool((has or set()) & GLAD) for _, shows, has in some if shows is what] for what in (True, False))
        enough = whole and len(smile) >= 20 and len(none) >= 30
        out[size] = sum(smile) * 10 >= len(smile) * 8 and sum(none) * 100 <= len(none) * 7 if enough else None
        says = "ended early or too few: no verdict" if out[size] is None else "held" if out[size] else "**MISSED**"
        print(f"| {size:.1f} | {len(smile)} | {sum(smile)} | {len(none)} | {sum(none)} | {sum(has is None for *_, has in some)} | {says} |")
    if out[1.5] is False:
        print("\nthe near one misses its own bars: nothing is said of the smaller ones")
    return out


def test():
    its = moments()
    assert (sum(smile for *_, smile in its), sum(not smile for *_, smile in its)) == (22, 33), its
    shown = [(size, smile, (size, smile)) for size in SIZES for _, _, smile in its]
    assert show(*run(shown, lambda one: "them: smiles (left)" if one[1] else "no")) == {1.5: True, 1.0: True, 0.7: True}
    # Furthest back it sees none; in the whole picture it sees one everywhere.
    assert show(*run(shown, lambda one: "smiles" if one[0] == 1.0 or one[1] and one[0] == 1.5 else "no")) == {1.5: True, 1.0: False, 0.7: False}
    wrong = iter(range(1_000))
    assert show(*run(shown[:55], lambda one: "smiles" if one[1] or next(wrong) < 3 else "no"))[1.5] is False
    wrong = iter(range(1_000))
    assert show(*run(shown[:55], lambda one: "smiles" if one[1] or next(wrong) < 2 else "no"))[1.5] is True

    def refused(_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert run(shown, refused) == ([], False) and set(show([], False).values()) == {None}
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "a.jpg"
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i", "color=red:s=352x288", "-frames:v", "1", str(file)], check=True)
        for size in SIZES:
            made = sized(file, size, pathlib.Path(folder) / f"{size}.jpg")
            assert round(ratio(made) * 320) in (260, 262), ratio(made)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?", type=pathlib.Path)
    given.add_argument("--cut", action="store_true")
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.folder:
        sys.exit("a folder, please")
    if given.cut:
        return cut(given.folder)
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    into = pathlib.Path(tempfile.mkdtemp(prefix="further-"))
    # The first picture of `fps` is the film's first second, so number 0 is `0001.jpg`.
    shown = [(size, smile, sized(given.folder / f"{name}.L" / f"{n + 1:04d}.jpg", size, into / f"{name}-{n}-{size}.jpg")) for size in SIZES for name, n, smile in moments()]
    print(f"{len(shown)} calls", flush=True)
    if given.dry:
        return print(into)
    show(*run(shown, lambda file: them.asked(base64.b64encode(file.read_bytes()).decode())))


if __name__ == "__main__":
    sys.exit(main())
