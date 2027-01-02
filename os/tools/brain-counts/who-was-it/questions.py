#!/usr/bin/env python3
"""Who was it, by face and voice? (8303808966, the page on #13470, 2 January). Who is introduced with which seconds, and who is asked about: written once, by the corpus' own notes alone, for the voice's half and the face's.

    python3 -I questions.py AMI_ZIP        writes introduced.tsv and asked.tsv beside it; the same every time
    python3 -I questions.py --test         holds the two against what the page promises

AMI_ZIP is `ami_public_manual_1.6.2.zip` of the AMI Meeting Corpus (CC BY 4.0). Every one of these people agreed to be filmed for it; they stand here by the corpus' own numbers.

- **Groups:** ES2011, IS1008, TS3004 are counted. ES2002 and IS1000 are only there to set where "not sure" begins, before anybody looks at the others.
- **Introduced** in a group's first meeting: the first 10 s and the first 60 s of what somebody says while others talk for a fifth of it at most, in pieces of 1 s and more. Who says less than that in the whole meeting is introduced with what there is, and it stands here.
- **Asked about** in its third: ten sentences each, three under 1.2 s, three to 3 s, four longer, over which others talk for a fifth at most (`others_in_it`; more only for somebody who says too little), spread over the meeting and drawn by lot.
- **Strangers:** five other sentences of each, asked beside a group that they aren't in. Nobody at that table was ever told of them."""
import pathlib, random, re, sys, zipfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
COUNTED, SETTING = ("ES2011", "IS1008", "TS3004"), ("ES2002", "IS1000")
KINDS = (("short", .4, 1.2, 3), ("middle", 1.2, 3, 3), ("long", 3, 12, 4))
FIRST, THIRD = "a", "c"


def people(notes, meeting):
    """{person: (agent, camera)}"""
    block = re.search(rf'<meeting [^>]*observation="{meeting}".*?</meeting>', notes.read("corpusResources/meetings.xml").decode("latin1"), re.S)[0]
    out = {}
    for tag in re.findall(r"<speaker [^>]*>", block):
        of = dict(re.findall(r'([\w:]+)="([^"]*)"', tag))
        out[of["global_name"]] = (of["nxt_agent"], of["camera"])
    assert len(out) == 4, (meeting, out)
    return out


def said(notes, meeting):
    """{agent: [(begins, ends)]}, in s"""
    out = {}
    for agent in "ABCD":
        rows = []
        for tag in re.findall(r"<segment [^>]*>", notes.read(f"segments/{meeting}.{agent}.segments.xml").decode("latin1")):
            of = dict(re.findall(r'([\w:]+)="([^"]*)"', tag))
            rows.append((float(of["transcriber_start"]), float(of["transcriber_end"])))
        out[agent] = sorted(rows)
    return out


def words(notes, meeting):
    """{agent: [(begins, ends)]} of each word: a piece of talk has its speaker's pauses in it, and somebody else may speak in those."""
    return {agent: sorted((float(b), float(e)) for b, e in re.findall(r'<w [^>]*starttime="([\d.]+)" endtime="([\d.]+)"', notes.read(f"words/{meeting}.{agent}.words.xml").decode("latin1"))) for agent in "ABCD"}


def others_in(talk, agent, begins, ends):
    """How much of these seconds others talk in, as a share."""
    marks = sorted((max(b, begins), min(e, ends)) for who, rows in talk.items() if who != agent for b, e in rows if b < ends and e > begins)
    covered, upto = 0., begins
    for b, e in marks:
        covered, upto = covered + max(0., e - max(b, upto)), max(upto, e)
    return covered / (ends - begins)


def write(name, head, rows):
    (HERE / name).write_text("# AMI Meeting Corpus, CC BY 4.0; written by questions.py\n" + "\t".join(head) + "\n" + "".join("\t".join(map(str, row)) + "\n" for row in rows), encoding="utf-8")


def make(path):
    notes, introduced, asked = zipfile.ZipFile(path), [], []
    groups = {group: people(notes, group + FIRST) for group in COUNTED + SETTING}
    for group, of in groups.items():
        later = people(notes, group + THIRD)
        assert set(later) == set(of), group
        talk, spoken, draw = said(notes, group + FIRST), words(notes, group + FIRST), random.Random("who-" + group)
        for person, (agent, camera) in sorted(of.items()):
            had = 0.
            for begins, ends in talk[agent]:
                if had >= 60:
                    break
                if ends - begins >= 1 and others_in(spoken, agent, begins, ends) <= .2:
                    ends = min(ends, begins + 60 - had)
                    introduced.append((group, person, group + FIRST, agent, camera, f"{begins:.2f}", f"{ends:.2f}", f"{had:.2f}"))
                    had += ends - begins
            if had < 59.9:
                print(f"{person} of {group} says only {had:.0f} s")
            assert had >= 9, (group, person, had)
        talk, spoken = said(notes, group + THIRD), words(notes, group + THIRD)
        beside = [other for other in (COUNTED if group in COUNTED else SETTING) if other != group]
        for person, (agent, camera) in sorted(later.items()):
            for kind, least, most, many in KINDS:
                wanted = many + (2 if kind != "short" else 1)
                for limit in (.2, .5, 1):  # who says so little that there aren't enough is asked about where more is talked over
                    fit = [(b, e) for b, e in talk[agent] if least <= e - b < most and others_in(spoken, agent, b, e) <= limit]
                    if len(fit) >= wanted:
                        break
                size = len(fit) / wanted
                assert size >= 1, (group, person, kind, len(fit))
                picked = [fit[draw.randrange(int(size * n), int(size * (n + 1)))] for n in range(wanted)]
                draw.shuffle(picked)
                for n, (begins, ends) in enumerate(picked):
                    table = group if n < many else beside[draw.randrange(len(beside))]
                    asked.append((f"q{len(asked) + 1:03d}", "counted" if group in COUNTED else "setting", table, person if n < many else "stranger", person, group + THIRD, agent, camera, kind, f"{begins:.2f}", f"{ends:.2f}", f"{others_in(spoken, agent, begins, ends):.2f}"))
    write("introduced.tsv", ("group", "person", "meeting", "agent", "camera", "begins", "ends", "seconds_before"), introduced)
    write("asked.tsv", ("question", "for", "table", "right", "person", "meeting", "agent", "camera", "length", "begins", "ends", "others_in_it"), asked)
    test()


def rows(name):
    head, *lines = [line.split("\t") for line in (HERE / name).read_text(encoding="utf-8").splitlines() if not line.startswith("#")]
    return [dict(zip(head, line)) for line in lines]


def test():
    told, asked = rows("introduced.tsv"), rows("asked.tsv")
    by = {}
    for row in told:
        by.setdefault((row["group"], row["person"]), []).append(row)
    assert len(by) == 20 and all(9 <= sum(float(r["ends"]) - float(r["begins"]) for r in of) <= 60.1 for of in by.values())
    at = {person: group for group, person in by}
    for part, known, strangers in (("counted", 120, 60), ("setting", 80, 40)):
        of = [row for row in asked if row["for"] == part]
        assert sum(row["right"] != "stranger" for row in of) == known and sum(row["right"] == "stranger" for row in of) == strangers, (part, len(of))
        assert all((at[row["person"]] == row["table"]) == (row["right"] != "stranger") for row in of)
        assert {at[row["person"]] for row in of} == set(COUNTED if part == "counted" else SETTING)
    assert len({(row["meeting"], row["agent"], row["begins"]) for row in asked}) == len(asked) == 300
    print("test: green;", len(told), "pieces to introduce 20 people by,", len(asked), "questions")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else make(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
