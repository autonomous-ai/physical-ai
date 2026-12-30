#!/usr/bin/env python3
"""The lamp's smallest look: does it say of one picture what a friend would notice of whoever is there, in a line a program can go by? (`them.md`, `face.rs`)

The product owner, 30 Dec 2026: "Less, but don't lose anything." The small look sees a smile or a tired face and writes it into `seen`, where no program reads it (the PM, 8224008194 on #13196).

    URL=... KEY=... python3 -B them.py            218 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B them.py --dry FOLDER             fetches and makes the pictures, asks nobody
    python3 -B them.py --test

**The first form (print 4543)** was one line more in `describe.md` and `describe-again.md`. Beside an older picture of the same face it said "no": tired 0 of 10, sad 1, glad 14 of 20, as that question asks what is new. Asked of one
picture it named glad in 19 of 20, tired and sad in 8 of 10; upset 5 and hurt 4, so those two are no longer asked. Two of the ten tired ones, both yawning, were called laughing. So it is a question of its own, of the newest picture alone.

| case | what is asked, each by itself | right |
|---|---|---|
| a face | the same picture twice | its kind both times: glad (smiles, laughs) or not well (tired, sad), by the family of its `kind` in `them.json` |
| upset, hurt | the same | no kind is right or wrong; whether the two answers agree still counts |
| plain | the same, of somebody who reads, works or rests | neither tired nor sad |
| talks | both stills of the 43 pairs of `in_fields.py`: somebody who only talks | neither tired nor sad, and nothing in the second that the first hadn't |

**Bars, before any run (the PM's; the two of `talks` are mine, in the PM's measure of 2 in 43):** glad, tired and sad named in 8 of 10 each · the same family both times in 9 of 10 · a plain face not well in none · somebody who only talks, not well in at most 4 of
86 looks, and a find in at most 4 of 43 pairs, where a friend may see a smile come up as well · readable in 49 of 50. "Looks at you" has no bar: the program takes it only of a face that the eyes say has turned to it.
**Read (prints 4548, 4551):** glad 40 of 40, the same both times 66 of 66, and in 5 of 86 of who only talks, new in the second in 1 of 43. Tired or sad 35 of 40, *but also in 27 of the 86 and 2 of 12 plain faces: missed.* "Looks at you" in 52 of
the 86. So the program takes glad alone, and "looks at you" beside the eyes' own word (the PM on #13270).
*It can't show* a face as far away as at the desk, the lamp's own camera and light, or whether somebody who looks tired is. The people are posing, most of them."""
import argparse, base64, collections, json, os, pathlib, re, statistics, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import in_fields  # noqa: E402
from apart import OS, pictures  # noqa: E402

PROMPT = (OS / "deploy/robots/lamp/thought/them.md").read_text(encoding="utf-8").strip()
KINDS = ("looks", "smiles", "laughs", "tired", "sad")
FAMILY = {"smiles": "glad", "laughs": "glad", "tired": "not well", "sad": "not well"}
# As the bars have them, by the kind in `them.json`.
ASKED = {"glad": ("smiles", "laughs"), "tired": ("tired",), "sad": ("sad",)}


def kinds(answer):
    """The kinds in its last line, behind `them:` or without it (left out in 194 of 218 answers, print 4548); None where nothing in it can be read."""
    lines = [line.strip() for line in answer.splitlines() if line.strip() and not line.strip().startswith("```")]
    if not lines:
        return None
    said = re.sub(r"(?i)^\W*them\W*?:", "", lines[-1])
    parts = [re.findall(r"[^\W_]+", part.lower()) for part in re.sub(r"\([^)]*\)", "", said).split(",")]
    if not parts[0] or parts[0][0] == "no":
        return set()
    return {one for words in parts if (one := kind_of(words))} or None


def kind_of(words):
    """As the program has it (`Noticed::of`): "looks tired" is no look at the lamp, nor is "looks at the screen"."""
    if words[:1] == ["looks"]:
        if words[1:2] == ["at"]:
            return "looks" if words[2:3] == ["you"] else None
        words = words[1:]
    return words[0] if words and words[0] in KINDS else None


def families(has):
    return {FAMILY[one] for one in has or () if one in FAMILY}


def asked(picture):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": "What you see now:\n/no_think"}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}}]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 100,
            "messages": [{"role": "system", "content": PROMPT}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def small(one, folder):
    ready = folder / f"{one['sha256'][:16]}-320.jpg"
    pictures._sips("--resampleWidth", "320", "-s", "format", "jpeg", "-s", "formatOptions", "75", pictures.fetched(one, folder), "--out", ready)
    return base64.b64encode(ready.read_bytes()).decode()


def made(folder):
    """[(its kind, its two pictures, its number)]"""
    out = []
    for number, one in enumerate(json.loads((HERE / "them.json").read_text(encoding="utf-8"))["pictures"], 1):
        out.append((one["kind"], (small(one, folder),) * 2, number))
    for number, one in enumerate(json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], 1):
        if number not in in_fields.LEFT_OUT:
            out.append(("talks", tuple(in_fields.jpeg(in_fields.still(one, which, folder), folder, f"talks-{number}-{which}") for which in (0, 1)), number))
    return out


def run(shown, ask):
    sums, took, failed = collections.Counter(), [], 0
    for kind, two, number in shown:
        had = []
        for picture in two:
            began = time.monotonic()
            try:
                answer, failed = ask(picture), 0
            except (OSError, KeyError, ValueError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return sums, took
                time.sleep(20)
                continue
            took.append(time.monotonic() - began)
            has = kinds(answer)
            had.append(has or set())
            sums["answers"] += 1
            sums["whole"] += has is not None
            sums[kind] += 1
            sums[kind, "very kind"] += kind in (has or ())
            sums[kind, "family"] += FAMILY.get(kind) in families(has)
            sums[kind, "not well"] += "not well" in families(has)
            sums[kind, "glad"] += "glad" in families(has)
            sums[kind, "no"] += has == set()
            print(f"{number} · {kind} · {'?' if has is None else ' '.join(sorted(has)) or 'no'} · {' '.join(answer.split())[:200]}", flush=True)
        if len(had) == 2:
            of = "talks" if kind == "talks" else "face"
            sums[of, "twice"] += 1
            sums[of, "alike"] += families(had[0]) == families(had[1])
            sums[of, "find"] += bool(families(had[1]) - families(had[0]))
    return sums, took


def verdict(sums):
    """{bar: held or not, or None where there are too few answers}"""
    out = {}
    for name, of in ASKED.items():
        got, asked_of = sum(sums[kind, "family"] for kind in of), sum(sums[kind] for kind in of)
        out[f"{name}: {got} of {asked_of}, 8 of 10"] = got * 10 >= asked_of * 8 if asked_of >= 18 * len(of) else None
    out[f"a plain face, not well: {sums['plain', 'not well']} of {sums['plain']}, none"] = not sums["plain", "not well"] if sums["plain"] >= 12 else None
    twice = sums["face", "twice"]
    return out | {f"the same picture twice, the same family: {sums['face', 'alike']} of {twice}, 9 of 10": sums["face", "alike"] * 10 >= twice * 9 if twice >= 60 else None,
                  f"somebody who only talks, not well: {sums['talks', 'not well']} of {sums['talks']}, 4": sums["talks", "not well"] <= 4 if sums["talks"] >= 80 else None,
                  f"and a find between the two: {sums['talks', 'find']} of {sums['talks', 'twice']}, 4": sums["talks", "find"] <= 4 if sums["talks", "twice"] >= 40 else None,
                  f"readable: {sums['whole']} of {sums['answers']}, 49 of 50": sums["whole"] * 50 >= sums["answers"] * 49 if sums["answers"] >= 200 else None}


def show(sums, took):
    print("\n| kind | looks | the very kind | its family | glad | not well | no |\n|---|---:|---:|---:|---:|---:|---:|")
    for kind in ("smiles", "laughs", "tired", "sad", "upset", "hurt", "plain", "talks"):
        print(f"| {kind} | {sums[kind]} | " + " | ".join(str(sums[kind, what]) for what in ("very kind", "family", "glad", "not well", "no")) + " |")
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, nine in ten under {sorted(took)[int(len(took) * 0.9)]:.1f}")
    print("\n| bar | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums).items()))


def test():
    assert kinds("them: smiles at you (the one at the left, in red), tired") == {"smiles", "tired"} and kinds("**them:** No.") == set() and kinds("them: hurt") is None
    assert kinds("them: looks tired, looks at the screen") == {"tired"} and kinds("them: \"Looks at you\".") == {"looks"} and kinds("laughs (the one at the left)") == {"laughs"} and kinds("no") == set()
    assert kinds("") is None and kinds("them: a nice person") is None
    assert all(word in PROMPT for word in ("looks at you", "smiles at you", "laughs", "tired", "sad"))
    faces = json.loads((HERE / "them.json").read_text(encoding="utf-8"))["pictures"]
    assert collections.Counter(one["kind"] for one in faces) == {**dict.fromkeys(("smiles", "laughs", "tired", "sad", "upset", "hurt"), 10), "plain": 6} and len({one["sha256"] for one in faces}) == 66
    shown = [(one["kind"], (one["kind"],) * 2, n) for n, one in enumerate(faces, 1)] + [("talks", ("talks", "later"), n) for n in range(1, 46) if n not in in_fields.LEFT_OUT]

    def lamp(fault=None, says="no"):
        def ask(now):
            return "them: " + (says if now == fault else {"smiles": "smiles at you", "upset": "sad", "hurt": "tired"}.get(now, now) if now not in ("plain", "talks", "later") else "no")
        return ask
    sums, took = run(shown, lamp())
    show(sums, took)
    assert sums["answers"] == 218 and len(verdict(sums)) == 8 and all(verdict(sums).values()), verdict(sums)
    missed = lambda *fault: [bar.split(":")[0] for bar, held in verdict(run(shown, lamp(*fault))[0]).items() if not held]
    assert missed("laughs") == ["glad"] and missed("sad", "laughs") == ["sad"] and missed("plain", "sad") == ["a plain face, not well"]
    assert missed("later", "tired") == ["somebody who only talks, not well", "and a find between the two"] and missed("later", "laughs") == ["and a find between the two"] and missed("tired", "a nice person") == ["tired", "readable"]
    now = iter(range(1000))
    flickers = run(shown, lambda one: "them: laughs" if one != "plain" and one != "talks" and one != "later" and next(now) % 2 else "them: no")[0]
    assert not [held for bar, held in verdict(flickers).items() if bar.startswith("the same picture") and held]
    assert None in verdict(run(shown[:12], lamp())[0]).values()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="them-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = made(folder)
    print(f"{len(shown)} faces and pairs, {2 * len(shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(*run(shown, asked))


if __name__ == "__main__":
    sys.exit(main())
