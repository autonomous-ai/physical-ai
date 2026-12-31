#!/usr/bin/env python3
"""A film played before the virtual lamp (`film.py`, `made-film`): what did the real programs do about each moment of its sheet, how late was each step, and where did the way end?

    film_way.py FOLDER PLAYED [PLAYED ...] [--answers OUT.jsonl]    the film's folder (`film.json`); what `run-scene.py` left of each play
    film_way.py --test

`--answers` writes the lines that `told_by_a_film.py` reads, one file for one play, so a play and a run without a lamp stand side by side in its table. **Whether a moment counts as found is said there and not here.**

**Each step in seconds behind the moment's `from`:**
- **looked:** the first look asked in the moment's time, a second early at most.
- **named:** the first look that names it, as its answer was there. That time is the script's own, the recording has none.
- **thought:** the first thought asked after that. **In it:** whether the look's own words stand in the question; "?" where they are one word, which may stand there anyway.
- **wished:** as this thought's step was there. **Heard, to:** the first and the last sound of what was said for it.
That a wish was meant for this moment nobody here can say: the words stand below the table, each with how it ended.

**The script is no eye.** `film.py` gives an answer to the first question behind the second it was made for. `off` is how far apart the two lie. So the way is OPEN, and neither the lamp's doing nor its fault, where
- it looked in time and got the answer that names it only once the moment was over, or a question went without any answer;
- the thought after it was given the script's "nothing", as our Qwen had none for that second.
**Never in time** is the lamp's own: no look was asked while the moment lasted.
**After the film's end** its last picture stands for as long as the scene goes on, and what is asked and done then counts.
**What it can't show:** the eyes. Who is there comes from the sheet, or from faces found in the pictures; the play's `cases.json` says which."""
import argparse, base64, json, math, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import told_by_a_film as told  # noqa: E402

CLOCK = "pai-sim-scene"
FILM_S = 1  # The second of the scene at which the film begins, where a play doesn't say it (`film_from_s`): the first plays of 31 December.
WANTED = ("thought/step", "mind/decision", "act/progress", "speaker/played", "voice/saying")
# How each question of the thinking's begins (`deploy/robots/lamp/thought`).
PAGES = (("this picture is what you see now. write down", "look"), ("the one you last wrote down, and the one you see now", "look"),
         ("what would a friend at this desk notice at once of somebody who is there", "them"), ("you think all day in short steps", "thought"))


def text_of(message):
    content = message.get("content") or ""
    return content if isinstance(content, str) else "\n".join(part.get("text", "") for part in content if part.get("type") == "text")


def page(body):
    asks = "\n".join(text_of(one) for one in body["messages"] if one["role"] == "system").lower()
    return next((by for words, by in PAGES if words in asks), None)


def takes_s(turn):
    """The script's own time for a whole answer."""
    return (turn.get("first_ms", 300) + turn.get("every_ms", 30) * max(0, len(turn["say"].split()) - 1)) / 1000


def recorded(name):
    """([(topic, its second of the film, payload)], a time's second)"""
    found = []
    with open(name, encoding="utf-8") as file:
        for line in file:
            if not line.endswith("\n"):
                break  # The recorder was stopped while it wrote this one.
            row = json.loads(line)
            head = row.get("header") or {}
            if head.get("clock") == CLOCK and head.get("topic"):
                found.append((head["topic"], head["at_us"], row.get("payload_b64")))
    if not found:
        raise SystemExit("NO RESULT: nothing in the recording is on the scene's clock")
    zero_us = min(at for _, at, _ in found)
    second = lambda us: (us - zero_us) / 1e6 - FILM_S  # noqa: E731
    return [(topic, second(at), json.loads(base64.b64decode(raw))) for topic, at, raw in found if topic in WANTED], second


def questions(rows, turns, second):
    """(its looks, its thoughts). `asked`, `came`: when. `at`: the second that the answer was made for, or `asked` if it's the script's own "nothing". `text`: "" where nothing answered."""
    looks, thoughts = [], []
    for row in rows:
        by = page(row["body"])
        if by is None or row.get("scene_us") is None or second(row["scene_us"]) < 0:
            continue
        asked, turn = second(row["scene_us"]), turns[row["turn"]] if row.get("turn") is not None else {}
        whole = bool(turn.get("say")) and not turn.get("silent") and turn.get("cut_after") is None and turn.get("status") is None
        made = turn["from_s"] - FILM_S if whole and turn.get("from_s") is not None else None
        one = {"by": by, "asked": asked, "at": asked if made is None else min(made, asked), "came": asked + (takes_s(turn) if whole else 0), "text": turn["say"] if whole else "", "made": made is not None}
        if by == "thought":
            one["asks"] = "\n".join(text_of(message) for message in row["body"]["messages"] if message["role"] != "system").lower()
        (thoughts if by == "thought" else looks).append(one)
    return looks, thoughts


def steps(rows, second):
    out = [{"id": step["id"], "asked": second(step["at_us"]), "at": second(step.get("seen_at_us", step["at_us"])), "came": came, "actions": step.get("actions") or []} for topic, came, step in rows if topic == "thought/step"]
    return [one for one in out if one["at"] >= 0]


def carried(rows, step, second):
    """([(wish, its last word)], first sound, last sound, words) of a step."""
    ends, says, pieces = {}, set(), {}
    mine = lambda one: one == step or str(one).startswith(step + "-")  # noqa: E731
    for topic, _, row in rows:
        if topic == "act/progress" and (mine(row["id"]) or mine(row.get("cause"))):
            ends[row["id"]] = (f"{row.get('kind')} {row.get('what')}", " ".join(str(row[key]) for key in ("status", "reason") if row.get(key)))
        if topic == "mind/decision" and mine(row.get("cause_id")):
            says |= set(row.get("says") or [])
    for topic, _, row in rows:
        if topic == "voice/saying" and row.get("of") in says:  # A piece may be told a second time.
            pieces.setdefault((row["of"], row.get("at")), row.get("words") or "")
    sound = [(second(row["start_us"]), second(row["end_us"])) for topic, _, row in rows if topic == "speaker/played" and row.get("of") in says]
    return list(ends.values()), min((one[0] for one in sound), default=None), max((one[1] for one in sound), default=None), "".join(pieces.values()).strip()


def names(moment, look):
    """What the look calls it, or None."""
    if not moment["from"] - told.EARLY_S <= look["at"] <= moment["until"]:
        return None
    return next((words for kind, words in told.finds(look["by"], look["text"]) if kind == moment["kind"] and (not moment["words"] or told.says(moment["words"], words))), None)


def way(moment, looks, thoughts, done, rows, second):
    out = {**dict.fromkeys(("looked", "off", "named", "thought", "in it", "wished", "first", "last")), "wishes": "", "done": [], "words": ""}
    ended = lambda how, **more: {**out, **more, "ended": how}  # noqa: E731
    behind = lambda at: None if at is None else max(0.0, at - moment["from"])  # noqa: E731
    looks = [one for one in looks if one["by"] == told.by_of(moment)]
    there = [one for one in looks if moment["from"] - told.EARLY_S <= one["asked"] <= moment["until"]]
    if not there:
        return ended("never in time")
    out["looked"] = behind(there[0]["asked"])
    found = next((one for one in there if names(moment, one) is not None), None)
    if found is None:
        late = any(names(moment, one) is not None for one in looks)
        return ended("OPEN, the script names it only after it was over" if late else "OPEN, a look had no answer" if any(not told.readable(one["by"], one["text"]) for one in there) else "looked at, not named")
    out.update(named=behind(found["came"]), off=found["asked"] - found["at"])
    after = next((one for one in thoughts if one["asked"] >= found["came"]), None)
    if after is None:
        return ended("no thought after it")
    # Of a danger the thinking is told what may come next, of anything else what stands behind "new," or "came,".
    said = told.parsed(found["text"]).get("next", "") if moment["kind"] == "danger" else re.sub(r"^\W*\w+\W+", "", names(moment, found)) if found["by"] == "look" else ""
    said = said.strip(" .*").lower()
    out.update(thought=behind(after["asked"]), **{"in it": "?" if len(said.split()) < 2 else "yes" if said in after["asks"] else "no"})
    step = next((one for one in done if abs(one["asked"] - after["asked"]) <= 0.1), None)
    if step is None:
        return ended("the thought was let go")
    out["wished"] = behind(step["came"])
    if not step["actions"]:
        return ended("wished nothing" if after["made"] else "OPEN, the script had no thought for it")
    ends, first, last, words = carried(rows, step["id"], second)
    out.update(wishes="; ".join(f"{one['kind']}: {one.get('what', '')}" for one in step["actions"]), done=ends, words=words, first=behind(first), last=behind(last))
    if not ends:
        return ended("wished, and nothing began")
    if first is None and any(one["kind"] == "talk" for one in step["actions"]):
        return ended("a word was wished and none heard")
    return ended("to its end" if all(end == "done" for _, end in ends) else "not all of it done")


def as_answers(film, long_s, looks, thoughts, done):
    """What `told_by_a_film.py` reads. Past the film's end its last picture stands, so that is the one looked at."""
    row = lambda one, text: {"film": film, "at": round(min(one["at"], long_s), 2), "came": round(one["came"], 2), "by": one.get("by", "thought"), "text": text}  # noqa: E731
    return [{"film": film, "long": long_s}] + [row(one, one["text"]) for one in looks] + [row(one, "actions:" + ("".join(f"\n- {act['kind']}: {act.get('what', '')}" for act in one["actions"]) or " none")) for one in done]


def played(folder, play, answers=None, out=print):
    global FILM_S
    with open(os.path.join(folder, "film.json"), encoding="utf-8") as file:
        film = json.load(file)
    with open(os.path.join(play, "cases.json"), encoding="utf-8") as file:
        case = json.load(file)["cases"][0]
    FILM_S = case.get("film_from_s", 1)
    if case["film"] != film["film"]:
        raise SystemExit(f"NO RESULT: the play is of {case['film']}, the folder of {film['film']}")
    with open(os.path.join(play, "made.thought.json"), encoding="utf-8") as file:
        turns = json.load(file)["turns"]
    with open(os.path.join(play, "brain", "thought.asked.jsonl"), encoding="utf-8") as file:
        asked = [json.loads(line) for line in file if line.strip()]
    long_s, moments = film["long_s"], [{**one, "until": math.inf if one["until"] is None else one["until"]} for one in case["moments"] if one["kind"] in told.KINDS]
    rows, second = recorded(os.path.join(play, "rec.jsonl"))
    looks, thoughts = questions(asked, turns, second)
    if not any(one["asked"] <= long_s for one in looks):
        raise SystemExit("NO RESULT: no look while the film ran")
    done = steps(rows, second)
    if answers:
        with open(answers, "w", encoding="utf-8") as file:
            file.writelines(json.dumps(one, ensure_ascii=False) + "\n" for one in as_answers(film["film"], long_s, looks, thoughts, done))
    ways = [(moment, way(moment, looks, thoughts, done, rows, second)) for moment in moments]
    offs = [one["asked"] - one["at"] for one in looks if one["made"]]
    out(f"\n### {film['film']}, {long_s:g} s\n\n{len(looks)} looks, {len(offs)} of them with an answer of our Qwen's, {sum(not one['text'] for one in looks)} with none at all · {len(thoughts)} thoughts, {sum(one['made'] for one in thoughts)} with one, {len(done)} to their end"
        + (f" · an answer is of a picture up to {max(offs):.1f} s older" if offs else "") + (f" · {case['not_shown']} who came or went beside two others weren't in the scene" if case.get("not_shown") else ""))
    cell = lambda value: "–" if value is None else f"{value:.1f}" if isinstance(value, float) else str(value)  # noqa: E731
    out("\n| from | the film | friend | looked | named | off | thought | in it | wished | heard | to | the way ended |\n|---:|---|---|---:|---:|---:|---:|---|---:|---:|---:|---|")
    for moment, one in ways:
        out(f"| {moment['from']:g} | {moment['kind']}: {moment['what'].replace('|', '/')} | {moment['act']} | " + " | ".join(cell(one[key]) for key in ("looked", "named", "off", "thought", "in it", "wished", "first", "last", "ended")) + " |")
    out("")
    for moment, one in ways:
        if one["wishes"]:
            out(f"- {moment['from']:g} s: {one['wishes']} → " + ("; ".join(f"{what}: {end}" for what, end in one["done"]) or "nothing") + (f" → “{one['words']}”" if one["words"] else ""))
    return ways


def test():
    system = {by: words for words, by in PAGES}
    new, nothing = "changed: yes\nthing: new, a white mug\nwho: no\nseen: a mug", "changed: no\nseen:"
    turns = [{"from_s": 3.0, "first_ms": 1000, "every_ms": 0, "say": new}, {"again": True, "first_ms": 500, "say": nothing}, {"from_s": 4.0, "say": "actions:\n- talk: nice mug"}, {"again": True, "say": "actions: nothing"}, {"silent": True}]
    us = lambda film_s: int(round((100 + FILM_S + film_s) * 1e6))  # noqa: E731
    ask = lambda film_s, turn, by="look", last="now": {"scene_us": us(film_s), "turn": turn, "body": {"messages": [{"role": "system", "content": "You. " + system[by].capitalize() + "\nthem: actions: seen:"}, {"role": "user", "content": [{"type": "text", "text": last}, {"type": "image_url"}]}, {"role": "user", "content": "Go on."}]}}  # noqa: E731
    row = lambda topic, film_s, **payload: json.dumps({"header": {"topic": topic, "clock": CLOCK, "at_us": us(film_s)}, "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})  # noqa: E731
    step = lambda asked, came, *actions: row("thought/step", came, id="t-1", at_us=us(asked), seen_at_us=us(asked - 0.2), actions=[{"kind": kind, "what": what} for kind, what in actions])  # noqa: E731
    act = lambda film_s, status, of="t-1", **more: row("act/progress", film_s, id=of + "-0", cause=of, kind="speech", what="talk", status=status, **more)  # noqa: E731
    heard = [row("mind/decision", 5.5, id="d-1", cause_id="t-1-0", says=["d-1-s1"]), act(5.5, "started"), row("speaker/played", 6, of="d-1-s1", start_us=us(6), end_us=us(7)), row("speaker/played", 7, of="d-1-s1", start_us=us(7), end_us=us(8)),
             row("speaker/played", 6, of="other", start_us=us(1), end_us=us(20)), *[row("voice/saying", 6, of="d-1-s1", at=at, words=words) for at, words in ((0, "Nice "), (5, "mug!"), (0, "Nice "))]]
    talk, mug = ("talk", "nice mug"), {"from": 2.0, "until": 20.0, "kind": "new", "act": "either", "what": "a mug", "words": ["mug"]}

    with tempfile.TemporaryDirectory() as folder:
        def play(asked, rows=(), moments=(mug,), film="cup"):
            os.makedirs(os.path.join(folder, "brain"), exist_ok=True)
            for name, text in (("film.json", json.dumps({"film": "cup", "long_s": 30.0})), ("cases.json", json.dumps({"cases": [{"film": film, "not_shown": 0, "moments": moments}]})), ("made.thought.json", json.dumps({"turns": turns})),
                               ("brain/thought.asked.jsonl", "\n".join(map(json.dumps, asked)) + "\n"), ("rec.jsonl", "\n".join([row("body/now", -FILM_S), *rows]) + '\n{"cut off')):
                with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                    file.write(text)
            printed = []
            ways = played(folder, folder, os.path.join(folder, "out.jsonl"), printed.append)
            return ways[0][1] if ways else None, "\n".join(printed)

        look, thought = ask(3, 0), ask(4.5, 2, "thought", "Just now: new there, a white mug.")
        one, printed = play([ask(1.5, 1), look, thought], [step(4.5, 5.3, talk), *heard, act(8, "done")])
        for key, value in (("looked", 0), ("named", 2), ("off", 1), ("thought", 2.5), ("wished", 3.3), ("first", 4), ("last", 6)):
            assert abs(one[key] - value) < 1e-6, (key, one)
        assert (one["in it"], one["ended"], one["words"]) == ("yes", "to its end", "Nice mug!") and "“Nice mug!”" in printed
        # The same play by the reader of films without a lamp: found, just as late.
        answers, longs = told.read(os.path.join(folder, "out.jsonl"))
        got, made_up, _ = told.judged([mug], answers["cup"])
        assert dict(longs) == {"cup": 30.0} and abs(got[0]["found"] - 2) < 1e-6 and abs(got[0]["did"][0] - 3.3) < 1e-6 and not made_up
        for want, asked, rows in (
                ("not all of it done", [look, thought], [step(4.5, 5.3, talk), *heard, act(8, "failed", reason="cut")]), ("a word was wished and none heard", [look, thought], [step(4.5, 5.3, talk), act(8, "done")]),
                ("wished, and nothing began", [look, thought], [step(4.5, 5.3, talk), act(8, "done", of="t-11")]), ("to its end", [look, thought], [step(4.5, 5.3, ("light", "warmer")), act(8, "done")]),
                ("wished nothing", [look, thought], [step(4.5, 5.3)]), ("OPEN, the script had no thought for it", [look, ask(4.5, 3, "thought")], [step(4.5, 5.3)]), ("the thought was let go", [look, thought], []),
                ("no thought after it", [look, ask(3.5, 3, "thought")], []), ("looked at, not named", [ask(3, 1)], []), ("OPEN, a look had no answer", [ask(3, None)], []), ("OPEN, a look had no answer", [ask(3, 4)], []),
                ("never in time", [ask(0.5, 1), ask(21, 0)], []), ("OPEN, the script names it only after it was over", [ask(2.5, 1), ask(21, 0)], [])):
            assert play(asked, rows)[0]["ended"] == want, (want, play(asked, rows)[0])
        assert play([look, ask(4.5, 2, "thought", "Nothing new.")], [step(4.5, 5.3, talk)])[0]["in it"] == "no"
        turns.append({"from_s": 3.0, "say": "changed: yes\nthing: new, a candle\nseen: x\nnext: The curtain burns.\nhurt: badly, who sits there"})
        danger = {**mug, "kind": "danger", "words": ["curtain"]}
        assert play([ask(3, 5), ask(4.5, 2, "thought", "May well happen: the curtain burns. Somebody")], [step(4.5, 5.3)], (danger,))[0]["in it"] == "yes"
        # The last picture stands: what happened just before the end is thought of behind it.
        turns.append({"from_s": 30.5, "first_ms": 1000, "every_ms": 0, "say": new})
        last = {**mug, "from": 29.0, "until": None}
        one, _ = play([ask(29.8, 6), ask(31.5, 2, "thought", "new there, a white mug")], [step(31.5, 32.5, ("light", "warmer")), act(33, "done")], (last,))
        assert abs(one["named"] - 1.8) < 1e-6 and abs(one["wished"] - 3.5) < 1e-6 and one["ended"] == "to its end", one
        answers, _ = told.read(os.path.join(folder, "out.jsonl"))
        assert max(row["at"] for row in answers["cup"]) == 30.0 and told.judged([{**last, "until": math.inf}], answers["cup"])[0][0]["did"]
        assert play([look], moments=())[0] is None and play([look], moments=({**mug, "until": None},))[0]["named"] == 2.0
        for wrong in (lambda: play([look], film="book"), lambda: play([ask(40, 0)])):
            try:
                wrong()
            except SystemExit as error:
                assert "NO RESULT" in str(error)
            else:
                raise AssertionError("no result was wanted")
    # Our pages still begin so, and each is told from the others.
    pages = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../deploy/robots/lamp/thought")
    for name, by in (("describe.md", "look"), ("describe-again.md", "look"), ("them.md", "them"), ("steps.md", "thought")):
        with open(os.path.join(pages, name), encoding="utf-8") as file:
            assert page({"messages": [{"role": "system", "content": file.read()}]}) == by, name
    assert page({"messages": [{"role": "system", "content": "these are your skills"}]}) is None
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    parser = argparse.ArgumentParser()
    parser.add_argument("folder")
    parser.add_argument("plays", nargs="+")
    parser.add_argument("--answers")
    given = parser.parse_args()
    if given.answers and len(given.plays) > 1:
        parser.error("--answers is of one play")
    for play in given.plays:
        played(given.folder, play, given.answers)


if __name__ == "__main__":
    main()
