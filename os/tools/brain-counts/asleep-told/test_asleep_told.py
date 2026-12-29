"""python3 test_asleep_told.py: a made-up night, as it should be and with each fault put in."""
import json, os, subprocess, sys, tempfile
import asleep_told as a

NAME, OPEN, ASLEEP = "like_its_name", (True, None), (False, "put_to_sleep")


def night(leak=False, less=False, lost=False, deaf=False, near=False, silent=False, unknown=False, follows=False, raw=False):
    out, us = [], lambda ms: ms * 1000
    gate = lambda at, is_: out.append((at, us(at), "gate/senses", {"open": is_[0], "why": is_[1]}))
    line = lambda at, id_, words, start=None, final=True: out.append(
        (at, us(at), "hearing/line", {"line": id_, "final": final, "start_us": us(start or at), **({"words": words} if words else {})}))
    name = lambda at, score: out.append((at, us(at), "name/heard", {"score": score, "ago_ms": 200, "hearing": us(at - 600)}))
    judged = lambda at, id_, open_: out.append((at, us(at), "call/verdict", {"line": id_, "settled": True, "called": {"open": open_}}))
    gate(1_000, OPEN)
    for n in range(12):
        line(2_000 + n * 10, f"before-{n}", "some words")
    gate(9_000, ASLEEP)
    # Somebody else's, surely heard: it sleeps on, and what follows is told without words.
    name(20_000, 0.95), gate(20_100, (True, NAME))
    line(20_500, "tv-1", None, 19_300, final=False), line(22_000, "tv-1", "what a day", 19_300)
    line(25_000, "tv-2", None, final=False), line(26_500, "tv-2", "and then" if leak else None, 25_000)
    judged(26_600, "tv-1", False), gate(26_700, ASLEEP)
    # A call, a breath, and the question.
    name(40_000, 0.55 if less else 0.65 if near else 0.93), gate(40_100, (True, NAME))
    line(40_500, "call", None, 39_300, final=False), line(41_000, "call", None if silent else "hey lamp", 39_300)
    out[-1][3]["words_unknown"] = unknown
    line(41_500, "asks", None, final=False)
    judged(43_000, "call", True)
    line(43_100, "asks", None if lost or silent and not follows else "what time is it", 41_500)
    gate(43_200, OPEN)
    for n in range(12):
        line(44_000 + n * 10, f"after-{n}", None if deaf else "some words")
    gate(60_000, OPEN)
    return out if raw else a.count(out)[0]


good = night()
assert (good["opened"], good["it woke"], good["it slept on"]) == (2, 1, 1), good
assert (good["lines told while it slept"], good["told without its name"], good["opened by less"]) == (2, 0, 0), good
assert (good["behind a breath"], good["lost behind a breath"]) == (1, 0), good
assert (good["awake, after"], good["awake, after, with words"], good["awake, else, with words"]) == (12, 12, 12), good
assert (good["woke, its name written"], good["woke, unsure"]) == (1, 0), good
assert (night(near=True)["opened by less"], night(near=True)["woke, unsure"]) == (0, 1)
assert night(silent=True)["woke, no word at all"] == 1
assert night(silent=True, follows=True)["woke, no word at all"] == 1, "the question behind it isn't the call"
assert night(silent=True, unknown=True)["woke, not known"] == 1
assert night(leak=True)["told without its name"] == 1
assert night(less=True)["opened by less"] == 1
assert night(lost=True)["lost behind a breath"] == 1
assert night(deaf=True)["awake, after, with words"] == 0
# Both forms of a record give the same, and no word of a line is printed.
with tempfile.TemporaryDirectory() as folder:
    said = []
    for form in ("bus", "list"):
        path = os.path.join(folder, form)
        with open(path, "w") as file:
            for at, at_us, topic, body in night(raw=True):
                row = {"topic": topic, "at_us": at_us}
                file.write((json.dumps({"t": topic, "at": at, "b": body}) if form == "list" else f"{at} {json.dumps(row)}{json.dumps(body)}") + "\n")
        run = subprocess.run([sys.executable, "-B", "asleep_told.py", "--calls", "2", path], capture_output=True, text=True, check=True)
        said.append(run.stdout.split("\n", 1)[1])
    assert said[0] == said[1] and "MISSED" not in said[0] and "what a day" not in said[0] and "opened 2 · woke 1 · of the opened, woke 1 of 2" in said[0], said
print("it says what it should, and each of the four faults is seen")
