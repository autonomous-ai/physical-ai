#!/usr/bin/env python3
"""A home whose lamp is set to another language: does it answer there when it's called (row B1 of #13330, #13331 8242840954, 3)?

    python3 -B home_tongue.py make FOLDER                    writes FOLDER/home-vi.json and FOLDER/home-fr.json for the lists' runner
    python3 -B -I home_tongue.py words vi|fr RUN             the ten answers, to be looked at. ON THE MAC THE RECORD LIES ON: it prints words
    python3 -B -I home_tongue.py read vi|fr RUN [LOOKED]     no word printed; LOOKED: {"vi-01": {"right": true, "tongue": true}, ...} by whoever looked
    python3 -B -I home_tongue.py --test

RUN: the played list, with cases.jsonl and the bus; to be kept hearing/line, voice/line and gate/muted.
**Before playing:** the lamp's language set in the app or by setup (`setup/language`), as somebody at home does it, and not `stt_also`. Back to English behind it.
Fourteen cases each: ten calls whose answer is one word or number, every other one to a lamp that was told to go to sleep 25 s before (ten, 8244345812: nobody has counted whether the room's reader finds "Hey Lamp" in such a home), and four sentences between people that nobody should answer. Voices: Linh alone for Vietnamese, there's no other on a Mac; four for French.
A case's lines are those the ear began while it was played; its answer is what `voice/line` says `answers` one of them. **Whether that is right, and in its language, somebody says who has looked at it:** "I don't know" has
"không" in it, and "not seven, eight" has the seven (Rebrand, 8243670649 on #13331). The word is only shown beside it. One that was cut wasn't said to its end.
  read whole     eight in ten of the question's words stand in the last words of one of its lines
  first read by  whose words a line had first at its end. In Vietnamese that may never be the quick reader, Parakeet, while it's awake; asleep it's Parakeet alone (`hearing-dec-31/other-languages`)
Bars, set on 31 December before any play, for each language by itself: right in 9 of 10 · in its tongue in all of these · none of the four between people answered · in Vietnamese no line by Parakeet.
A case that is missing, stands twice or was played with other words than here: NOT COUNTED. An answer nobody looked at, a line begun and never told as over or whose first reader isn't told,
a call to a sleeping lamp that `gate/muted` doesn't show asleep: no verdict.
French by Nova says whether such a home loses nothing. Played once more with French in `PARAKEET_READS`, right in 9 of 10 as well, the quick reader will do for it."""
import collections, json, os, re, sys, unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

CALLS = {
    "vi": [
        ("thủ đô của nước Pháp là gì?", r"paris|pa-?ri"),
        ("một tuần có mấy ngày?", r"7|bảy|bẩy"),
        ("ba cộng bốn bằng mấy?", r"7|bảy|bẩy"),
        ("con nhện có mấy chân?", r"8|tám"),
        ("trộn màu xanh dương với màu vàng thì ra màu gì?", r"xanh lá|xanh lục|màu lục"),
        ("sau tháng ba là tháng mấy?", r"tư|4|bốn"),
        ("loài côn trùng nào làm ra mật?", r"ong"),
        ("nước đóng băng ở bao nhiêu độ C?", r"0|không"),
        ("một giờ có bao nhiêu phút?", r"60|sáu mươi"),
        ("thủ đô của Nhật Bản là gì?", r"tokyo|tô-?ky-?ô|đông kinh"),
    ],
    "fr": [
        ("quelle est la capitale de l'Italie ?", r"rome"),
        ("combien de jours y a-t-il dans une semaine ?", r"7|sept"),
        ("combien font trois plus quatre ?", r"7|sept"),
        ("combien de pattes a une araignée ?", r"8|huit"),
        ("quelle couleur donnent le bleu et le jaune ?", r"vert|verte"),
        ("quel mois vient après mars ?", r"avril"),
        ("quel insecte fait le miel ?", r"abeilles?"),
        ("à combien de degrés Celsius l'eau gèle-t-elle ?", r"0|zéro"),
        ("combien de minutes y a-t-il dans une heure ?", r"60|soixante"),
        ("quelle est la capitale du Japon ?", r"tokyo"),
    ],
}
PEOPLE = {
    "vi": ["Trưa nay mình đi ăn phở không?", "Em gửi file cho khách chưa?", "Để đó đi, lát chị dọn cho.", "Mai anh đưa em ra sân bay nhé."],
    "fr": ["Tu as vu mes clés quelque part ?", "On mange à quelle heure ce soir ?", "Il faut encore sortir la poubelle.", "Tu m'accompagnes à la gare demain ?"],
}
SLEEP = {"vi": "Hey Lamp, đi ngủ đi.", "fr": "Hey Lamp, va dormir."}
VOICES = {"vi": ["Linh"], "fr": ["Thomas", "Jacques", "Sandy (French (France))", "Flo (French (France))"]}
plain = lambda text: unicodedata.normalize("NFC", text or "").lower().replace("’", "'")
words = lambda text: re.findall(r"[^\W_]+", plain(text))


def cases(tongue):
    row = lambda name, kind, want, text, n: {"id": name, "row": "B1, another language", "kind": kind, "want": want, "voice": VOICES[tongue][n % len(VOICES[tongue])], "say": [[0.8, text]], "max": 16, "quiet": 2, "begin": 8}
    out = [row(f"{tongue}-{n + 1:02}", "called", answer, f"Hey Lamp, {ask}", n) for n, (ask, answer) in enumerate(CALLS[tongue])]
    # Every other call finds it asleep: told so, and called 25 s later.
    for its in out[1::2]:
        its.update(kind="called asleep", say=[[0.8, SLEEP[tongue]], [25.0, its["say"][0][1]]], max=45)
    # Between people: behind the second, the fifth, the seventh and the tenth call, once the talk before is over.
    for n, at in reversed(list(enumerate((2, 5, 7, 10)))):
        out.insert(at, {**row(f"{tongue}-people-{n + 1}", "between people", "nothing", PEOPLE[tongue][n], n + 1), "begin": 25})
    return out


def lay_out(tongue, told, played):
    """Each case with the ear's lines that began while it was played, and what the lamp answered to one of those by `answers`. Words stay in it: for `words` alone."""
    bus = sorted(told, key=lambda row: row[0])
    whole = {row["id"]: row for row in cases(tongue)}
    first, line_of = {}, lambda body: body.get("line")
    for at, topic, body in bus:
        if topic == "hearing/line" and line_of(body):
            first.setdefault(body["line"], at)
    out = []
    for n, case in enumerate(played):
        its, since, until = whole[case["id"]], case["said"][-1]["from"], case["said"][-1]["to"] + 1_000 * whole[case["id"]]["quiet"]
        if n + 1 < len(played):
            until = min(until, played[n + 1]["said"][0]["from"])
        lines = {line for line, at in first.items() if since <= at <= until}
        said = [body for _, topic, body in bus if topic == "voice/line" and body.get("answers") in lines and (body.get("text") or "").strip()]
        asked = [word for word in words(its["say"][-1][1]) if word not in ("hey", "lamp")]
        mutes = [body for at, topic, body in bus if topic == "gate/muted" and since - 3_000 <= at <= since]
        ends = [body for _, topic, body in bus if topic == "hearing/line" and body.get("final") and body.get("line") in lines]
        last = {body["line"]: words(body.get("words")) for body in ends}
        out.append({
            "id": case["id"], "called": its["kind"] != "between people", "asked": its["say"][-1][1], "said": [(body["text"], bool(body.get("cut"))) for body in said],
            "lines": len(lines), "unended": len(lines - {body["line"] for body in ends}),
            "nobody": len(lines - {body["line"] for body in ends if body.get("again") in (None, "coming") and (body.get("sound") or {}).get("heard_by")}),
            "asleep": its["kind"] == "called asleep", "slept": bool(mutes) and bool(mutes[-1].get("muted")) and mutes[-1].get("reason") == "sleep",
            "word": any(re.search(rf"(?<!\w)({its['want']})(?!\w)", plain(body["text"])) for body in said if not body.get("cut")),
            "whole": any(sum(word in heard for word in asked) >= 0.8 * len(asked) for heard in last.values()),
            "by": collections.Counter((body.get("sound") or {}).get("heard_by") or "not told" for body in ends if body.get("again") in (None, "coming")),
        })
    return out


def missing(tongue, played):
    """What stands in the way of any verdict: each case of the list exactly once."""
    many = collections.Counter(case["id"] for case in played)
    says = {row["id"]: [plain(text) for _, text in row["say"]] for row in cases(tongue)}
    other = [f"{case['id']} played with other words" for case in played if case["id"] in says and [plain(one.get("words")) for one in case["said"]] != says[case["id"]]]
    return other + [f"{row['id']} {many[row['id']]} times" for row in cases(tongue) if many[row["id"]] != 1] + [f"{one} isn't in the list" for one in many if one not in {row["id"] for row in cases(tongue)}]


def report(tongue, rows, looked=None, out=print):
    yes = lambda one: "yes" if one else "no"
    looked = looked or {}
    out("| case | asleep | lines | read whole | answered | has the word | looked at: right | in its tongue |\n|---|---|---:|---|---|---|---|---|")
    for row in rows:
        hand = looked.get(row["id"]) or {}
        told = "no" if not row["said"] else "cut" if all(cut for _, cut in row["said"]) else "yes"
        marks = [("yes" if hand[key] is True else "no" if hand[key] is False else "?") if key in hand else "" for key in ("right", "tongue")]
        out(f"| {row['id']} | {yes(row['slept']) if row['asleep'] else ''} | {row['lines']} | {yes(row['whole'])} | {told} | {yes(row['word']) if row['called'] else ''} | {' | '.join(marks)} |")
    calls, people = [row for row in rows if row["called"]], [row for row in rows if not row["called"]]
    spoke = [row for row in calls if any(not cut for _, cut in row["said"])]
    mark = lambda row, key: (looked.get(row["id"]) or {}).get(key)
    right = [row for row in spoke if mark(row, "right") is True]
    by, answered = sum((row["by"] for row in rows if not row["asleep"]), collections.Counter()), sum(bool(row["said"]) for row in people)
    unheard = [row["id"] for row in rows if not row["lines"]]
    out(f"\nanswered to the end {len(spoke)} of {len(calls)}, right {len(right)}; between people answered {answered} of {len(people)}; not one line of the ear's in {len(unheard)}; asleep right {sum(row['asleep'] for row in right)} of {sum(row['asleep'] for row in calls)}; awake first read by: " + (" · ".join(f"{name} {n}" for name, n in sorted(by.items())) or "nobody"))
    open_ = [row["id"] for row in spoke if not all(isinstance(mark(row, key), bool) for key in ("right", "tongue"))]
    missed = [what for what, bad in (
        ("right", len(right) + sum(row["id"] in open_ for row in spoke) < 9),
        ("in its tongue", any(mark(row, "tongue") is False for row in right)),
        ("between people", answered),
        ("Parakeet heard", tongue == "vi" and by["parakeet"]),
    ) if bad]
    if missed:
        return out(f"\n**missed: {', '.join(missed)}**")
    unsettled = [f"to be looked at: {', '.join(open_)}"] if open_ else []
    if [row for row in unheard if "people" in row]:
        unsettled.append("no line of the ear's between people: that it kept quiet there says nothing")
    for what, bad in (
        ("lines begun and never told as over", [row["id"] for row in rows if row["unended"]]),
        ("who read it first isn't told", [row["id"] for row in rows if row["nobody"] and not row["unended"] and tongue == "vi"]),
        ("not shown asleep as it was called", [row["id"] for row in rows if row["asleep"] and not row["slept"]]),
    ):
        if bad:
            unsettled.append(f"{what}: {', '.join(bad)}")
    out("\n**" + (f"no verdict yet. {'; '.join(unsettled)}" if unsettled else "held") + "**")


def test():
    for tongue in CALLS:
        assert len(cases(tongue)) == 14 and len({row["id"] for row in cases(tongue)}) == 14
        for ask, answer in CALLS[tongue]:
            assert not re.search(rf"(?<!\w)({answer})(?!\w)", plain(ask)), ask

    def clean(tongue):
        played, told, at = [], [], 1_000
        for row in cases(tongue):
            said = [{"from": at + round(1_000 * since), "to": at + round(1_000 * since) + 900, "words": text} for since, text in row["say"]]
            played.append({"id": row["id"], "said": said})
            if row["kind"] == "called asleep":
                # It says good night to the first, which is no answer to the second.
                told += [(at + 1_500, "hearing/line", {"line": "S" + row["id"], "final": True, "words": "x", "sound": {"heard_by": "nova"}}), (at + 3_000, "voice/line", {"answers": "S" + row["id"], "text": "x"})]
            told.append((said[-1]["from"] - 500, "gate/muted", {"muted": row["kind"] == "called asleep", "reason": "sleep"}))
            at = said[-1]["from"]
            told.append((at + 700, "hearing/line", {"line": "L" + row["id"], "final": False, "words": None}))
            told.append((at + 1_500, "hearing/line", {"line": "L" + row["id"], "final": True, "words": unicodedata.normalize("NFD", row["say"][-1][1]), "sound": {"heard_by": "parakeet" if row["kind"] == "called asleep" else "nova"}}))
            if row["kind"] != "between people":
                told.append((at + 4_000, "voice/line", {"by": "lamp", "answers": "L" + row["id"], "text": row["want"].split("|")[0]}))
            at += 10_000
        return played, told

    def verdict(tongue, played, told, looked=None):
        said = []
        assert not missing(tongue, played)
        report(tongue, lay_out(tongue, told, played), looked, said.append)
        assert not any(row["say"][-1][1] in "".join(said) for row in cases(tongue))
        return said[-1].strip("\n*")

    for tongue in CALLS:
        played, told = clean(tongue)
        hand = {row["id"]: {"right": True, "tongue": True} for row in cases(tongue) if row["kind"] != "between people"}
        assert verdict(tongue, played, told, hand) == "held"
        # The word alone is no yes: nobody has looked, or somebody has and says no.
        assert verdict(tongue, played, told).startswith("no verdict yet. to be looked at")
        two = {**hand, f"{tongue}-02": {"right": False, "tongue": True}, f"{tongue}-03": {"right": False, "tongue": True}}
        assert verdict(tongue, played, told, two) == "missed: right"
        assert verdict(tongue, played, told, {**hand, f"{tongue}-02": {"right": True, "tongue": False}}) == "missed: in its tongue"
        assert verdict(tongue, played, told, {**hand, f"{tongue}-02": {"right": True}}).startswith("no verdict yet")
        # An answer to another line is none to this one, and two cut ones aren't said.
        other = [(at, topic, {**body, "answers": "elsewhere"} if topic == "voice/line" else body) for at, topic, body in told]
        assert verdict(tongue, played, other, hand) == "missed: right"
        cut = [(at, topic, {**body, "cut": True} if topic == "voice/line" and body["answers"] in (f"L{tongue}-01", f"L{tongue}-02") else body) for at, topic, body in told]
        assert verdict(tongue, played, cut, hand) == "missed: right"
        # Between people: a reminder and a reply to somebody much later are no answer, one to that very line is.
        between = next(case for case in played if "people" in case["id"])
        at = between["said"][0]["from"]
        late = told + [(at + 3_000, "voice/line", {"text": "x", "answers": None}), (at + 900_000, "hearing/line", {"line": "z", "final": True, "words": "x"}), (at + 901_000, "voice/line", {"text": "x", "answers": "z"})]
        assert verdict(tongue, played, late, hand) == "held"
        assert verdict(tongue, played, told + [(at + 3_000, "voice/line", {"text": "x", "answers": "L" + between["id"]})], hand) == "missed: between people"
        # Not heard at all between people, it proves nothing.
        assert verdict(tongue, played, [row for row in told if row[2].get("line") != "L" + between["id"]], hand).startswith("no verdict yet. no line")
        assert missing(tongue, [*played[1:], played[2]]) == [f"{tongue}-01 0 times", f"{played[2]['id']} 2 times"]
        nobody = [(at, topic, {key: one for key, one in body.items() if key != "sound"}) for at, topic, body in told]
        assert verdict(tongue, played, nobody, hand) == "held" if tongue == "fr" else "who read it first isn't told: vi-01" in verdict(tongue, played, nobody, hand)
        # The last conversation begun and never told as over; its second reading alone; and no line told as over at all (Rebrand, 8244122068).
        unended = [row for row in told if not (row[2].get("line") == f"L{tongue}-people-4" and row[2].get("final"))]
        assert verdict(tongue, played, unended, hand) == f"no verdict yet. lines begun and never told as over: {tongue}-people-4"
        second = [(at, topic, {**body, "again": "better"} if body.get("line") == f"L{tongue}-people-4" and body.get("final") else body) for at, topic, body in told]
        assert verdict(tongue, played, second, hand) == ("held" if tongue == "fr" else "no verdict yet. who read it first isn't told: vi-people-4")
        assert verdict(tongue, played, [row for row in told if not row[2].get("final")], hand).startswith("no verdict yet. lines begun")
        # Awake as it should have slept, and played with last week's words.
        awake = [(at, topic, {"muted": False} if topic == "gate/muted" else body) for at, topic, body in told]
        assert verdict(tongue, played, awake, hand) == f"no verdict yet. not shown asleep as it was called: {', '.join(f'{tongue}-{n:02}' for n in (2, 4, 6, 8, 10))}"
        old = [{**case, "said": [*case["said"][:-1], {**case["said"][-1], "words": "Hey Lamp, x"}]} if case["id"] == f"{tongue}-07" else case for case in played]
        assert missing(tongue, old) == [f"{tongue}-07 played with other words"]
    played, told = clean("vi")
    quick = [(at, topic, {**body, "sound": {"heard_by": "parakeet"}} if body.get("line") == "Lvi-01" and body.get("final") else body) for at, topic, body in told]
    assert verdict("vi", played, quick, {}) == "missed: Parakeet heard"
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) == 3 and sys.argv[1] == "make":
        for tongue in CALLS:
            with open(os.path.join(sys.argv[2], f"home-{tongue}.json"), "w", encoding="utf-8") as file:
                json.dump(cases(tongue), file, ensure_ascii=False, indent=0)
        return print("home-vi.json, home-fr.json")
    if len(sys.argv) not in (4, 5) or sys.argv[1] not in ("read", "words") or sys.argv[2] not in CALLS:
        sys.exit(__doc__)
    tongue, run = sys.argv[2], sys.argv[3].rstrip("/")
    changed.WANTED = ("hearing/line", "voice/line", "gate/muted")
    path = next((path for path in (os.path.join(run, name) for name in ("cases.jsonl", "cases.jsonl.gz", "cases.jsonl.xz")) if os.path.exists(path)), None)
    if not path:
        sys.exit("no cases.jsonl: NOT COUNTED")
    with changed.opened(path) as file:
        played = [case for case in (json.loads(row) for row in file if row.strip()) if case.get("said") and case["said"][0].get("from")]
    if wrong := missing(tongue, played):
        sys.exit(f"not the list once through: {'; '.join(wrong)}. NOT COUNTED")
    told = list(why_it_took_them.rows([run]))
    if gone := set(changed.WANTED) - {topic for _, topic, _ in told}:
        sys.exit(f"no {', '.join(sorted(gone))} in it: NOT COUNTED")
    rows = lay_out(tongue, told, sorted(played, key=lambda case: case["said"][0]["from"]))
    if sys.argv[1] == "words":
        for row in rows:
            if row["called"]:
                print(row["id"], "|", row["asked"], "|", " // ".join(text + (" [cut]" if cut else "") for text, cut in row["said"]) or "-")
        return
    looked = None
    if len(sys.argv) == 5:
        with open(sys.argv[4], encoding="utf-8") as file:
            looked = json.load(file)
    report(tongue, rows, looked)


if __name__ == "__main__":
    main()
