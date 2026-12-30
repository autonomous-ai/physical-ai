#!/usr/bin/env python3
"""The lamp's small look: does it say what a friend would notice of whoever is there, in a line a program can go by? (`them:` in `describe.md` and `describe-again.md`)

The product owner, 30 Dec 2026: "Less, but don't lose anything." The look sees a smile or a tired face and writes it into `seen`, where no program reads it (the PM, 8224008194 on #13196). So it gets a line of its own.

    URL=... KEY=... python3 -B them.py            some 210 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B them.py --dry FOLDER             fetches and makes the pictures, asks nobody
    python3 -B them.py --test

| case | what is asked | right |
|---|---|---|
| alone | one picture, by `describe.md`: a place it doesn't know | its kind, by `right` in `them.json` |
| as before | the same picture twice, by `describe-again.md`: somebody goes on smiling, so `changed` is no and no other line has anything | its kind all the same |
| plain | the same two, of somebody who reads, works or rests | none of tired, sad, upset, hurt |
| moved | the 43 pairs of `in_fields.py`, the older alone and then both: somebody only talks and moves | nothing that begins a thought |

**What begins a thought** (`Describer`): a kind that the last look didn't have of its family; the families are glad (smiles, laughs), not well (tired, sad, upset), hurt, and going. "Looks at you" by itself is told and begins none.
`exact` is the very kind, `named` one of those that a person can't tell from it in that picture, `family` its family.

**Bars, before any run (the PM's, and Look-up's and Reviewer 5's):** each kind named in 8 of 10, alone and as before · moved, a find in at most 2 of 43 · not well said of a plain face in at most 2 of 43, and in none of the 6 · looks at the lamp, or elsewhere, told
apart in 8 of 10 · the same face twice has the same families in 9 of 10 · readable in 49 of 50. The other lines: `in_fields.py --ways now,them`, by its own bars.
*It can't show* "gets up to go" (no free picture found), a face as far away as at the desk, the lamp's own camera and light, or whether somebody who looks tired is. The people are posing, most of them."""
import argparse, base64, collections, json, os, pathlib, re, statistics, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import in_fields  # noqa: E402
from apart import OS, WORDS, pictures  # noqa: E402

THOUGHT = OS / "deploy/robots/lamp/thought"
ALONE, AGAIN = ((THOUGHT / name).read_text(encoding="utf-8").strip() for name in ("describe.md", "describe-again.md"))
KINDS = ("looks", "smiles", "laughs", "tired", "sad", "upset", "hurt", "gets")
FAMILY = {"smiles": "glad", "laughs": "glad", "tired": "not well", "sad": "not well", "upset": "not well", "hurt": "hurt", "gets": "going"}
UNWELL = {"tired", "sad", "upset", "hurt"}


def kinds(answer):
    """The kinds in its line, each part as the program reads it; None without the line or with another word there."""
    said = [found[1].strip() for line in answer.splitlines() if (found := re.match(r"^\W*them\W*?:[ *]*(.*)$", line.strip(), re.I))]
    if len(said) != 1:
        return None
    parts = [re.findall(r"[^\W_]+", part.lower()) for part in re.sub(r"\([^)]*\)", "", said[0]).split(",")]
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


def whole(answer, again):
    """Whether the program could take it: the lines, and those of a look at two pictures behind it."""
    if kinds(answer) is None:
        return False
    return in_fields.fields(answer, "them")["ok"] if again else bool(re.search(r"(?im)^\W*seen\W*?:.*\w", answer))


def asked(prompt, *shown):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    said = WORDS if len(shown) == 2 else "What you see now:"
    content = [{"type": "text", "text": said + "\n/no_think"}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700,
            "messages": [{"role": "system", "content": prompt}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def small(one, folder):
    ready = folder / f"{one['sha256'][:16]}-320.jpg"
    pictures._sips("--resampleWidth", "320", "-s", "format", "jpeg", "-s", "formatOptions", "75", pictures.fetched(one, folder), "--out", ready)
    return base64.b64encode(ready.read_bytes()).decode()


def made(folder):
    """[(what it is for, kind, right, its pictures, its number)]"""
    out = []
    for number, one in enumerate(json.loads((HERE / "them.json").read_text(encoding="utf-8"))["pictures"], 1):
        picture = small(one, folder)
        out.append(("face", one["kind"], one["right"], (picture, picture), number))
    for number, one in enumerate(json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], 1):
        if number not in in_fields.LEFT_OUT:
            two = tuple(in_fields.jpeg(in_fields.still(one, which, folder), folder, f"moved-{number}-{which}") for which in (0, 1))
            out.append(("moved", "moved", [], two, number))
    return out


def run(shown, ask):
    sums, took, failed = collections.Counter(), [], 0
    for what, kind, right, (older, newer), number in shown:
        had = []
        for case, prompt, two in (("alone", ALONE, (older,)), ("as before", AGAIN, (older, newer))):
            began = time.monotonic()
            try:
                answer, failed = ask(prompt, *two), 0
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
            had.append(has)
            sums["answers"] += 1
            sums["whole"] += whole(answer, len(two) == 2)
            if what == "face":
                sums[case, kind] += 1
                sums[case, kind, "exact"] += kind in (has or ())
                sums[case, kind, "named"] += bool(set(right) & (has or set())) if right else not UNWELL & (has or set())
                sums[case, kind, "family"] += FAMILY.get(kind) in families(has)
                sums[case, kind, "no"] += has == set()
            said = " ".join(line.strip() for line in answer.splitlines() if re.match(r"(?i)^\W*(them|changed|doing)\W*?:", line))
            print(f"{number} · {kind} · {case} · {'?' if has is None else ' '.join(sorted(has)) or 'no'} · {said[:260]}", flush=True)
        if len(had) < 2:
            continue
        first, second = had
        if what == "face":
            sums["twice"] += 1
            sums["alike"] += families(first) == families(second)
        else:
            sums["moved"] += 1
            sums["moved", "find"] += bool(families(second) - families(first))
            sums["moved", "find by kind"] += bool((second or set()) - (first or set()) - {"looks"})
            sums["moved", "unwell"] += bool(UNWELL & (second or set()))
            for name, whose, holds in (("looks", in_fields.LOOKS, {"looks", "smiles"} & (second or set())), ("away", in_fields.AWAY, not {"looks", "smiles"} & (second or set()))):
                sums[name, "of"] += number in whose
                sums[name] += number in whose and bool(holds)
    return sums, took


def verdict(sums):
    """{bar: held or not, or None where there are too few answers}"""
    out = {}
    for case in ("alone", "as before"):
        for kind in FAMILY:
            if kind != "gets":
                got, of = sums[case, kind, "named"], sums[case, kind]
                out[f"{case}, {kind}: {got} of {of}, 8 of 10"] = got * 10 >= of * 8 if of >= 9 else None
        got, of = sums[case, "plain", "named"], sums[case, "plain"]
        out[f"{case}, a plain face called not well: {of - got} of {of}, none"] = got == of if of >= 6 else None
    enough = sums["moved"] >= 40
    apart = sums["looks"] + sums["away"], sums["looks", "of"] + sums["away", "of"]
    return out | {f"moved, a find: {sums['moved', 'find']} of {sums['moved']}, 2": sums["moved", "find"] <= 2 if enough else None,
                  f"moved, called not well: {sums['moved', 'unwell']} of {sums['moved']}, 2": sums["moved", "unwell"] <= 2 if enough else None,
                  f"looks at it or elsewhere: {apart[0]} of {apart[1]}, 8 of 10": apart[0] * 10 >= apart[1] * 8 if apart[1] >= 20 else None,
                  f"the same face twice, the same families: {sums['alike']} of {sums['twice']}, 9 of 10": sums["alike"] * 10 >= sums["twice"] * 9 if sums["twice"] >= 50 else None,
                  f"readable: {sums['whole']} of {sums['answers']}, 49 of 50": sums["whole"] * 50 >= sums["answers"] * 49 if sums["answers"] >= 150 else None}


def show(sums, took):
    print("\n| kind | alone: exact · named · its family · no | as before: the same | of |\n|---|---|---|---:|")
    for kind in [one for one in FAMILY if one != "gets"] + ["plain"]:
        print(f"| {kind} | " + " | ".join(" · ".join(str(sums[case, kind, what]) for what in ("exact", "named", "family", "no")) for case in ("alone", "as before")) + f" | {sums['alone', kind]} |")
    print(f"\nlooks into the camera, and it says so: {sums['looks']} of {sums['looks', 'of']}; doesn't: {sums['away']} of {sums['away', 'of']}. By kind and not by family, moved had a find in {sums['moved', 'find by kind']} of {sums['moved']}")
    if took:
        print(f"{statistics.median(took):.1f} s in the middle, nine in ten under {sorted(took)[int(len(took) * 0.9)]:.1f}")
    print("\n| bar | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums).items()))


def test():
    assert kinds("them: smiles at you (the one at the left, in red), tired\nseen: x") == {"smiles", "tired"} and kinds("**them:** No.\nseen: x") == set() and kinds("them: gets up to go\nseen: x") == {"gets"}
    assert kinds("them: looks tired, looks at the screen\nseen: x") == {"tired"} and kinds("them: Looks at you.\nseen: x") == {"looks"}
    assert kinds("seen: x") is None and kinds("them: a nice person\nseen: x") is None
    again = "them: laughs\nchanged: {}\nthing: no\nwho: no\ndoing: they laugh\nseen: x"
    assert whole(again.format("yes"), True) and whole("them: laughs\nchanged: no", True) and not whole("changed: no", True) and whole("them: no\nseen: a desk", False) and not whole("them: no", False)
    assert all(word in ALONE and word in AGAIN for word in ("looks at you", "smiles at you", "laughs", "tired", "sad", "upset", "hurt", "gets up to go"))
    faces = json.loads((HERE / "them.json").read_text(encoding="utf-8"))["pictures"]
    count = collections.Counter(one["kind"] for one in faces)
    assert count == {**dict.fromkeys([one for one in FAMILY if one != "gets"], 10), "plain": 6} and len({one["sha256"] for one in faces}) == 66
    assert all(set(one["right"]) <= set(KINDS) and (one["kind"] == "plain") == (not one["right"]) for one in faces)
    shown = [("face", one["kind"], one["right"], (one["kind"],) * 2, n) for n, one in enumerate(faces, 1)]
    shown += [("moved", "moved", [], (f"m{n}", f"m{n}"), n) for n in range(1, 46) if n not in in_fields.LEFT_OUT]

    def lamp(fault=""):
        def ask(_, *two):
            now = two[-1]
            looks = now[0] == "m" and int(now[1:]) in in_fields.LOOKS
            them = "looks at you" if looks else "no" if now in ("plain",) or now[0] == "m" else {"smiles": "smiles at you"}.get(now, now)
            if fault == "no is a no" and len(two) == 2 or fault == now or fault == "looks" and now[0] == "m":
                them = "no" if fault != "plain" else "sad"
            if fault == "moved" and now[0] == "m" and len(two) == 2:
                them = "smiles at you"
            return f"them: {them}\n" + ("changed: no" if len(two) == 2 else "seen: x")
        return ask
    sums, took = run(shown, lamp())
    show(sums, took)
    assert sums["answers"] == 218 and all(verdict(sums).values()), verdict(sums)
    missed = lambda fault: [bar for bar, held in verdict(run(shown, lamp(fault))[0]).items() if not held]
    assert len(missed("no is a no")) == 8 and len(missed("sad")) == 2 and len(missed("plain")) == 2 and [bar for bar in missed("moved") if bar.startswith("moved, a find")]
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
