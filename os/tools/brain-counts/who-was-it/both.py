#!/usr/bin/env python3
"""Who was it: the face alone, the voice alone, and both, over the same 180 moments (twelve.tsv, faces-twelve.tsv).

    python3 -I both.py            the tables, from the numbers that lie beside it
    python3 -I both.py --test

**How it's decided, written before the face's numbers were there:**
- **A half names somebody** if the nearest of the four is at least as near as its line, and nearer than the second by its lead. Else it's not sure. The voice's line and lead are Hear 2's, set on nine other groups.
- **The face's line and lead** are set here on ES2002 and IS1000 alone (faces.tsv, 80 questions and 40 strangers): of those by which at most 1 of 50 is a wrong name and at most 1 of 20 strangers gets one, the pair with the most right names; of pairs as good the stricter one.
- **Both:** do both name the same one, or does one name somebody and the other isn't sure, that's the name. Do they name two, it's not sure. No weight and no number for it."""
import pathlib, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
LINES, LEADS = [n / 50 for n in range(5, 46)], [n / 50 for n in range(0, 11)]


def rows(name):
    head, *lines = [line.split("\t") for line in (HERE / name).read_text(encoding="utf-8").splitlines() if not line.startswith("#")]
    return [dict(zip(head, line)) for line in lines]


def near(row, name):
    return {row[f"person{n}"]: float(row[f"{name}{n}"]) for n in "1234" if row[f"{name}{n}"] != ""}


def names(of, line, lead):
    """Who it is, or None for not sure."""
    best = sorted(of.items(), key=lambda one: -one[1])
    if not best or best[0][1] < line or (len(best) > 1 and best[0][1] - best[1][1] < lead):
        return None
    return best[0][0]


def told(answers):
    """[(said, right)] with right None for a stranger: {right, wrong, unsure, of, stranger_named, strangers}"""
    known, strangers = [one for one in answers if one[1]], [one for one in answers if not one[1]]
    return {"right": sum(said == right for said, right in known), "wrong": sum(said not in (None, right) for said, right in known), "unsure": sum(said is None for said, _ in known), "of": len(known),
            "named": sum(said is not None for said, _ in strangers), "strangers": len(strangers)}


def line_of(setting):
    """[(near, right)] of the groups it is set on: (line, lead)"""
    fit = []
    for line in LINES:
        for lead in LEADS:
            of = told([(names(one, line, lead), right) for one, right in setting])
            if of["wrong"] * 50 <= of["of"] and of["named"] * 20 <= of["strangers"]:
                fit.append((of["right"], line, lead))
    if not fit:
        sys.exit("both: no line holds the bars on the groups it is set on")
    return max(fit)[1:]


def together(face, voice):
    return face if face == voice or voice is None else voice if face is None else None


def main():
    asked = {row["question"]: row for row in rows("asked.tsv") if row["for"] == "setting"}
    faces = {(row["question"], row["introduced"]): row for row in rows("faces-twelve.tsv")}
    bars = lambda of: " · ".join(("HELD" if ok else "MISSED") for ok in (of["right"] * 10 >= of["of"] * 9, of["wrong"] * 50 <= of["of"], of["named"] * 20 <= of["strangers"]))  # noqa: E731
    for long in ("60", "10"):
        setting = [(near(row, "near"), None if asked[row["question"]]["right"] == "stranger" else asked[row["question"]]["right"]) for row in rows("faces.tsv") if row["question"] in asked and row["introduced"] == long]
        line, lead = line_of(setting)
        each, kinds, apart = {"face": [], "voice": [], "both": []}, [], 0
        for row in rows("twelve.tsv"):
            if row["introduced"] != long:
                continue
            seen = faces[f"{row['group']} {row['asked_in']} {row['from_s']} {row['who']}", long]
            face, voice = names(near(seen, "near"), line, lead), names(near(row, "likeness"), float(row["line"]), float(row["lead"]))
            right = None if row["stranger"] == "1" else row["who"]
            for way, said in (("face", face), ("voice", voice), ("both", together(face, voice))):
                each[way].append((said, right))
            apart += None not in (face, voice) and face != voice
            took = float(row["to_s"]) - float(row["from_s"])
            kinds.append("under 1.2 s" if took < 1.2 else "to 3 s" if took <= 3 else "longer")
        print(f"\n**Introduced with {long} s.** The face's line {line:g}, its lead {lead:g}, set on {len(setting)} other questions: {told([(names(one, line, lead), right) for one, right in setting])}\n")
        print("| | right name | wrong name | not sure | a stranger given a name | the three bars |\n|---|---:|---:|---:|---:|---|")
        for way, answers in each.items():
            of = told(answers)
            print(f"| **{way}** | {of['right']} of {of['of']} | {of['wrong']} | {of['unsure']} | {of['named']} of {of['strangers']} | {bars(of)} |")
            for kind in ("under 1.2 s", "to 3 s", "longer"):
                of = told([one for one, its in zip(answers, kinds) if its == kind])
                print(f"| … {kind} | {of['right']} of {of['of']} | {of['wrong']} | {of['unsure']} | {of['named']} of {of['strangers']} | |")
        alone = min(told(each[way])["unsure"] for way in ("face", "voice"))
        print(f"\nThey name two different ones {apart} times. Not sure: {told(each['both'])['unsure']} with both for {alone} with the better one alone; the bar was {alone * 2 / 3:.1f}.")


def test():
    assert names({"a": .5, "b": .3}, .4, .1) == "a" and names({"a": .5, "b": .45}, .4, .1) is None and names({"a": .3, "b": .1}, .4, .1) is None and names({}, .1, 0) is None
    assert [together(*one) for one in (("a", "a"), ("a", None), (None, "b"), ("a", "b"), (None, None))] == ["a", "a", "b", None, None]
    assert told([("a", "a"), ("b", "a"), (None, "a"), ("a", None), (None, None)]) == {"right": 1, "wrong": 1, "unsure": 1, "of": 3, "named": 1, "strangers": 2}
    made = [({"a": .7, "b": .2}, "a")] * 50 + [({"a": .35, "b": .2}, None)] * 20
    line, lead = line_of(made)
    assert .35 < line <= .7 or lead > .15, (line, lead)
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
