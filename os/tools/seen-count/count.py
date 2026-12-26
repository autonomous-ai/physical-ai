#!/usr/bin/env python3
"""What pai-seen would have seen in a hundred short clips: docs in README.md.

    count.py SERVICE OUT.jsonl [--clips clips.json] [--part N/M] [--folder DIR]
    count.py --table OUT.jsonl...

SERVICE is the perception service's `src` folder: its own session, person detector and UniFormerV2 answer each frame."""
import argparse, asyncio, collections, hashlib, json, math, pathlib, re, sys, urllib.parse, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
WIRE = HERE.parents[1] / "crates/seen/src/wire.rs"
# pai-seen's own numbers: activity::FRAMES, activity::SPACING_US, sitting::{SURE, RUN, LAST}, the config of burst.rs.
FRAMES, SPACING_S, SURE, RUN, LAST = 8, 1.2, 0.5, 2, 4
THRESHOLD, LEAST_AREA = 0.3, 0.25
LOOK = (320, 240)
# The first pictures of a clip are often still the shot before it.
CUT_IN = 4
KINDS = {"drink": "drinking", "eat": "eating", "break": "stretching", "celebrate": "celebrating", "tired": "yawning"}
PRODUCT = ("drinking", "eating")


def labels(source):
    """pai-seen's own list of labels, and the kind of each, from its source."""
    listed = re.search(r"pub const WHITELIST: \[&str; \d+\] = \[(.*?)\];", source, re.S)[1]
    body = re.search(r"pub fn group\(label: &str\).*?\n}", source, re.S)[0]
    groups = {}
    for arm, kind in re.findall(r'((?:"[^"]+"\s*\|?\s*)+)=> "(\w+)"', body):
        groups.update(dict.fromkeys(re.findall(r'"([^"]+)"', arm), kind))
    return re.findall(r'"([^"]+)"', listed), groups


def counted(answers, wanted):
    """sitting.rs `counted`: one answer sure of it, or two of the last four with it at all."""
    best = [max((conf for label, conf in answer if wanted(label)), default=None) for answer in answers]
    most = max((conf for conf in best if conf is not None), default=None)
    if most is None:
        return None
    run = sum(conf is not None for conf in best[-LAST:])
    return most if most >= SURE or run >= RUN else None


def read(answers, groups):
    """The kinds one burst counts, each with its surest."""
    seen = {kind: counted(answers, lambda label, group=group: groups.get(label) == group) for group, kind in KINDS.items()}
    return {kind: round(conf, 3) for kind, conf in seen.items() if conf is not None}


def moments(frames, fps, how):
    """Which picture of the clip each of a burst's frames is. `lamp`: 1.2 s apart, the act in the middle of the burst and the
    person still before and after it. `whole`: spread over the clip, as if the act went on for the whole burst. `dense`: the lamp's
    same ten seconds with three times the pictures, 0.4 s apart: no lamp's yet. `goes-on`: 1.2 s apart, and the act goes on through
    all of them, as at a meal: the clip forth and back."""
    first, last = min(CUT_IN, frames - 1), frames - 1
    if how == "goes-on":
        def there_and_back(step):
            step %= max(2 * (last - first), 1)
            return first + min(step, 2 * (last - first) - step)
        return [there_and_back(round(i * SPACING_S * fps)) for i in range(FRAMES)]
    many, apart = (FRAMES * 3, SPACING_S / 3) if how == "dense" else (FRAMES, SPACING_S)
    if how == "whole":
        return [round(first + (last - first) * i / (FRAMES - 1)) for i in range(FRAMES)]
    middle = (first + last) / 2
    at = [middle + (i - (many - 1) / 2) * apart * fps for i in range(many)]
    return [min(max(round(one), first), last) for one in at]


def window(width, height, person):
    """The 4:3 part of a wide picture with the person in its middle, as the lamp's head turns to a face: x and width."""
    wide = min(width, round(height * LOOK[0] / LOOK[1]))
    middle = width / 2 if person is None else (person[0] + person[2]) / 2
    return min(max(round(middle - wide / 2), 0), width - wide), wide


def rate(right, of):
    """Wilson's 95 % bounds, in percent."""
    if not of:
        return "-"
    p, z = right / of, 1.96
    middle, half = p + z * z / 2 / of, z * math.sqrt(p * (1 - p) / of + z * z / 4 / of / of)
    return f"{100 * (middle - half) / (1 + z * z / of):.0f} to {100 * (middle + half) / (1 + z * z / of):.0f} %"


def summed(rows, groups):
    """The same rows, had each kind the sum of its labels' probabilities: the labels exclude each other, so that sum is how sure
    the model is of the kind. The service tells each label at 0.3 or more by itself, and nothing of the others."""
    def one(row):
        answers = []
        for labels in row["every"]:
            kinds = collections.Counter()
            for label, conf in labels.items():
                kinds[groups.get(label)] += conf
            answers.append([(kind, conf) for kind, conf in kinds.items() if conf > THRESHOLD])
        return dict(row, how=row["how"] + ", summed", seen=read(answers, {kind: kind for kind in KINDS}))
    return [one(row) for row in rows if "every" in row]


def table(rows):
    out = ["| frames | what they do | clips | named right | nothing named | something else named as well or instead | 95 % |", "|---|---|---:|---:|---:|---:|---|"]
    for how in sorted({row["how"] for row in rows}):
        for does in dict.fromkeys(row["does"] for row in rows):
            these = [row for row in rows if row["how"] == how and row["does"] == does]
            none = sum(not row["seen"] for row in these)
            right = none if does == "nothing" else sum(does in row["seen"] for row in these)
            other = sum(bool(set(row["seen"]) - {does}) for row in these)
            out.append(f"| {how} | {does} | {len(these)} | {right} | {none} | {other} | {rate(right, len(these))} |")
    return "\n".join(out)


def clip(row, dataset, revision, folder):
    path = folder / f"{row['id']}.avi"
    if not path.exists():
        url = f"https://huggingface.co/datasets/{dataset}/resolve/{revision}/{urllib.parse.quote(row['path'])}"
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "seen-count/1.0"}), timeout=60) as got:
            path.write_bytes(got.read())
    found = hashlib.sha256(path.read_bytes()).hexdigest()
    if found != row["sha256"]:
        raise SystemExit(f"{row['id']}: not the clip that was looked at ({found})")
    return path


async def run(args):
    sys.path.insert(0, str(args.service))
    import cv2
    from core.enums import HumanActionRecognizerEnum, PersonDetectorEnum
    from core.perception.action import session as sessions
    from core.perception.action.perception import ActionPerception
    from core.perception.action.utils import ActionRecognizerFactory
    from core.perception.person.utils import PersonDetectorFactory

    # The service takes a frame a second by its own clock: that clock goes on by the lamp's spacing.
    class Clock:
        now = 1_000.0

        def time(self):
            return self.now

    sessions.time = clock = Clock()
    listed = json.loads(args.clips.read_text())
    wanted, groups = labels(WIRE.read_text())
    service = ActionPerception(
        ActionRecognizerFactory(HumanActionRecognizerEnum.UNIFORMERV2),
        PersonDetectorFactory(PersonDetectorEnum.YOLO, "yolo12x.pt", threshold=0.4, bbox_expand_scale=2.0),
    )
    await service.start()
    args.folder.mkdir(parents=True, exist_ok=True)
    part, of = map(int, args.part.split("/"))
    recogniser, raw, every = service._action_recognizer, [], []
    names = recogniser.class_names
    plain = recogniser._postprocess_probs

    def kept(probs):
        probs = plain(probs)
        raw.append([(names[i], round(float(probs[0][i]), 3)) for i in probs[0].argsort()[::-1][:3]])
        every.append({name: round(float(prob), 3) for name, prob in zip(names, probs[0]) if name in wanted and prob >= 0.005})
        return probs

    recogniser._postprocess_probs = kept
    people = service._person_detector._model if hasattr(service._person_detector, "_model") else None
    with open(args.out, "w") as out:
        for row in [row for row in listed["clips"] if row["does"] in args.does][part - 1 :: of]:
            video = cv2.VideoCapture(str(clip(row, listed["dataset"], listed["revision"], args.folder)))
            fps, frames = video.get(cv2.CAP_PROP_FPS) or 30.0, []
            while (got := video.read())[0]:
                frames.append(got[1])
            height, width = frames[0].shape[:2]
            person = None
            if people is not None:
                boxes = people(frames[len(frames) // 2], classes=[0], verbose=False)[0].boxes.xyxy.tolist()
                person = max(boxes, key=lambda box: (box[2] - box[0]) * (box[3] - box[1]), default=None)
            x, wide = window(width, height, person)
            for how in args.how:
                session = await service.create_session()
                await session.start()
                session.update_config(whitelist=wanted, threshold=THRESHOLD, person_detection_enabled=True, person_min_area_ratio=LEAST_AREA,
                                      frame_interval=0.1 if how == "dense" else 1.0)
                answers, raw[:], every[:] = [], [], []
                for at in moments(len(frames), fps, how):
                    look = cv2.resize(frames[at][:, x : x + wide], LOOK, interpolation=cv2.INTER_AREA)
                    look = cv2.imdecode(cv2.imencode(".jpg", look, [cv2.IMWRITE_JPEG_QUALITY, 80])[1], cv2.IMREAD_COLOR)
                    clock.now += SPACING_S / 3 if how == "dense" else SPACING_S
                    answer = await session.update(look)
                    answers.append([(one.class_name, round(one.conf, 3)) for one in (answer.actions if answer else [])])
                await session.stop()
                said = dict(id=row["id"], does=row["does"], how=how, seen=read(answers, groups), answers=answers, person=person is not None,
                            pictured=len(raw), top=raw[-1] if raw else [], every=list(every), seconds=round(len(frames) / fps, 1))
                out.write(json.dumps(said) + "\n")
                out.flush()
                print(said["id"], how, said["seen"] or "nothing", "| surest at the end:", said["top"][:2], flush=True)
    await service.stop()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--table", nargs="+", type=pathlib.Path)
    parser.add_argument("service", nargs="?", type=pathlib.Path)
    parser.add_argument("out", nargs="?", type=pathlib.Path)
    parser.add_argument("--clips", type=pathlib.Path, default=HERE / "clips.json")
    parser.add_argument("--part", default="1/1")
    parser.add_argument("--how", nargs="+", choices=("lamp", "whole", "dense", "goes-on"), default=["lamp", "whole"])
    parser.add_argument("--does", nargs="+", default=["drinking", "eating", "celebrating", "nothing"])
    parser.add_argument("--folder", type=pathlib.Path, default=pathlib.Path("clips"), help="the clips are kept here, out of the repo: people are in them")
    args = parser.parse_args()
    if args.table:
        rows = [json.loads(line) for path in args.table for line in path.read_text().splitlines()]
        print(table(rows + summed(rows, labels(WIRE.read_text())[1])))
    elif args.service and args.out:
        asyncio.run(run(args))
    else:
        parser.error("SERVICE and OUT, or --table")


if __name__ == "__main__":
    main()
