#!/usr/bin/env python3
"""Who was it: the face alone, the voice alone, and both, over the questions of asked.tsv (faces.tsv, voices.tsv), and once more over Hear 2's own 180 (twelve.tsv, faces-twelve.tsv) where those are there.

    python3 -I both.py            the tables, from the numbers that lie beside it
    python3 -I both.py --test

**How it's decided, written before any of the face's numbers was there and before the voice's were opened:**
- **A half names somebody** if the nearest of the four is at least as near as its line, and nearer than the second by its lead. Else it's not sure.
- **Each half's line and lead** are set on ES2002 and IS1000 alone (80 questions and 40 strangers), each by itself and both by this one rule: of those by which at most 1 of 50 is a wrong name and at most 1 of 20 strangers gets one, the pair with the most right names; of pairs as good the stricter one.
- **Put right after a first run, in which the face named 3 of 120:** in ES2002's third meeting people change seats, so that 33 of the 120 questions for setting had somebody else's face under a right voice (`not-them.tsv`). The face's line is set without those. Nothing of the questions that count was changed, nor any rule.
- **Both:** do both name the same one, or does one name somebody and the other isn't sure, that's the name. Do they name two, it's not sure. No weight and no number for it.
- **Over Hear 2's own 180** the voice has his line, set on nine other groups, and the face the one set here."""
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


BARS = ((lambda of: of["right"] * 10 >= of["of"] * 9), (lambda of: of["wrong"] * 50 <= of["of"]), (lambda of: of["named"] * 20 <= of["strangers"]))


def table(each, kinds):
    """each: {way: [(said, right)]}, kinds: what length each question has"""
    print("| | right name | wrong name | not sure | a stranger given a name | the three bars |\n|---|---:|---:|---:|---:|---|")
    for way, answers in each.items():
        of = told(answers)
        print(f"| **{way}** | {of['right']} of {of['of']} | {of['wrong']} | {of['unsure']} | {of['named']} of {of['strangers']} | {' · '.join('HELD' if bar(of) else 'MISSED' for bar in BARS)} |")
        for kind in ("under 1.2 s", "to 3 s", "longer"):
            of = told([one for one, its in zip(answers, kinds) if its == kind])
            print(f"| … {kind} | {of['right']} of {of['of']} | {of['wrong']} | {of['unsure']} | {of['named']} of {of['strangers']} | |")
    alone = min(told(each[way])["unsure"] for way in ("face", "voice"))
    print(f"\nThey name two different ones {sum(None not in (f, v) and f != v for (f, _), (v, _) in zip(each['face'], each['voice']))} times. Not sure: {told(each['both'])['unsure']} with both for {alone} with the better one alone; the bar was {alone * 2 / 3:.1f}.")


LAMP = .45  # by the laptop team's reading of `pai-eyes` (8304476398): one look, this near, no lead over the second; the name is held then


def by_the_lamps_line(part, right, kept):
    """The face alone as the lamp goes by it: each look by itself, and the first one that gives a name."""
    looks = {}
    for row in rows(part):
        looks.setdefault((row["question"], row["introduced"]), []).append([float(row[f"near{n}"]) for n in "1234"])
    for long in ("60", "10"):
        first, each = [], []
        for question, who in right.items():
            names_ = []
            for near_ in looks.get((question, long), []):
                best = max(range(4), key=near_.__getitem__)
                names_.append(kept[question][best] if near_[best] >= LAMP else None)
            each += [(said, who) for said in names_]
            first.append((next((said for said in names_ if said), None), who))
        for what, answers in (("the first look that gives a name", first), ("each look by itself", each)):
            of = told(answers)
            print(f"| {part[6:-4] or 'asked'}, {long} s, {what} | {of['right']} of {of['of']} | {of['wrong']} | {of['unsure']} | {of['named']} of {of['strangers']} |")


def length(begins, ends):
    took = float(ends) - float(begins)
    return "under 1.2 s" if took < 1.2 else "to 3 s" if took < 3 else "longer"


def main():
    asked = rows("asked.tsv")
    right = {row["question"]: None if row["right"] == "stranger" else row["right"] for row in asked}
    halves = {way: {(row["question"], row["introduced"]): near(row, "near") for row in rows(name)} for way, name in (("face", "faces.tsv"), ("voice", "voices.tsv"))}
    others = {row["question"] for row in rows("not-them.tsv")}
    if (HERE / "looks.tsv").exists() and (HERE / "looks-twelve.tsv").exists():
        print(f"\n## The face alone by the lamp's own line, {LAMP}, one look\n\n| | right name | wrong name | not sure | a stranger given a name |\n|---|---:|---:|---:|---:|")
        table_of = lambda name: {row["question"]: [row[f"person{n}"] for n in "1234"] for row in rows(name)}  # noqa: E731
        by_the_lamps_line("looks.tsv", {row["question"]: right[row["question"]] for row in asked if row["for"] == "counted"}, table_of("faces.tsv"))
        its = {f"{row['group']} {row['asked_in']} {row['from_s']} {row['who']}": None if row["stranger"] == "1" else row["who"] for row in rows("twelve.tsv")}
        by_the_lamps_line("looks-twelve.tsv", its, table_of("faces-twelve.tsv"))
    for long in ("60", "10"):
        setting, counted = ([row for row in asked if row["for"] == part] for part in ("setting", "counted"))
        lines = {way: line_of([(of[row["question"], long], right[row["question"]]) for row in setting if way == "voice" or row["question"] not in others]) for way, of in halves.items()}
        setting = [row for row in setting if row["question"] not in others]
        for name, questions in (("the groups it's set on", setting), ("**the three that count**", counted)):
            each = {way: [(names(of[row["question"], long], *lines[way]), right[row["question"]]) for row in questions] for way, of in halves.items()}
            each["both"] = [(together(face, voice), its) for (face, its), (voice, _) in zip(each["face"], each["voice"])]
            print(f"\n## Introduced with {long} s, {name}: {len(questions)} questions. Line and lead: " + ", ".join(f"{way} {line:g} and {lead:g}" for way, (line, lead) in lines.items()) + "\n")
            table(each, [length(row["begins"], row["ends"]) for row in questions])
        if not (HERE / "faces-twelve.tsv").exists():
            continue
        faces, each, kinds = {(row["question"], row["introduced"]): row for row in rows("faces-twelve.tsv")}, {"face": [], "voice": [], "both": []}, []
        for row in rows("twelve.tsv"):
            if row["introduced"] != long:
                continue
            face = names(near(faces[f"{row['group']} {row['asked_in']} {row['from_s']} {row['who']}", long], "near"), *lines["face"])
            voice, its = names(near(row, "likeness"), float(row["line"]), float(row["lead"])), None if row["stranger"] == "1" else row["who"]
            for way, said in (("face", face), ("voice", voice), ("both", together(face, voice))):
                each[way].append((said, its))
            kinds.append(length(row["from_s"], row["to_s"]))
        print(f"\n## Introduced with {long} s, Hear 2's own {len(kinds)} questions about the same twelve\n")
        table(each, kinds)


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
