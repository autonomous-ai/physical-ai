#!/usr/bin/env python3
"""What a soft picture does to "looks at the lamp": known looks, put soft, in motion and dark, through the eyes' own detector, crop, mesh and reader.

    soft_looks.py REPLAY MODELS FOLDER   REPLAY: `cargo build --release -p pai-eyes --example gaze_replay`; MODELS: the folder of its two files. Needs ffmpeg. 2 min

The free photos of `turned.json`: people who look into the camera, and people busy with a screen, a book or a page. One whose source gives another file by now is
left out and said. Each is laid into a frame of 1280 by 960 with the eyes 24, 16 and 10 px apart in the detector's picture of 320, and made worse there. The gaze
model is not in it: a product lamp has none. *before* is the mesh's eyes alone, *now* what `gaze_worker.rs` makes of eyes and head.

**28 Dec 2026, 15 people** (`gaze::SOFT_FROM` 0.5):

| | looks into the camera: before, now | elsewhere: before, now |
|---|---:|---:|
| sharp, dark, against the light | 65, 65 of 73 | 47, 46 of 47 |
| soft or in motion, 24 and 16 px | 48, 85 of 119 | 75, 66 of 77 |
| soft or in motion, 10 px | 8, 33 of 54 | 34, 25 of 36 |

Few people, sharp photos made soft by a filter: it shows which way the reader errs, and not how often the lamp's own pictures are soft. That stands in the eyes'
journal, "pictures too soft for the irises"."""
import json
import pathlib
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parents[1] / "see-count"))
import pictures  # noqa: E402

LOOKING, SOFT_FROM = 16, 0.5       # gaze.rs
WORSE = {"sharp": "", "soft 2 px": "gblur=2", "soft 4": "gblur=4", "soft 6": "gblur=6", "soft 9": "gblur=9", "motion 6 px": "dblur=angle=0:radius=6",
         "motion 12": "dblur=angle=0:radius=12", "motion 20": "dblur=angle=0:radius=20", "motion 12 up": "dblur=angle=90:radius=12",
         "dark": "eq=brightness=-0.35:contrast=0.5,noise=alls=12:allf=t", "darker": "eq=brightness=-0.42:contrast=0.3,noise=alls=16:allf=t",
         "against the light": "eq=gamma=0.35"}
LIGHT, SIZES = ("sharp", "dark", "darker", "against the light"), (24, 16, 10)


def frame(photo, out, scale, worse):
    wide, high = round(1280 * scale), round(960 * scale)
    fit = f"scale={wide}:{high}:force_original_aspect_ratio=decrease"
    cut = ":flags=area" if scale <= 1 else ":flags=bicubic,crop='min(iw,1280)':'min(ih,960)'"
    filters = ",".join(one for one in (f"{fit}{cut}", "pad=1280:960:(ow-iw)/2:(oh-ih)/2:gray", worse) if one)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(photo), "-frames:v", "1", "-vf", filters, "-pix_fmt", "yuvj422p", "-q:v", "4", str(out)], check=True)


def read(folder, jobs, replay, models):
    """{job's name: what the replay says of it}; far apart in time, so that no two have a vote together."""
    (folder / "frames").mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(lambda job: frame(job[1], folder / "frames" / f"{job[0]}.jpg", *job[2:]), jobs))
    looks = [{"frame": f"{job[0]}.jpg", "at_us": n * 10_000_000, "at_unix_ms": n} for n, job in enumerate(jobs, 1)]
    (folder / "looks.jsonl").write_text("".join(json.dumps(look) + "\n" for look in looks))
    subprocess.run([replay, "--recording", str(folder), "--models", models, "--out", str(folder / "out.jsonl"), "--threads", "6", "--least", "1"],
                   check=True, stdout=subprocess.DEVNULL)
    return dict(zip([job[0] for job in jobs], map(json.loads, (folder / "out.jsonl").read_text().splitlines())))


def main(replay, models, folder):
    folder = pathlib.Path(folder)
    (folder / "ph").mkdir(parents=True, exist_ok=True)
    photos = []
    for n, photo in enumerate(json.loads((HERE / "turned.json").read_text())["photos"]):
        named = folder / f"{n:02d}-{photo['kind']}.jpg"
        try:
            if not named.exists():
                named.write_bytes(pictures.fetched(photo, folder / "ph").read_bytes())
            photos.append(named)
        except (ValueError, OSError) as why:
            print(f"left out: photo {n}, {why}")
    base = read(folder / "base", [(photo.stem, photo, 1.0, "") for photo in photos], replay, models)
    jobs = [(f"{photo.stem}@{size}@{n}", photo, size / base[photo.stem]["eyes_px"], worse) for photo in photos if (base[photo.stem]["eyes_px"] or 0) >= 6
            for size in SIZES for n, worse in enumerate(WORSE.values())]
    got = []
    for name, look in read(folder / "worse", jobs, replay, models).items():
        if look["head_iris_deg"] is None:
            continue
        who, size, n = name.rsplit("@", 2)
        eyes, soft = look["head_iris_deg"] <= LOOKING, look["iris_blur"] is None or look["iris_blur"] > SOFT_FROM
        got.append(("turn" in who, int(size), list(WORSE)[int(n)], eyes, eyes or soft and look["head_deg"] <= LOOKING))
    print("\n| | looks into the camera: before, now | elsewhere: before, now |\n|---|---:|---:|")
    for name, those in ((("sharp, dark, against the light"), [one for one in got if one[2] in LIGHT]),
                        ("soft or in motion, 24 and 16 px", [one for one in got if one[2] not in LIGHT and one[1] > 10]),
                        ("soft or in motion, 10 px", [one for one in got if one[2] not in LIGHT and one[1] == 10])):
        camera, elsewhere = [one for one in those if one[0]], [one for one in those if not one[0]]
        print(f"| {name} | {sum(one[3] for one in camera)}, {sum(one[4] for one in camera)} of {len(camera)} "
              f"| {sum(not one[3] for one in elsewhere)}, {sum(not one[4] for one in elsewhere)} of {len(elsewhere)} |")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
