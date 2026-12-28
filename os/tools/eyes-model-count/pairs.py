"""Count public Light-ASD on pairs from EasyCom. No lamp weights or media output."""

import argparse
import hashlib
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

RECORDINGS = (
    "Session_2/02-00-311",
    "Session_3/02-00-318",
    "Session_6/02-00-327",
    "Session_12/01-00-273",
)


def windows(boxes, speech):
    """Non-overlapping seconds entirely inside a single annotated utterance."""
    start = 1  # EasyCom face boxes are one-based
    while start + 19 <= len(boxes):
        end = start + 19
        faces = boxes[start]
        active = [
            line for line in speech if line["Start_Frame"] <= end and line["End_Frame"] >= start
        ]
        if (
            len(faces) == 2
            and all(boxes[i].keys() == faces.keys() for i in range(start, end + 1))
            and len({line["Participant_ID"] for line in active}) == 1
            and any(
                line["Start_Frame"] <= start
                and end <= line["End_Frame"]
                and any(not word.startswith("[") for word in line["Transcription"].split())
                for line in active
            )
        ):
            pair = sorted(faces, key=lambda k: faces[k]["x1"])
            speaker = active[0]["Participant_ID"]
            truth = pair.index(speaker) if speaker in pair else None
            yield start, pair, truth
            start = end + 1
        else:
            start += 1


def load_model(repo):
    import torch

    sys.path.insert(0, str(repo))
    from model.Model import ASD_Model

    checkpoint = repo / "weight/pretrain_AVA_CVPR.model"
    expected = "d44bc3ea7baa8e0946fa3921311714a630ed8b90a1928fab0dbe30d918909317"
    if hashlib.sha256(checkpoint.read_bytes()).hexdigest() != expected:
        raise ValueError("unexpected public Light-ASD weights")
    weights = torch.load(checkpoint, map_location="cpu", weights_only=True)
    model = ASD_Model()
    head = torch.nn.Linear(128, 2)
    for part, prefix in ((model, "model."), (head, "lossAV.FC.")):
        part.load_state_dict(
            {k[len(prefix) :]: v for k, v in weights.items() if k.startswith(prefix)}
        )
        part.eval()
    return model, head


def track(boxes, start, person):
    """20 Hz to 25 Hz, with the model's 13-frame median filter on box centres."""
    import numpy as np
    from scipy.ndimage import median_filter

    centres = []
    for i in range(-6, 31):
        frame = start + (i * 20 + 10) // 25
        box = boxes.get(frame, {}).get(person) or boxes[min(max(frame, start), start + 19)][person]
        w, h = box["x2"] - box["x1"], box["y2"] - box["y1"]
        centres.append((box["x1"] + w / 2, box["y1"] + h / 2, max(w, h) / 2))
    return median_filter(np.array(centres), size=(13, 1))[6:-6]


def crop(gray, centre):
    import cv2

    x, y, half = centre
    left, right = int(x - 1.4 * half), int(x + 1.4 * half)
    top, bottom = int(y - half), int(y + 1.8 * half)
    h, w = gray.shape
    region = cv2.copyMakeBorder(
        gray[max(0, top) : bottom, max(0, left) : right],
        max(0, -top),
        max(0, bottom - h),
        max(0, -left),
        max(0, right - w),
        cv2.BORDER_CONSTANT,
        value=110,
    )
    return cv2.resize(region, (224, 224))[56:168, 56:168]


def count(root, recording, model, head, peak=False, close=False):
    import cv2
    import numpy as np
    import python_speech_features
    import torch

    def data(kind):
        return json.loads((root / kind / (recording + ".json")).read_text())

    boxes = {
        r["Frame_Number"]: {b["Participant_ID"]: b for b in r["Participants"]}
        for r in data("Face_Bounding_Boxes")
    }
    speech = data("Speech_Transcriptions")
    source = root / "Video_Compressed" / (recording + ".mp4")

    def mono(path, fmt):
        audio = subprocess.check_output(
            [
                "ffmpeg",
                "-v",
                "error",
                "-i",
                str(path),
                "-vn",
                "-ar",
                "16000",
                "-ac",
                "1",
                "-f",
                fmt,
                "-",
            ]
        )
        return np.frombuffer(audio, dtype="<i2" if fmt == "s16le" else "<f4")

    if close:
        # All available mics, summed before choosing windows. No speaker hints.
        paths = sorted((root / "Close_Microphone_Audio").glob(recording + "_*.wav"))
        if len(paths) != (3 if recording == RECORDINGS[0] else 2):
            raise ValueError("missing close microphones")
        tracks = [mono(path, "f32le") for path in paths]
        length = min(map(len, tracks))
        raw = np.sum([track[:length] for track in tracks], axis=0, dtype=float)
    else:
        raw = mono(source, "s16le")
    if peak or close:
        # Offline diagnostic only. One gain for the whole file, common to both faces.
        raw = raw.astype(float)
        raw *= 32767 / max(1, np.abs(raw).max())
    sound = python_speech_features.mfcc(raw, 16000)
    cap = cv2.VideoCapture(str(source))
    if (
        not cap.isOpened()
        or cap.get(cv2.CAP_PROP_FPS) != 20
        or cap.get(cv2.CAP_PROP_FRAME_WIDTH) != 2123
    ):
        raise ValueError(source)
    frame = 0
    counts = Counter()
    for start, pair, truth in windows(boxes, speech):
        if close and truth is None:
            continue  # No close microphone for the camera wearer.
        if (peak or close) and truth is not None and counts[truth] >= 5:
            continue
        centres = [track(boxes, start, person) for person in pair]
        faces = [[], []]
        for i in range(25):
            wanted = start + (i * 20 + 10) // 25
            if wanted != frame:
                while frame < wanted:
                    if not cap.grab():
                        raise ValueError((source, frame))
                    frame += 1
                ok, image = cap.retrieve()
                if not ok:
                    raise ValueError((source, frame))
                # EasyCom face boxes are in full video coordinates including the left banner.
                gray = cv2.cvtColor(image, cv2.COLOR_BGR2GRAY)
            for j in range(2):
                faces[j].append(crop(gray, centres[j][i]))
        at = (start - 1) * 5
        features = torch.tensor(sound[at : at + 100], dtype=torch.float32).repeat(2, 1, 1)
        if features.shape != (2, 100, 13):
            raise ValueError((source, start, "audio length"))
        with torch.inference_mode():
            av, _ = model(features, torch.tensor(np.array(faces), dtype=torch.float32))
            score = head(av)[:, 1].reshape(2, 25)
        counts[truth] += 1
        yield {
            "recording": recording,
            "first_frame": start,
            "truth": truth,
            "primary": truth is not None and counts[truth] <= 5,
            "mean": score.mean(1).tolist(),
            "positives": (score > 0).sum(1).tolist(),
        }
    cap.release()


def report(rows):
    for label, cases in [
        ("balanced", [r for r in rows if r["primary"]]),
        ("all visible", [r for r in rows if r["truth"] is not None]),
        ("off camera", [r for r in rows if r["truth"] is None]),
    ]:
        if not cases:
            continue
        counts = Counter(exact=0, both=0, neither=0, wrong=0)
        for r in cases:
            picks = [i for i, v in enumerate(r["positives"]) if v >= 13]
            truth = r["truth"]
            if truth is not None:
                counts["rank"] += r["mean"][truth] > r["mean"][1 - truth]
            if picks == ([] if truth is None else [truth]):
                counts["exact"] += 1
            else:
                counts["both" if len(picks) == 2 else "wrong" if picks else "neither"] += 1
        print(label, len(cases), dict(counts))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("main", type=Path)
    ap.add_argument("light_asd", type=Path)
    ap.add_argument("output", type=Path)
    variant = ap.add_mutually_exclusive_group()
    variant.add_argument(
        "--close",
        action="store_true",
        help="use a peak-normalized sum of all close microphones on the 40 pairs",
    )
    variant.add_argument(
        "--peak",
        action="store_true",
        help="peak-normalize each recording and run the balanced and unseen sets only",
    )
    args = ap.parse_args()
    import torch

    torch.set_num_threads(1 if args.peak or args.close else 2)
    net, fc = load_model(args.light_asd)
    results = []
    with args.output.open("x") as out:
        for movie in RECORDINGS:
            for result in count(args.main, movie, net, fc, args.peak, args.close):
                print(json.dumps(result), file=out, flush=True)
                results.append(result)
    for movie in RECORDINGS:
        primary = Counter(r["truth"] for r in results if r["recording"] == movie and r["primary"])
        if primary != {0: 5, 1: 5}:
            raise ValueError((movie, "balanced count incomplete", primary))
    report(results)
