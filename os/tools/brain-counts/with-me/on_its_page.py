#!/usr/bin/env python3
"""Four in five of what a friend still knows an hour after a film are things that were said, and half a lively talk has left the talk's reach after four minutes (Builder 4, 8294035233 on #13470, 2 January). The thinking keeps a page of what was, and the talk is never told of it. Is the talk on it?

    python3 -B on_its_page.py --film "2027-01-02 04:45" "2027-01-02 05:15" RECORD --film BEGIN END RECORD...      # two films at least: each is the other's chance
    python3 -B on_its_page.py --test
    RECORD: the folder with the day's record (day.*.jsonl, packed or not). By the record alone: no model is asked, no word is printed

**A line stands somewhere** if a word of it does, of five letters and more, no everyday word and none of the lamp's own opening. *By the word, so what is told in other words is missed.* Lines are those its thoughts of the film were told as heard.
**Looked at, as the film's last whole thought was asked:** the page of what was · the history behind it, the thinking's own list · every `note` that it wrote in the film, which is the one of the three that the talk is told of. *By chance:* the other films' lines held against the same.
The film's older half and its newer one apart: whoever asks an hour later asks of what is old.

**Said on 2 January, 7:02, before any run (8294207845), by the older half, chance taken off:** the page has a word of at least half of the lines: **the way is enough,** the talk needs only to be told it · under a fifth: **the page is the wrong thing** to hand over · between: neither.
**Read, 2 January, 7:18 (tests-9674, 8294492757):** of the older half's lines the page has a word of 54 in 100 on S+B, 50 on train 7, 30 in the meeting; by chance 2, 0, 2. *And the bar was the wrong one:* two blind readers found 6 of the film's 26 moments on S+B's page. A word of a line on it isn't enough to know what was said.
*It can't say* whether a word on the page would be enough to answer from, nor how old the page's own lines are after a day."""
import contextlib, datetime, io, json, pathlib, re, sys, tempfile  # noqa: E401

from with_me import ZONE, of, rows, told

HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
LINE = re.compile(r'"words":"((?:[^"\\]|\\.)*)"')
PAGE = re.compile(r"^Your page of what was(?:, from [^\n]*)?:\n(.*)\Z", re.M | re.S)
# As the program reads it (`record::parse`): behind a dash, without one, or right behind "actions:".
NOTE = re.compile(r"^(?:actions: *)?[-* ]*note: *(.+)$", re.M)
EVERYDAY = set("about after again always around because before being could didnt doesnt doing every first going gonna hello little maybe might never other people please really right should since something still thank thanks their there these thing "
               "things think those today would where which while yeah youre whats thats theyre wasnt isnt havent nothing anything everything without through under until".split())
PLACES = ("the page", "the history behind it", "a note, which the talk is told", "any of the three")


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{5,}", text.lower().replace("'", "").replace("\u2019", "")) if word not in EVERYDAY}


def film(folder, since, until):
    """{lines: [(ms, words)], page, history, notes, thoughts} as the last whole thought of it was asked; None without one"""
    parts, asked, lines, notes, last, thoughts = {}, {}, [], [], None, 0
    for row in rows(folder):
        facts = row.get("facts") or {}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if messages and None not in messages:
                asked[row["id"]] = row["at_ms"], messages
        elif row.get("what") == "answered" and row.get("id") in asked and facts.get("ended") == "whole":
            at, messages = asked.pop(row["id"])
            thoughts += 1
            page = PAGE.search(messages[0])
            opening = words(messages[0][:page.start()] if page else messages[0])
            part = HEARD.search(messages[-1])
            lines += [(at, its) for its in (words(line) - opening for line in LINE.findall(part[1] if part else "")) if its]
            notes += NOTE.findall(of(row, "words", "text") or "")
            last = page[1] if page else "", "\n".join(messages[1:-1])
    return last and {"lines": lines, "page": last[0], "history": last[1], "notes": notes, "thoughts": thoughts, "half": (since + until) // 2}


def stands(lines, one):
    """Of 100 of these lines, how many have a word in each of PLACES."""
    there = [words(one["page"]), words(one["history"]), words("\n".join(one["notes"]))]
    there.append(set().union(*there))
    return [100 * sum(bool(line & its) for line in lines) / max(1, len(lines)) for its in there]


def tell(films):
    """films: [(name, film)]; what the older half says of the page, for each"""
    out = []
    for name, one in films:
        old, new = ([line for at, line in one["lines"] if (at < one["half"]) is older] for older in (True, False))
        mine = set().union(*(line for _, line in one["lines"])) if one["lines"] else set()
        others = [line - mine for other, its in films if its is not one for _, line in its["lines"] if line - mine]
        of_old, of_new, chance = (stands(some, one) for some in (old, new, others))
        print(f"**{name}:** {one['thoughts']} thoughts, {len(one['lines'])} lines with a word of their own, {len(one['notes'])} notes, a page of {len(one['page'].split())} words\n\n"
              f"| of 100 lines, a word stands on | older half, {len(old)} | newer half, {len(new)} | another film's, by chance |\n|---|---:|---:|---:|")
        for place, *each in zip(PLACES, of_old, of_new, chance):
            print(f"| {place} | " + " | ".join(f"{share:.0f}" for share in each) + " |")
        net = of_old[0] - chance[0]
        said = "no verdict: too few lines" if len(old) < 10 else "no page was written yet" if not one["page"] else "the way is enough" if net >= 50 else "the page is the wrong thing" if net < 20 else "neither"
        print(f"\nThe older half on the page, chance taken off: {net:.0f} of 100: **{said}**\n")
        out.append(said)
    return out


def test():
    def record(folder, topics, page, note):
        out = []
        for n, topic in enumerate(topics):
            system = "You are a lamp. Your light is warm.\n\n" + (f"Your page of what was, from 04:45 to 05:00:\n{page}" if page else "")
            messages = [{"role": "system", "content": system}, {"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(topics[max(0, n - 3):n])},
                        {"role": "user", "content": f'A new moment.\nHeard since the last moment:\n  - {{"ago":"2 s ago","words":"they spoke about the {topic} SECRET"}}\nYour picture is attached.'}]
            out += [{"what": "asked", "by": "stream", "id": f"r-{n}", "at_ms": n * 1_000, "facts": {"cause": "change"}, "words": {"messages": messages}},
                    {"what": "answered", "by": "stream", "id": f"r-{n}", "at_ms": n * 1_000 + 1, "facts": {"ended": "whole"}, "words": {"text": f"seeing: x\nactions:\n- note: today: {note}" if n == 3 else "seeing: x\nactions: none"}}]
        pathlib.Path(folder, "day.0.jsonl").write_text("\n".join(map(json.dumps, out)))
        return film(folder, 0, len(topics) * 1_000)
    names = ["casablanca", "popcorn", "director", "orchestra", "umbrella", "lantern", "mountain", "harbour", "violin", "cathedral", "sandwich", "elephant"]
    first = [f"{name}{n}".replace("0", "zero").replace("1", "uno") for n in (0, 1) for name in names]
    second = [name[::-1] for name in first]
    everyday = lambda text: re.sub(r"\bspoke\b|\bSECRET\b", "", text)  # noqa: E731
    global words
    plain, words = words, lambda text: plain(everyday(text))
    try:
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b, tempfile.TemporaryDirectory() as c, contextlib.redirect_stdout(io.StringIO()) as shown:
            whole = record(a, first, "They spoke of " + ", ".join(first[:12]), first[0])
            thin = record(b, second, "Somebody sat there and talked.", "a quiet evening")
            none = record(c, [name + "xy" for name in first], "", "nothing much")
            assert len(whole["lines"]) == 24 and whole["page"].startswith("They spoke of") and len(whole["notes"]) == 1, whole
            old = [line for at, line in whole["lines"] if at < whole["half"]]
            # All of the older half on the page, the last three in the history, one in a note; none of it by chance.
            assert stands(old, whole)[0] == 100 and stands(old, whole)[2] == 100 / 12 and stands([line for _, line in thin["lines"]], whole)[0] == 0
            assert tell([("whole", whole), ("thin", thin), ("none", none)]) == ["the way is enough", "the page is the wrong thing", "no page was written yet"]
            assert film(a, 10**9, 10**9 + 1) is None
            assert [NOTE.findall(f"my notes: x\nactions:{text}") for text in ("\n- note: a", "\nnote: a", " note: a", "\n* note: a", "\n- act: nod")] == [["a"]] * 4 + [[]]
        assert "SECRET" not in shown.getvalue() and "casablanca" not in shown.getvalue()
    finally:
        words = plain
    print("test: green")


def main():
    given, films = sys.argv[1:], []
    if given == ["--test"]:
        return test()
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    while len(given) >= 4 and given[0] == "--film":
        one = film(given[3], ms(given[1]), ms(given[2]))
        if not one:
            sys.exit(f"NO COUNT: no whole thought from {given[1]} to {given[2]}")
        films.append((f"{given[1]} to {given[2][11:]}", one))
        given = given[4:]
    if given or len(films) < 2:
        sys.exit(__doc__)
    return tell(films)


if __name__ == "__main__":
    main()
