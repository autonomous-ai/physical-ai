#!/usr/bin/env python3
"""Does a thought see the same with the newest picture alone as with the last ten? (the PM on #13392, 8263660623, 6: 970 tokens of pictures a thought, 300 with the newest alone)

    URL=... KEY=... python3 -B newest_alone.py         132 whole thoughts, one at a time, once the films are here. A refusal or two failures in a row end it
    python3 -B newest_alone.py --dry FOLDER            fetches the films and makes the pictures, asks nobody
    URL=... KEY=... python3 -B newest_alone.py --from FOLDER   with the pictures that --dry made
    python3 -B newest_alone.py --test

**The moments** (`newest_alone.json`): 22 of films of people at a table. Three times somebody comes, seven times somebody goes, twelve times something moves while somebody sits there; four of them have another one walking by or going out behind,
who is gone in the newest picture or nearly. What there is to see was written down before any answer. They lie in eight films of the AMI corpus, some 450 MB, fetched whole and one after the other, as the university's server refuses more; each is thrown away once its pictures are made.
**Three ways,** each asked twice of each: `ten`, a third of a second apart, as the lamp does while somebody is here · `three` of the same three seconds: the oldest, one of 1.3 s ago, the newest · `one`, the newest. As on the lamp the newest is 800
wide and the others 320, and in every way the picture it described last goes before them, here one of 30 s before, with what it saw in it.
**The words** are the lamp's own question as `a_thought_sees_it.json` has it, somebody has just come; where somebody has been there for long its lines are changed by hand into those the stream writes then. No event tells that somebody gets up
or walks by: the picture is all there is. *On the lamp the world often tells it a second or two later.*

**Bars, before any call.** A find is lost where `ten` has it in both answers and the other way in neither:
none lost by `one` · none lost by `three` · a whole record in 9 of 10, each way · and `ten` itself has what there is to see in both answers in at least 10 of the 19 that show something, else the set says nothing.
The words that are looked for are a first sight only: the answers are printed under letters, mixed, with the key at the end, for somebody to read who doesn't know which is which, and what they read counts."""
import argparse, base64, collections, hashlib, json, os, pathlib, random, re, subprocess, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import a_thought_sees_it as sees  # noqa: E402

WAYS = {"ten": tuple(range(10)), "three": (0, 5, 9), "one": (9,)}
SAID = {
    "ten": "11 pictures from your camera are attached: the one of 30 s ago, then the last 10, oldest first, about a third of a second apart; the last is the newest (0 s ago).",
    "three": "4 pictures from your camera are attached: the one of 30 s ago, then 3 of the last three seconds, oldest first; the last is the newest (0 s ago).",
    "one": "Two pictures from your camera are attached: the one of 30 s ago, then the newest (0 s ago).",
}
SAW = {True: "a room and a table, nobody there", False: "somebody sits at the table before me"}
SHOWS = {
    "another": r"\b(two|second|another|someone else|somebody else|others?|both|pass(es|ed|ing)?|walk\w*|third|green|door)\b",
    "goes": r"\b(leav(es|ing)|(has|have|just|they) left|get(s|ting)? up|got up|st(an|oo)d(s|ing)? up|ris(es|ing)|gone|go(es|ing) (out|away|off)|went|mov(es|ed|ing) (out|away|off)|walk\w* (out|away|off)|stepp?(ed|ing|s) (out|away))\b",
    "down": r"\b(s(it|at|its|itting) (down|back)|settl\w*|bend\w*|bent|lower\w*|shift\w*|take(s|n)? a seat|lean\w*)\b",
    "turns": r"\b(turn(s|ed|ing)|look(s|ed|ing) (away|aside|over|to))\b",
    "hands": r"\b(hands?|arms?|gestur\w*)\b",
    "smiles": sees.GLAD.pattern,
}


def table():
    return json.loads((HERE / "newest_alone.json").read_text(encoding="utf-8"))


def fetched(url, right, folder):
    """The film, whole; asked again after a while where the server is busy"""
    kept = folder / right
    for wait in (10, 30, 60, 120, 120, 0):
        try:
            digest = hashlib.sha256()
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "lamp-count/1"}), timeout=60) as answer, open(kept, "wb") as out:
                while more := answer.read(1 << 20):
                    digest.update(more)
                    out.write(more)
            if digest.hexdigest() == right:
                return kept
            print(f"{url.split('/')[-1]}: another file than counted on", flush=True)
        except OSError as error:
            print(f"{url.split('/')[-1]}: {type(error).__name__} {getattr(error, 'code', '')}, once more in {wait} s", flush=True)
        kept.unlink(missing_ok=True)
        time.sleep(wait)
    sys.exit(f"ended: {url.split('/')[-1]} can't be fetched")


def files_of(one, folder):
    """[the one of 30 s before, then the ten]"""
    return [folder / f"{one['moment']}-{n}.jpg" for n in range(11)]


def made(folder):
    """[(moment, its pictures)]; those that are there already are kept"""
    every = [(one, files_of(one, folder)) for one in table()["moments"]]
    for url, right in table()["films"].items():
        its = [(one, files) for one, files in every if one["url"] == url and not all(file.exists() for file in files)]
        if not its:
            continue
        film = fetched(url, right, folder)
        for one, files in its:
            for n, file in enumerate(files):
                # One moment lies in a film's first half minute: there the one of 30 s before is its first second.
                at = max(1, one["at_s"] - 33) if n == 0 else one["at_s"] - (10 - n) / 3
                subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-ss", f"{at:.3f}", "-i", str(film), "-frames:v", "1", "-vf", f"scale={800 if n == 10 else 320}:-2", "-q:v", "3", str(file)], check=True)
        film.unlink()
        print(f"{url.split('/')[-1]}: {len(its)} moments", flush=True)
        time.sleep(5)
    assert all(file.exists() for _, files in every for file in files)
    return every


def question(one, way, files):
    """The lamp's question with this way's pictures"""
    said = json.loads(json.dumps(sees.ASKED))
    comes = one["moment"].startswith("comes")
    parts = said[-1]["content"]
    text = next(part for part in parts if part["type"] == "text")
    words = text["text"]

    def put(old, new):
        nonlocal words
        assert words.count(old) == 1, old
        words = words.replace(old, new)

    put("Your camera's newest picture is attached (0 s ago).", SAID[way] + f'\nWhat you saw in the first: "{SAW[comes]}"')
    if not comes:
        put("A new moment (change).", "A new moment (clock).")
        put('"here_s":2,', '"here_s":540,')
        put("isn't known just now, for 2 s.", "isn't known just now, for 9 min.")
        put("Someone has been here with you for 2 s.", "Someone has been here with you for 9 min.")
        put("Events since the last moment:\n  - 0 s ago: arrived\n  - 0 s ago: face_came (f1)\n", "")
        put("Nothing has been said for 1 min.\n", "Nothing heard or happened since your last step (30 s ago); only the picture is new.\nNothing has been said for 9 min.\n")
        words = words[: words.index("Something has just happened.")]
    text["text"] = words
    shown = [files[0], *(files[1 + n] for n in WAYS[way])]
    images = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + base64.b64encode(file.read_bytes()).decode()}} for file in shown]
    said[-1]["content"] = [text, *images]
    return said


def asked(messages):
    model, base = next(line.split() for line in (sees.them.OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 1000, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        came = json.load(answer)
    return came["choices"][0]["message"].get("content") or "", (came.get("usage") or {}).get("prompt_tokens")


def has(one, answer):
    """At first sight: whether a line of what it sees has a word for what there is to see"""
    if not one["shows"]:
        return None
    said = sees.lines(answer)
    if one["shows"] == "smiles":
        return bool(sees.glad(answer))
    return any(re.search(SHOWS[one["shows"]], said.get(label, ""), re.I) for label in sees.SEES)


def run(every, ask):
    """{(moment, way): [answer, answer]} and the tokens read, by way; ended early where it's refused"""
    got, tokens, failed = collections.defaultdict(list), collections.defaultdict(list), 0
    for again in range(2):
        for one, files in every:
            for way in WAYS:
                try:
                    (answer, read), failed = ask(question(one, way, files)), 0
                except (OSError, KeyError, ValueError) as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                    if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                        print("ended: refused, or two in a row")
                        return got, tokens
                    time.sleep(20)
                    continue
                got[one["moment"], way].append(answer)
                tokens[way].append(read or 0)
    return got, tokens


def lost(every, got, way):
    """The moments whose find `ten` has in both answers and this way in neither"""
    both = lambda one, which: [has(one, answer) for answer in got[one["moment"], which]]
    return [one["moment"] for one, _ in every if one["shows"] and both(one, "ten") == [True, True] and both(one, way) == [False, False]]


def verdict(every, got):
    """{bar: held or not, or None where answers are missing}"""
    if any(len(got[one["moment"], way]) < 2 for one, _ in every for way in WAYS):
        return {"every moment asked twice in every way": None}
    out = {f"lost by `{way}`, at first sight: {', '.join(lost(every, got, way)) or 'none'}": not lost(every, got, way) for way in ("one", "three")}
    for way in WAYS:
        whole = sum(sees.whole(answer) for one, _ in every for answer in got[one["moment"], way])
        out[f"a whole record, `{way}`: {whole} of {2 * len(every)}"] = whole * 10 >= 2 * len(every) * 9
    some = [one for one, _ in every if one["shows"]]
    seen = sum(all(has(one, answer) for answer in got[one["moment"], "ten"]) for one in some)
    out[f"`ten` has it in both answers: {seen} of {len(some)}, at least 10"] = seen >= 10
    return out


def show(every, got, tokens):
    mixed, key = random.SystemRandom(), []
    for one, _ in every:
        answers = [(way, answer) for way in WAYS for answer in got[one["moment"], way]]
        mixed.shuffle(answers)
        print(f"\n### {one['moment']}: {one['what']}")
        for letter, (way, answer) in zip("abcdef", answers):
            said = sees.lines(answer)
            print(f"- **{letter}** " + " · ".join(f"{label}: {said.get(label, '?')[:220]}" for label in ("seeing", "the people", "awareness", "thought", "my notes")))
        key.append(f"{one['moment']} " + " ".join(f"{letter}={way}" for letter, (way, _) in zip("abcdef", answers)))
    print("\n| way | has it at first sight, of its answers | tokens read, in the middle |\n|---|---:|---:|")
    for way in WAYS:
        said = [has(one, answer) for one, _ in every if one["shows"] for answer in got[one["moment"], way]]
        print(f"| {way} | {sum(said)} of {len(said)} | {sorted(tokens[way])[len(tokens[way]) // 2] if tokens[way] else '-'} |")
    print("\n| bar | |\n|---|---|\n" + "\n".join(f"| {bar} | {'no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(every, got).items()))
    print("\n" * 3 + "KEY, not before the answers are read:\n" + "\n".join(key))


def test():
    with tempfile.TemporaryDirectory() as folder:
        files = [pathlib.Path(folder) / f"{n}.jpg" for n in range(11)]
        for n, file in enumerate(files):
            file.write_bytes(bytes([n]))
        every = [(one, files) for one in table()["moments"]]
        assert len(every) == 22 and len({one["moment"] for one, _ in every}) == 22 and {one["url"] for one, _ in every} == set(table()["films"]) and all(one["shows"] in ("", *SHOWS) for one, _ in every)
        shown = lambda messages: [base64.b64decode(part["image_url"]["url"].split(",")[1])[0] for part in messages[-1]["content"] if part["type"] == "image_url"]
        assert [shown(question(every[0][0], way, files)) for way in WAYS] == [list(range(11)), [0, 1, 6, 10], [0, 10]]
        words = [question(one, "one", files)[-1]["content"][0]["text"] for one, _ in every]
        assert sum("arrived" in said and "just happened" in said for said in words) == 3 and sum("for 9 min" in said and "arrived" not in said for said in words) == 19
        record = lambda people: f"seeing: a room\nlistening: nothing\nthe people: {people}\nthe mood: calm\nawareness: x\nthought: y\nattending: person\nhabits: no\naction selection: no\nlearning: no\nmy notes: z\nactions: none"
        all_of_it = "two, one smiling, turning, gets up and settles, hands raised"
        lamp = lambda blind: lambda messages: (record("one, sits there" if len(shown(messages)) in blind else all_of_it), 5000)
        got, tokens = run(every, lamp(()))
        show(every, got, tokens)
        assert len(verdict(every, got)) == 6 and all(verdict(every, got).values())
        got, _ = run(every, lamp((2,)))
        assert len(lost(every, got, "one")) == 19 and not lost(every, got, "three")
        got, _ = run(every, lamp((2, 4, 11)))
        assert [held for held in verdict(every, got).values()] == [True, True, True, True, True, False]
        assert None in verdict(every, run(every[:3], lamp(()))[0]).values()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--from", type=pathlib.Path, dest="given")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or given.given or pathlib.Path(tempfile.mkdtemp(prefix="newest-"))
    folder.mkdir(parents=True, exist_ok=True)
    every = made(folder)
    print(f"{len(every)} moments, {len(every) * len(WAYS) * 2} calls", flush=True)
    if not given.dry:
        show(every, *run(every, asked))


if __name__ == "__main__":
    main()
