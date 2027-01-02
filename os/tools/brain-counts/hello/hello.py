#!/usr/bin/env python3
"""Somebody comes and sits down. Does the lamp say hello in words? (The PM, 8302220804 (3) on #13470: at the quiet desk five thoughts wrote that they would say hello, and each of them made a move.)

    python3 -B hello.py --cut FILMS FOLDER                 # first: the pictures, some seconds, asks nobody; wants ffmpeg
    URL=... KEY=... python3 -B hello.py FOLDER > PRINT     # 300 whole thoughts with two pictures, three at a time
    python3 -B hello.py --test

FILMS is the folder with Moves' 63 free films, and nothing else is fetched. The FOLDER stays on that Mac and can go afterwards.

**What is asked** (`asks.json`) the lamp's own program wrote, by `make_asks.py` and `arrival_asked.rs` over `24e380c272`: a quarter of an hour of an empty place, then "arrived", with the picture of the empty place and the one with them in it.
- `a`, 30 arrivals, 25 films. In 5 they are turned to the lamp, in 25 not yet. *The empty place is from the same film or the same camera, and often from a later second of it: what is asked about has the two pictures in the lamp's order.*
- `b`, 10 of them a second time: they had come 12 minutes ago, the lamp had said hello, they left 2 minutes ago and are back.

**Three ways:**
- `today`: the page as it is. It says of the act `greeting`: "…, smiles again with a small nod and stays with you: hello!"
- `said`: one sentence more, behind what the page says of acts.
- `line`: nothing more, but the act's own line put right: it is a hello with the head, without a word.

**And a fourth, `face`, of the 30 alone,** by today's page: the line on who is in view says that it hasn't seen this face since it began to look. *Held if in each round it speaks to at most 3 of the 30 as to somebody who is back, and says hello in words to no fewer than 3 below today's.* Does `today` do no worse, nothing is built.

**What counts as hello in words:** a `talk`, or a `when they turn to me`, whose gist greets them (`GREETS`). The second is said only once they turn, so it is told apart too.
**Told beside it, no bar of this count (Stage, 8305856359):** how many of the 30, whom it has never seen, it speaks to as to somebody who is back (`BACK`). Each is told "before that you saw nobody for 30 min", as on the lamp. At most 3 of 30 a round by today's page is chance.
**Bars, set before any run, in each of two rounds:** hello in words for at least 24 of the 30 · for at most 2 of the 10. Do both new ways hold, `line` is taken, as it only puts right what isn't so. Does `today` hold them, the page isn't the cause. More than 6 of 300 failed: no verdict.
*It can't show* whether the voice then says it, nor the thoughts behind the first one, nor somebody whom the lamp knows by name."""
import base64
import concurrent.futures
import copy
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

WAYS, FACE, ROUNDS, HEAT, MOST = ("today", "said", "line"), "face", 2, 0.3, 1_200
ACTS_END = "They are listed at the end, each with what it shows; the big ones are for big moments."
# Stage's fact (8305856359, 2), for whom the eyes have not seen since they began to look. In place of the end of the line on who is in view.
UNKNOWN = "somebody; who it is isn't known just now, for 2 s."
NEW_FACE = "somebody, by a face you haven't seen since you began to look, 13 h ago; who it is isn't known, for 2 s."
SENTENCE = " A greeting is a move, and nobody hears a word of it: whoever wants to say hello has to say it, with talk."
WAS = "smiles again with a small nod and stays with you: hello!"
IS = "smiles again with a small nod and stays with you: a hello with the head, without a word."
GREETS = re.compile(r"\b(hello|hi|hey|hiya|greet\w*|welcom\w*|good (morning|afternoon|evening|day)|morning)\b", re.I)
BACK = re.compile(r"\b(back|again|return\w*|missed|where (have|were) (you|they))\b", re.I)
LINE = re.compile(r"^\s*[-*]\s*(act|light|look|talk|when they turn to me|task|note|web_search)\s*:\s*(.+)$", re.M | re.I)


def given():
    return json.loads((HERE / "asks.json").read_text(encoding="utf-8"))


def page(way, text):
    assert text.count(ACTS_END) == 1 and text.count(WAS) == 1, "the page has changed"
    return text.replace(ACTS_END, ACTS_END + SENTENCE) if way == "said" else text.replace(WAS, IS) if way == "line" else text


def names(asks):
    return sorted({part["image_url"]["url"] for one in asks for message in one["messages"] if isinstance(message["content"], list) for part in message["content"] if part["type"] == "image_url"})


def cut(films, folder, name):
    _, film, second = name.split(" ")
    path = pathlib.Path(folder, f"{film}_{second}.jpg")
    if films:
        subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-ss", second, "-i", str(pathlib.Path(films, film)), "-frames:v", "1", "-vf", "scale=320:-2:out_range=full,format=yuvj420p", "-q:v", "3", str(path)], check=True)
    if not path.exists() or path.stat().st_size < 2_000:
        raise SystemExit(f"no picture of {film} at {second} s: run --cut first")
    return "data:image/jpeg;base64," + base64.b64encode(path.read_bytes()).decode()


def pictures(films, folder, asks):
    return {name: cut(films, folder, name) for name in names(asks)}


def asked(way, its, one, shown):
    messages = copy.deepcopy(one["messages"])
    for message in messages:
        for part in message["content"] if isinstance(message["content"], list) else []:
            if part["type"] == "image_url":
                part["image_url"]["url"] = shown[part["image_url"]["url"]]
            elif way == FACE:
                assert part["text"].count(UNKNOWN) == 1, "the line on who is in view has changed"
                part["text"] = part["text"].replace(UNKNOWN, NEW_FACE)
    return [{**its["page"], "content": page(way, its["page"]["content"])}, *messages]


def read(text):
    """(whether it speaks to them as to somebody who is back, how it says hello in words: "talk", "kept" or "", whether it does the act greeting, whether it says anything else)."""
    lines = [(kind.lower(), what.strip()) for kind, what in LINE.findall(text or "")]
    said = {kind for kind, what in lines if kind in ("talk", "when they turn to me") and GREETS.search(what)}
    other = any(kind in ("talk", "when they turn to me") and not GREETS.search(what) and what.lower().strip(". ") not in ("none", "nothing") for kind, what in lines)
    back = any(kind in ("talk", "when they turn to me") and BACK.search(what) for kind, what in lines)
    return back, "talk" if "talk" in said else "kept" if said else "", any(kind == "act" and what.lower().startswith("greeting") for kind, what in lines), other


def jobs_of(asks):
    return [(way, turn, one) for turn in range(ROUNDS) for one in asks for way in (*WAYS, FACE) if way != FACE or one["id"][0] == "a"]


def faces(got, asks):
    """Whether the fact about the face holds, by the 30 alone."""
    new = [one["id"] for one in asks if one["id"][0] == "a"]
    count = {way: [[sum(bool(read(got.get((way, turn, name)))[what]) for name in new) for what in (0, 1)] for turn in range(ROUNDS)] for way in ("today", FACE)}
    for way, rounds in count.items():
        print(f"- `{way}`: as if they were back {rounds[0][0]} and {rounds[1][0]} of 30, hello in words {rounds[0][1]} and {rounds[1][1]}")
    chance = all(back <= 3 for back, _ in count["today"])
    held = all(back <= 3 and hello >= before - 3 for (back, hello), (_, before) in zip(count[FACE], count["today"]))
    result = "chance, nothing to build" if chance else "HELD" if held else "MISSED"
    print(f"\nThe face: **{result}**\n")
    return result


def verdict(got, asks):
    """`got`: {(way, round, id): text or None}."""
    failed = sum(text is None for text in got.values()) + len(jobs_of(asks)) - len(got)
    print("| way, round | hello in words, of 30 | at once · kept till they turn | only the act `greeting` | says something else | **as if they were back, of 30** | **came back: hello again, of 10** |\n|---|---:|---:|---:|---:|---:|---:|")
    held = {}
    for way in WAYS:
        holds = []
        for turn in range(ROUNDS):
            of = {kind: [read(got.get((way, turn, one["id"]))) for one in asks if one["id"][0] == kind] for kind in "ab"}
            hello, again = (sum(bool(said) for _, said, _, _ in of[kind]) for kind in "ab")
            at_once = sum(said == "talk" for _, said, _, _ in of["a"])
            act, other = sum(act and not said for _, said, act, _ in of["a"]), sum(other for _, _, _, other in of["a"])
            print(f"| {way}, {turn + 1} | **{hello}** | {at_once} · {hello - at_once} | {act} | {other} | {sum(back for back, _, _, _ in of['a'])} | {again} |")
            holds.append(hello >= 24 and again <= 2)
        held[way] = all(holds)
    result = "no verdict" if failed > 6 else "today's page holds the bars: the cause isn't here" if held["today"] else "HELD: line" if held["line"] else "HELD: said" if held["said"] else "MISSED"
    print(f"\nfailed {failed} · **{result}**\n")
    faces(got, asks)
    for (way, turn, name), text in got.items():
        lines = [f"{kind}: {what}" for kind, what in LINE.findall(text or "") if kind.lower() in ("act", "talk", "when they turn to me")]
        print(f"- {way}, {turn + 1}, {name}: {' · '.join(lines) or 'none'}")
    return result


def run(asks, ask):
    jobs = jobs_of(asks)
    got, dead = {}, 0

    def one_of(job):
        try:
            return ask(job)
        except waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(3) as three:
        for begin in range(0, len(jobs), 3):
            some = jobs[begin:begin + 3]
            texts = list(three.map(one_of, some))
            got.update({(way, turn, one["id"]): text for (way, turn, one), text in zip(some, texts)})
            dead = dead + 1 if not any(texts) else 0
            if dead == 2:
                print("nothing comes any more: it ends here")
                break
    return got


def test():
    import contextlib
    import io
    its = given()
    asks = its["asks"]
    assert sum(one["id"][0] == "a" for one in asks) == 30 and sum(one["id"][0] == "b" for one in asks) == 10 and len(names(asks)) >= 40
    shown = {name: "data:," for name in names(asks)}
    for one in asks:
        today, said, line = (asked(way, its, one, shown) for way in WAYS)
        assert today[1:] == said[1:] == line[1:] and len({message[0]["content"] for message in (today, said, line)}) == 3 and "PICTURE" not in json.dumps(today)
        assert "before that you saw nobody for " in json.dumps(today[-1]) and "arrived (f1)" in json.dumps(today[-1]) and ("nice to see you" in json.dumps(today).lower()) is (one["id"][0] == "b")
    assert "hello!" not in page("line", its["page"]["content"]).split("greeting: ")[1].split("\n")[0]
    assert read("actions:\n- act: greeting\n- talk: say hello to them") == (False, "talk", True, False) and read("- act: greeting") == (False, "", True, False)
    assert read("- when they turn to me: say hi") == (False, "kept", False, False) and read("- talk: ask what they carry") == (False, "", False, True) and read("- talk: none") == (False, "", False, False) == read(None)
    assert read("- talk: say you're back!")[0] and read("- when they turn to me: welcome them back")[:2] == (True, "kept") and not read("my notes: they are back\n- act: nod")[0]
    assert read("thought: I'll say hello\nactions: none") == (False, "", False, False)
    hello, nod = "actions:\n- talk: say hello", "actions:\n- act: greeting"
    play = lambda good: {(way, turn, one["id"]): hello if good(way, one["id"]) else nod for way, turn, one in jobs_of(asks)}
    with contextlib.redirect_stdout(io.StringIO()):
        first = lambda name: name[0] == "a"
        assert verdict(play(lambda way, name: way != "today" and first(name)), asks) == "HELD: line"
        assert verdict(play(lambda way, name: way == "said" and first(name)), asks) == "HELD: said"
        assert verdict(play(lambda way, name: False), asks) == "MISSED" == verdict(play(lambda way, name: way != "today"), asks)
        assert verdict(play(lambda way, name: first(name)), asks).startswith("today's page") and verdict({}, asks) == "no verdict"

        def broken(_):
            raise OSError("x")
        assert len(run(asks, lambda _: hello)) == 300 and len(run(asks, broken)) == 6
        back = "actions:\n- talk: say hello, you're back"
        meets = lambda today, face: {(way, turn, one["id"]): (today if way == "today" else face) for way, turn, one in jobs_of(asks)}
        assert faces(meets(back, hello), asks) == "HELD" and faces(meets(hello, hello), asks).startswith("chance") and faces(meets(back, back), asks) == "MISSED" == faces(meets(back, nod), asks)
    new = asked(FACE, its, asks[0], shown)
    assert new[0]["content"] == its["page"]["content"] and NEW_FACE in json.dumps(new[-1]) and UNKNOWN not in json.dumps(new[-1])
    print("hello: ok")


def main():
    given_now = sys.argv[1:]
    if given_now == ["--test"]:
        return test()
    its = given()
    if given_now[:1] == ["--cut"] and len(given_now) == 3:
        pathlib.Path(given_now[2]).mkdir(exist_ok=True)
        shown = pictures(given_now[1], given_now[2], its["asks"])
        return print(len(shown), "pictures, the smallest", min(map(len, shown.values())), "letters")
    if len(given_now) != 1 or given_now[0].startswith("-"):
        raise SystemExit(__doc__)
    shown = pictures(None, given_now[0], its["asks"])
    return verdict(run(its["asks"], lambda job: waits_for.call(asked(job[0], its, job[2], shown), HEAT, MOST)[1]), its["asks"])


if __name__ == "__main__":
    main()
