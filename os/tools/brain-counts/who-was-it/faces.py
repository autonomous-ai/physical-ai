#!/usr/bin/env python3
"""The face's half of "who was it": for each question of asked.tsv how alike the asked one's face is to each of the four at that table, who were introduced by the seconds of introduced.tsv.

    uv run --no-project --with opencv-python-headless python -B faces.py FILMS MODELS [--twelve]        writes faces.tsv beside it, or with --twelve faces-twelve.tsv for the seconds of twelve.tsv: numbers alone
    python3 -I faces.py --test

`twelve.tsv` is Hear 2's (`hear-2/who-was-it`, 455c2b82b4): the twelve asked about by other sentences, with how near their voices are. The same seconds are looked at here, so that both halves say something of the same moment.

FILMS has the corpus' own close films, `ES2011a.Closeup1.avi` and so on (AMI Meeting Corpus, CC BY 4.0), MODELS the lamp's own two: `face_detection_yunet_2023mar.onnx` and `face_recognition_sface_2021dec.onnx`, by their checksums.

As the lamp does it (`pai-eyes`, who.rs): the face upright by its five marks, its print, five prints kept of each at most, and how alike two are is their cosine, of the kept ones the nearest. Five pictures a second are looked at; the face is the largest one that YuNet is sure of by 0.8.
Who sits there is the face that is there most: of the faces seen while somebody is introduced only those alike to the one with the most others like it (SAME, the lamp's own measure) are kept, as somebody else may walk past that camera or they may stand at the board. *Written before any number was there, by looking at the seats.*
The five kept are spread over the seconds somebody was introduced with. Over a question's pictures the mean is taken. **No print is written anywhere,** they live as long as this program runs."""
import hashlib, pathlib, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
SURE, A_SECOND, KEPT, WIDTH, SAME = .8, 5, 5, 352, .363
MODELS = {"face_detection_yunet_2023mar.onnx": "8f2383e4dd3cfbb4553e", "face_recognition_sface_2021dec.onnx": "0ba9fbfa01b5270c9662"}


def rows(name):
    head, *lines = [line.split("\t") for line in (HERE / name).read_text(encoding="utf-8").splitlines() if not line.startswith("#")]
    return [dict(zip(head, line)) for line in lines]


def spread(of, many):
    """So many of them, evenly."""
    return of if len(of) <= many else [of[round(n * (len(of) - 1) / (many - 1))] for n in range(many)]


def most_there(of):
    """Of these prints those of the one who is seen most."""
    near = [[one for one in of if float(one @ other) >= SAME] for other in of]
    return max(near, key=len, default=[])


class Eyes:
    def __init__(self, films, models):
        import cv2
        self.cv2, self.films, self.open = cv2, films, {}
        for name, begins in MODELS.items():
            if not hashlib.sha256((models / name).read_bytes()).hexdigest().startswith(begins):
                sys.exit(f"faces: {name} isn't the lamp's")
        finder, print_ = MODELS
        self.finder = cv2.FaceDetectorYN.create(str(models / finder), "", (WIDTH, 288), SURE)
        self.printer = cv2.FaceRecognizerSF.create(str(models / print_), "")

    def prints(self, meeting, camera, begins, ends):
        """The print of the largest face in each picture of these seconds that has one, and how many were looked at."""
        import numpy
        name = f"{meeting}.{camera}.avi"
        if name not in self.open:
            self.open[name] = self.cv2.VideoCapture(str(self.films / name))
            if not self.open[name].isOpened():
                sys.exit(f"faces: {name} isn't there")
        film, out = self.open[name], []
        many = max(round((ends - begins) * A_SECOND), 2)
        for n in range(many):
            film.set(self.cv2.CAP_PROP_POS_MSEC, (begins + (ends - begins) * (n + .5) / many) * 1000)
            there, picture = film.read()
            if not there:
                continue
            self.finder.setInputSize((picture.shape[1], picture.shape[0]))
            _, faces = self.finder.detect(picture)
            if faces is None:
                continue
            face = max(faces, key=lambda one: one[2] * one[3])
            print_ = self.printer.feature(self.printer.alignCrop(picture, face)).flatten()
            out.append(print_ / numpy.linalg.norm(print_))
        return out, many


def alike(asked, kept):
    """The mean over the asked pictures of the nearest kept print. None without either."""
    if not asked or not kept:
        return None
    return sum(max(float(one @ two) for two in kept) for one in asked) / len(asked)


def main(films, models, *more):
    eyes, known = Eyes(films, models), {}
    for row in rows("introduced.tsv"):
        of = known.setdefault((row["group"], row["person"]), {"10": [], "60": []})
        begins, ends, before = float(row["begins"]), float(row["ends"]), float(row["seconds_before"])
        if ends <= begins:  # the 60 s were used up
            continue
        if before < 10:
            of["10"] += eyes.prints(row["meeting"], row["camera"], begins, min(ends, begins + 10 - before))[0]
        of["60"] += eyes.prints(row["meeting"], row["camera"], begins, ends)[0]
    for of in known.values():
        for long in of:
            of[long] = spread(most_there(of[long]), KEPT)
    if "--twelve" in more:
        look_at(eyes, known, the_twelve(), "faces-twelve.tsv")
    else:
        look_at(eyes, known, rows("asked.tsv"), "faces.tsv")
    print(len(known), "introduced;", sum(len(of["60"]) < KEPT for of in known.values()), "with fewer than five prints")


def the_twelve():
    """Hear 2's questions in the form of asked.tsv, each once: by its seconds, its table and who it was."""
    camera, out = {(row["person"], row["meeting"]): row["camera"] for row in rows("cameras.tsv")}, {}
    for row in rows("twelve.tsv"):
        name = f"{row['group']} {row['asked_in']} {row['from_s']} {row['who']}"
        out[name] = {"question": name, "table": row["group"], "meeting": row["asked_in"], "camera": camera[row["who"], row["asked_in"]], "begins": row["from_s"], "ends": row["to_s"]}
    return list(out.values())


def look_at(eyes, known, asked, name):
    out, looks = [], []
    for row in asked:
        seen, looked = eyes.prints(row["meeting"], row["camera"], float(row["begins"]), float(row["ends"]))
        for long in ("10", "60"):
            table = sorted((person, alike(seen, of[long])) for (group, person), of in known.items() if group == row["table"])
            looks += [[row["question"], long, n] + [f"{max((float(one @ kept) for kept in known[row['table'], person][long]), default=-1):.3f}" for person, _ in table] for n, one in enumerate(seen)]
            out.append([row["question"], long, len(seen), looked] + [cell for person, near in table for cell in (person, "" if near is None else f"{near:.4f}")])
    head = ["question", "introduced", "faces", "pictures"] + [cell for n in "1234" for cell in (f"person{n}", f"near{n}")]
    (HERE / name).write_text("# how alike, a cosine; written by faces.py\n" + "\n".join("\t".join(map(str, row)) for row in [head, *out]) + "\n", encoding="utf-8")
    (HERE / name.replace("faces", "looks")).write_text("# the same picture by picture: of each of the four, in the order of the names, the nearest kept print; written by faces.py\nquestion\tintroduced\tpicture\tnear1\tnear2\tnear3\tnear4\n" + "".join("\t".join(map(str, row)) + "\n" for row in looks), encoding="utf-8")
    print(name, len(out) // 2, "questions,", sum(row[2] == 0 for row in out) // 2, "without a face")


def test():
    class One(list):
        def __matmul__(self, other):
            return sum(a * b for a, b in zip(self, other))
    a, b, c = One([1, 0]), One([0, 1]), One([.6, .8])
    assert alike([a, c], [a, b]) == (1 + .8) / 2 and alike([], [a]) is None and alike([a], []) is None
    assert most_there([a, b, c, c]) in ([a, b, c, c], [a, c, c]) and len(most_there([a, a, b])) == 2 and most_there([]) == []
    assert spread(list(range(11)), 5) == [0, 2, 5, 8, 10] and spread([1, 2], 5) == [1, 2]
    assert len(the_twelve()) == 180 and all(float(row["begins"]) < float(row["ends"]) for row in the_twelve())
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*map(pathlib.Path, sys.argv[1:3]), *sys.argv[3:]) if len(sys.argv) in (3, 4) else sys.exit(__doc__)
