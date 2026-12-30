#!/usr/bin/env python3
"""Lines people really said beside the test lamp on 30 Dec: does the judge know better whom each was for, once it's told whom the lines before were for?

  real_whom.py ASKS.json --test     no model: shapes, and that each end can come
  real_whom.py ASKS.json OUT.json   four short calls a line, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment.

ASKS.json holds people's words and stays on its Mac, as OUT does; what is printed is numbers and the lines' numbers. In it stands, for each line that the lamp
took by its words alone, the judge's whole question as the lamp made it that day, put together out of the record and held against the size the journal gives for
it: `off` is by how many bytes it differs (0: the same; up to 15: a word more or less of what the lamp itself was just saying). `without` is that, `told` the
same with 2745c6ac23's fact, "somebody said, to another person: …", out of the verdicts the lamp had by then, wrong ones too.
`mark`: "right" or "wrong", whether it was right to take the line, by one reader; or "let go": a line the lamp didn't take that day, of any fifty in a row or drawn by lot, and nobody need have read it.
Without those the count sees only what the fact spares, as each line in it was taken: for every one the lamp takes it lets go of many, and one in a hundred of them taken anew would outweigh a quarter spared. Only lines whose question the fact changes are asked; the others can't come out otherwise.
Our Qwen is asked, on the lamp it's the talk's model: a sign, no score.
Bars, before any call. In each of the two rounds: of the wrong ones it takes today at least a quarter fewer · of the right ones at most one fewer.
Of the lines let go, if there are twenty and more: at most one in twenty taken anew. With fewer the end says that this side isn't known.
Fewer than 10 wrong or 6 right taken today, or more than two answers missing: no verdict, as there's nothing to win or to lose."""
import json
import os
import sys
import urllib.error
import urllib.request

WORDS = ("lamp", "person", "phone", "self", "pet", "radio", "nobody")
WAYS, ROUNDS = ("without", "told"), (1, 2)


def ask(case, way, within):
    body = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": case["system"]}, {"role": "user", "content": case[way]}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        said = json.load(answer)["choices"][0]["message"].get("content") or ""
    word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.strip() else ""
    if word not in WORDS:
        raise ValueError("another word")
    return word


def verdict(cases, got):
    """got: (line's number, way, round) -> word. The table, and the end."""
    lines, ends, missing = ["| | asked | taken today, round 1 · 2 | told whom, 1 · 2 |", "|---|---:|---:|---:|"], [], 2 * 2 * len(cases) - len(got)

    def taken(some, way, turn):
        both = [case["n"] for case in some if all((case["n"], one, turn) in got for one in WAYS)]
        return sum(got[n, way, turn] == "lamp" for n in both)
    for mark, name in (("wrong", "wrong to take"), ("right", "right to take")):
        for which, some in (("", [c for c in cases if c["mark"] == mark]), (", the same to the byte", [c for c in cases if c["mark"] == mark and not c["off"]])):
            lines.append(f"| {name}{which} | {len(some)} | " + " | ".join(" · ".join(str(taken(some, way, turn)) for turn in ROUNDS) for way in WAYS) + " |")
    wrong, right = ([c for c in cases if c["mark"] == mark] for mark in ("wrong", "right"))
    for turn in ROUNDS:
        (w0, w1), (r0, r1) = ([taken(some, way, turn) for way in WAYS] for some in (wrong, right))
        ends.append("NO VERDICT" if w0 < 10 or r0 < 6 or missing > 2 else "HELD" if 4 * (w0 - w1) >= w0 and r0 - r1 <= 1 else "MISSED")
    let_go = [c for c in cases if c["mark"] == "let go"]
    anew = [sorted(c["n"] for c in let_go if got.get((c["n"], "without", turn), "lamp") != "lamp" and got.get((c["n"], "told", turn)) == "lamp") for turn in ROUNDS]
    if len(let_go) >= 20:
        ends = ["MISSED" if end == "HELD" and 20 * len(some) > len(let_go) else end for end, some in zip(ends, anew)]
    turned = {way: sorted(c["n"] for c in cases if len({got.get((c["n"], way, turn)) for turn in ROUNDS}) > 1) for way in WAYS}
    lost = sorted(c["n"] for c in right if any(got.get((c["n"], "without", t)) == "lamp" != got.get((c["n"], "told", t)) for t in ROUNDS))
    lines += ["", f"right ones lost, by number: {lost or 'none'} · another word in the second round: {({way: len(some) for way, some in turned.items()})} · missing {missing}"]
    lines.append(f"taken anew of the {len(let_go)} let go: {len(anew[0])} · {len(anew[1])}" + ("" if len(let_go) >= 20 else ", TOO FEW: what it takes anew by the fact isn't known"))
    end = "NO VERDICT" if "NO VERDICT" in ends else "HELD" if ends == ["HELD", "HELD"] else "MISSED"
    return lines + [f"rounds: {ends[0]}, {ends[1]} -> {end}"]


def test(cases):
    assert cases and all(c["without"] != c["told"] and c["off"] <= 15 and c["mark"] in ("wrong", "right", "let go") for c in cases)
    assert len({c["n"] for c in cases}) == len(cases)
    for c in cases:  # nothing but the fact differs, and the line itself comes last
        bare = c["told"]
        for to in (", to another person", ", on the phone", ", to themselves", ", to a pet", ", on a radio or a television"):
            bare = bare.replace(f"said{to}: ", "said: ")
        assert bare == c["without"] and "Just now, " in c["without"].splitlines()[-1] + c["without"].splitlines()[-2], c["n"]
    wrong, right = ([c["n"] for c in cases if c["mark"] == mark] for mark in ("wrong", "right"))

    def played(let_go=(), lost=(), never=()):
        return {(c["n"], way, t): "person" if c["n"] in never or way == "told" and c["n"] in (*let_go, *lost) else "lamp" for c in cases for way in WAYS for t in ROUNDS}
    quarter = wrong[:(len(wrong) + 3) // 4]
    for got, end in ((played(), "MISSED"), (played(quarter), "HELD"), (played(quarter[1:]), "MISSED"), (played(quarter, right[:1]), "HELD"), (played(wrong, right[:2]), "MISSED"),
                     (played(never=wrong[9:]), "NO VERDICT"), (played(quarter, never=right[5:]), "NO VERDICT")):
        assert verdict(cases, got)[-1].endswith(end), (end, verdict(cases, got))
    # Lines it let go: two of forty taken anew are borne, three aren't; of ten nobody can say.
    more = [{**cases[0], "n": f"let go {n}", "mark": "let go"} for n in range(40)]
    for many, of, end in ((2, 40, "HELD"), (3, 40, "MISSED"), (10, 10, "HELD")):
        some = [*(c for c in cases if c["mark"] != "let go"), *more[:of]]
        got = {**played(quarter), **{(c["n"], way, t): "lamp" if way == "told" and n < many else "person" for n, c in enumerate(more[:of]) for way in WAYS for t in ROUNDS}}
        told = verdict(some, got)
        assert told[-1].endswith(end) and any(line.startswith(f"taken anew of the {of} let go: {many} · {many}") for line in told), told
    one = played(quarter)
    one[quarter[0], "told", 2] = "lamp"
    assert verdict(cases, one)[-1].endswith("HELD, MISSED -> MISSED")
    assert verdict(cases, dict(list(played(quarter).items())[3:]))[-1].endswith("NO VERDICT")
    print("ok; lines", len(cases), "· wrong", len(wrong), "· right", len(right), "· let go", len(cases) - len(wrong) - len(right), "· calls", 4 * len(cases))


def main(argv):
    cases = [c for c in json.load(open(argv[0])) if c["without"] != c["told"]]
    if argv[1:] == ["--test"]:
        return test(cases)
    got, late, first, why = {}, 0, True, ""
    for turn in ROUNDS:
        for case in cases:
            for way in WAYS:
                if why:
                    break
                try:
                    got[case["n"], way, turn], late = ask(case, way, 60 if first else 20), 0
                except urllib.error.HTTPError as error:
                    why = f"refused: {error.code}"
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late += 1
                    print("left out:", case["n"], way, turn, type(error).__name__, flush=True)
                    why = "two in a row" if late == 2 else ""
                first = False
    with os.fdopen(os.open(argv[1], os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), "w") as out:
        json.dump([[*key, word] for key, word in got.items()], out)
    print(*([f"ended: {why}"] if why else []), *verdict(cases, got), sep="\n")
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
