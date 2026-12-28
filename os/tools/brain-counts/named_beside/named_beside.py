#!/usr/bin/env python3
"""Everyday sounds played beside a lamp, recorded at both its microphones: is each named right, by the base alone, the head alone, and by both?

    python3 -B -I named_beside.py NAMES_BY_BOTH MODEL.onnx KEY FOLDER...

NAMES_BY_BOTH: `cargo build --release -p pai-ears --example names_by_both`. MODEL: CED small (`crates/ears/src/both.rs` has its sum). KEY: `number kind` a line, what
was played. FOLDER: mic1_audio and mic2_audio as `pai-bus record` writes them, and played.csv with n, begin_unix_s, end_unix_s of each sound. Prints numbers and
the names of kinds; the sound is laid in a folder of its own that goes at the end.

A sound gets several pieces of two seconds, one each second. Its name is the likeliest of all first names in them that is of a kind we play. That is "right", "wrong", or "no
name" where none is. In the pauses between the sounds nobody plays anything: a name there is one for nothing.

The bars, written before any play: right 15 of 17, or 9 of 10 of as many as were played · wrong at most 1 in 10 · a name for nothing in at most 1 of 100 pieces."""
import base64, csv, gzip, json, os, re, subprocess, sys, tempfile

KINDS = {"alarm": "Alarm|Telephone|Ringtone|Buzzer|Smoke detector|Beep|Siren|clock", "door": "Door|Slam", "laughter": "augh|Giggle|Chuckle|Snicker", "keys": "Keys jangling",
         "knock": "Knock", "music": "usic|Guitar|Piano|instrument|Drum", "typing": "Typing|keyboard|Typewriter", "cups": "Dishes|Cutlery|Chink|Glass", "cough": "Cough|Throat",
         "dog": "Dog|Bark|Bow-wow|Yip|Howl|Growling|Whimper"}
ANY = re.compile("|".join(KINDS.values()))
RATE = 16_000


def sound(folder, name, since_us, raw):
    """The microphone from `since_us` on, quiet where some is missing. Without `since_us`: when its first block came."""
    path = next(path for path in (f"{folder}/{name}.jsonl", f"{folder}/{name}.jsonl.gz") if os.path.exists(path))
    laid = 0
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
        for line in lines:
            one = json.loads(line)
            if "header" not in one:
                continue
            at_ms = one["header"]["at_unix_ms"]
            if raw is None:
                return at_ms
            _, _, pcm = base64.b64decode(one["payload_b64"]).partition(b"\n")
            due = round((at_ms - since_us) * RATE / 1000)
            if due < 0:
                continue
            # A block told a little late is no hole.
            if due - laid > RATE // 10:
                raw.write(bytes(2 * (due - laid)))
                laid = due
            raw.write(pcm)
            laid += len(pcm) // 2


def pieces(tool, model, *raws):
    out = subprocess.run([tool, model, *raws], check=True, capture_output=True, text=True).stdout
    for line in out.splitlines():
        at, name, sure, *_ = line.split("\t")
        yield float(at), name, float(sure)


def judge(played, key, found):
    """Of each sound (number, right / wrong / no name, the name), and how many pieces lie in the pauses, and how many of those have a name."""
    found, told, inside = list(found), [], set()
    for number, begins, ends in played:
        its = [(at, name, sure) for at, name, sure in found if at + 2 > begins + 0.3 and at < ends - 0.3]
        inside |= {at for at, _, _ in found if at + 2 > begins - 0.5 and at < ends + 1}
        names = [(sure, name) for _, name, sure in its if ANY.search(name)]
        best = max(names)[1] if names else None
        told.append((number, "no name" if best is None else "right" if re.search(KINDS[key[number]], best) else "wrong", best))
    pauses = [name for at, name, _ in found if at not in inside]
    return told, len(pauses), sum(bool(ANY.search(name)) for name in pauses)


def main(tool, model, key, *folders):
    key = dict(line.split()[:2] for line in open(key) if line.strip())
    for folder in folders:
        begins = max(sound(folder, name, None, None) for name in ("mic1_audio", "mic2_audio"))
        played = [(row["n"], float(row["begin_unix_s"]) - begins / 1000, float(row["end_unix_s"]) - begins / 1000) for row in csv.DictReader(open(f"{folder}/played.csv")) if row["n"] in key]
        with tempfile.TemporaryDirectory() as room:
            raws = []
            for name in ("mic1_audio", "mic2_audio"):
                raws.append(f"{room}/{name}")
                with open(raws[-1], "wb") as raw:
                    sound(folder, name, begins, raw)
            print(f"\n{os.path.basename(folder.rstrip('/'))}: {len(played)} sounds\n\n| by | right | wrong | no name | a name for nothing |\n|---|---:|---:|---:|---:|")
            for way, given in (("the base", raws[:1]), ("the head", raws[1:]), ("both", raws)):
                told, pauses, nothing = judge(played, key, pieces(tool, model, *given))
                of = lambda how: sum(one[1] == how for one in told)
                print(f"| {way} | {of('right')} | {of('wrong')} | {of('no name')} | {nothing} of {pauses} pieces |")
            print("\nby both: " + " · ".join(f"{number} {key[number]}: {how}" + (f" ({name})" if name else "") for number, how, name in told))


def trying():
    key = {"1": "knock", "2": "dog", "3": "cough"}
    played = [("1", 3.0, 5.0), ("2", 10.0, 12.0), ("3", 20.0, 22.0)]
    found = [(float(at), "Vehicle", 0.1) for at in range(30)]
    found[3], found[10], found[27] = (3.0, "Knock", 0.4), (10.0, "Cough", 0.3), (27.0, "Dog", 0.1)
    told, pauses, nothing = judge(played, key, found)
    assert [one[1] for one in told] == ["right", "wrong", "no name"] and nothing == 1 and 10 < pauses < 24, (told, pauses, nothing)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--try"]:
        trying()
    elif len(sys.argv) < 5:
        sys.exit(__doc__)
    else:
        main(*sys.argv[1:])
