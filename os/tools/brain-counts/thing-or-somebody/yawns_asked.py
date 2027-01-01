#!/usr/bin/env python3
"""The face's points say when to look, and our Qwen says whether it's a yawn: is that one right? (the PM's yes, 8273572390 on #13392; by points alone it was missed, `yawns_in_films.py`)

    URL=... KEY=... python3 -B yawns_asked.py           each moment twice by each question, four at once. A refusal, or four failures, ends it
        --pictures FOLDER                               with those that --dry has fetched
    python3 -B yawns_asked.py --dry FOLDER              fetches the 74 pictures, some ten minutes or more as the corpus's server answers, and asks nobody; what is there already stays
    python3 -B yawns_asked.py --test

**The moments** (`yawns_asked.json`) are all those of 18 hours of film at which the lamp would look, reckoned from the past alone: a mouth that was shut stands open for a second. Four an hour with somebody there; 16 of the 19
yawns with the mouth to be seen are among them. That net was fitted to these films. The picture is the one of that moment, whole, 320 wide, as the lamp sends it.
**Two questions:** `own`, `yawns_asked.md`; `them`, the question the lamp has already (`them.md`), with "yawns" among its words: if that one does as well, one question has both, the smile and the yawn. *Then the smile has to be counted anew with it.*
**Bars, before any call:** of the yawns 9 of 10 answers name it · of the other moments at most 1 in 20 · readable in 49 of 50. What is in doubt, behind a hand or in profile is asked and counts nowhere.
*It can't show* the lamp's own lens, or a face as near as at a desk. The answers are printed for a second reader."""
import argparse, base64, collections, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error  # noqa: E401
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import them  # noqa: E402

OLD = (', "laughs", "tired",', ', "laughs", "yawns", "tired",'), ("A mouth wide open in a yawn is tired and no laugh.", "A mouth wide open in a yawn is yawns, and no laugh.")
THEM = them.PROMPT
WHERE = "https://groups.inf.ed.ac.uk/ami/AMICorpusMirror/amicorpus"


def prompts():
    words = THEM
    for was, now in OLD:
        assert words.count(was) == 1, was
        words = words.replace(was, now)
    return {"own": (HERE / "yawns_asked.md").read_text(encoding="utf-8").strip(), "them": words}


def yawns(answer):
    """Whether it says so; None where nothing can be read. "Not", "no" and the like before the word are no yawn."""
    lines = [line.strip() for line in answer.splitlines() if line.strip()]
    if not lines:
        return None
    said = re.sub(r"(?i)^\W*(mouth|them)\W*?:", "", lines[-1]).lower()
    return bool(re.search(r"\byawn(s|ing)?\b", said)) and not re.search(r"\b(no|not|isn't)\b[^,]{0,20}\byawn", said)


def picture(moment, folder):
    to = folder / f"{moment['film']}-{moment['at']}.jpg"
    for again in range(20):
        if to.exists():
            return base64.b64encode(to.read_bytes()).decode()
        part = to.with_suffix(".part.jpg")
        url = f"{WHERE}/{moment['film'].split('.')[0]}/video/{moment['film']}.avi"
        if not subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-ss", str(moment["at"]), "-i", url, "-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "3", str(part)], stderr=subprocess.DEVNULL).returncode and part.exists():
            part.rename(to)
        else:
            time.sleep(min(30, 5 * (again + 1)))
    raise OSError(f"not had: {to.name}")


def run(shown, ask, at_once=1):
    """{question: its sums}"""
    sums, failed, every = {name: collections.Counter() for name in ("own", "them")}, 0, prompts()
    for _ in range(2):
        for name, words in every.items():
            them.PROMPT = words

            def one(moment):
                for again in (0, 1):
                    try:
                        return ask(name, moment)
                    except (OSError, KeyError, ValueError) as error:
                        last = error
                        if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                            return error
                        time.sleep(15 if at_once > 1 else 0)
                return last
            with ThreadPoolExecutor(at_once) as pool:
                answers = list(pool.map(one, shown))
            for moment, answer in zip(shown, answers):
                if not isinstance(answer, str):
                    failed += 1
                    print(f"{moment['film']} {moment['at']} · {name} · no answer: {type(answer).__name__} {getattr(answer, 'code', '')}", flush=True)
                    continue
                says = yawns(answer)
                sums[name]["answers"] += 1
                sums[name]["read"] += says is not None
                sums[name][moment["is"]] += 1
                sums[name][moment["is"], "yawns"] += bool(says)
                print(f"{moment['film']} {moment['at']} · {moment['is']} · {name} · {'YAWNS' if says else 'no'} · {' '.join(answer.split())[:120]}", flush=True)
            if failed >= 4:
                print("ended: four had no answer")
                return sums
    return sums


def verdict(sums):
    """{bar: held or not, or None where there are too few answers}"""
    return {f"a yawn named: {sums['yawn', 'yawns']} of {sums['yawn']}, 9 of 10": sums["yawn", "yawns"] * 10 >= sums["yawn"] * 9 if sums["yawn"] >= 30 else None,
            f"another thing called one: {sums['other', 'yawns']} of {sums['other']}, 1 in 20": sums["other", "yawns"] * 20 <= sums["other"] if sums["other"] >= 90 else None,
            f"readable: {sums['read']} of {sums['answers']}, 49 of 50": sums["read"] * 50 >= sums["answers"] * 49 if sums["answers"] >= 120 else None}


def show(both):
    for name, sums in both.items():
        print(f"\n| {name} | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums).items()))
        print("called one, and counted nowhere: " + ", ".join(f"{kind} {sums[kind, 'yawns']} of {sums[kind]}" for kind in ("doubt", "hand", "side") if sums[kind]))


def test():
    assert yawns("mouth: yawns") and yawns('them: "yawns (the one at the left)"') and yawns("**mouth:** Yawning") and not yawns("mouth: not yawning, talks") and yawns("") is None and not yawns("mouth: shut")
    every = prompts()
    assert every["them"].count("yawns") == 2 and every["own"] != every["them"]
    shown = json.loads((HERE / "yawns_asked.json").read_text(encoding="utf-8"))["moments"]
    assert sum(one["is"] == "yawn" for one in shown) == 16 and len({(one["film"], one["at"]) for one in shown}) == len(shown)
    lamp = lambda wrong=(): lambda name, one: "mouth: " + ("yawns" if (one["is"] == "yawn") != ((name, one["is"]) in wrong) else "laughs")
    both = run(shown, lamp())
    show(both)
    assert all(len(verdict(sums)) == 3 and all(verdict(sums).values()) for sums in both.values())
    missed = lambda ask: {name: [bar.split(":")[0] for bar, held in verdict(sums).items() if not held] for name, sums in run(shown, ask).items()}
    assert missed(lamp({("own", "yawn"), ("them", "other")})) == {"own": ["a yawn named"], "them": ["another thing called one"]}

    def refuses(name, one):
        raise KeyError("no")
    assert None in verdict(run(shown, refuses)["own"]).values()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--pictures", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or given.pictures or pathlib.Path(tempfile.mkdtemp(prefix="yawns-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = json.loads((HERE / "yawns_asked.json").read_text(encoding="utf-8"))["moments"]
    # One after the other: the corpus's server refuses more, and now and then one alone.
    pictures = {(one["film"], one["at"]): picture(one, folder) for one in shown}
    print(f"{len(shown)} moments, {4 * len(shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(run(shown, lambda name, one: them.asked(pictures[one["film"], one["at"]]), 4))


if __name__ == "__main__":
    sys.exit(main())
