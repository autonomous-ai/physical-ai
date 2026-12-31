#!/usr/bin/env python3
"""A home whose lamp is set to another language: does it answer there when it's called (row B1 of #13330, #13331 8242840954, 3)?

    python3 -B home_tongue.py make FOLDER           writes FOLDER/home-vi.json and FOLDER/home-fr.json for the lists' runner
    python3 -B -I home_tongue.py read vi|fr RUN     RUN: the played list, with cases.jsonl and the bus; no word printed
    python3 -B -I home_tongue.py --test

**Before playing:** the lamp's language set in the app or by setup (`setup/language`), as somebody at home does it, and not `stt_also`. Back to English behind it. To be kept: hearing/line voice/line act/progress call/verdict.
Fourteen cases each: ten calls whose answer can be told by a word, and four sentences between people that nobody should answer. Voices: Linh alone for Vietnamese, there's no other on a Mac; four for French.
Read:
  right          the answer stands in a line of the lamp's that was said to its end, before the next case begins. In a line that was cut: "cut", to be looked at by hand
  in its tongue  the lamp's line has that language's own marks or small words
  read whole     eight in ten of the question's words stand in the last words of one of the ear's lines
  who heard      lines of the room that the quick reader, Parakeet, had at their end. In Vietnamese there may be none while it's awake (`hearing-dec-31/other-languages`)
Bars, set on 31 December before any play, for each language by itself: right in 9 of 10 · in its tongue in all of these · none of the four between people answered · in Vietnamese no line by Parakeet.
French by Nova says whether such a home loses nothing. Played once more with French in `PARAKEET_READS`, right in 9 of 10 as well, the quick reader will do for it."""
import collections, json, os, re, sys, tempfile, unicodedata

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
        ("con gì làm ra mật ong?", r"ong"),
        ("nước đóng băng ở bao nhiêu độ?", r"0|không"),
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
        ("quel animal fait le miel ?", r"abeilles?"),
        ("à combien de degrés l'eau gèle-t-elle ?", r"0|zéro"),
        ("combien de minutes y a-t-il dans une heure ?", r"60|soixante"),
        ("quelle est la capitale du Japon ?", r"tokyo"),
    ],
}
PEOPLE = {
    "vi": ["Trưa nay mình đi ăn phở không?", "Em gửi file cho khách chưa?", "Để đó đi, lát chị dọn cho.", "Mai anh đưa em ra sân bay nhé."],
    "fr": ["Tu as vu mes clés quelque part ?", "On mange à quelle heure ce soir ?", "Il faut encore sortir la poubelle.", "Tu m'accompagnes à la gare demain ?"],
}
VOICES = {"vi": ["Linh"], "fr": ["Thomas", "Jacques", "Sandy (French (France))", "Flo (French (France))"]}
OWN = {"vi": re.compile(r"[ăâđêôơưạảãấầẩẫậắằẳẵặẹẻẽếềểễệỉĩịọỏõốồổỗộớờởỡợụủũứừửữựỳỵỷỹ]"), "fr": re.compile(r"\b(le|la|les|une?|des|est|c'est|il|ça|et|du|en|bonjour|à)\b")}
plain = lambda text: unicodedata.normalize("NFC", text or "").lower().replace("’", "'")
words = lambda text: re.findall(r"[^\W_]+", plain(text))


def cases(tongue):
    row = lambda name, kind, want, text, n: {"id": name, "row": "B1, another language", "kind": kind, "want": want, "voice": VOICES[tongue][n % len(VOICES[tongue])], "say": [[0.8, text]], "max": 16, "quiet": 2, "begin": 8}
    out = [row(f"{tongue}-{n + 1:02}", "called", answer, f"Hey Lamp, {ask}", n) for n, (ask, answer) in enumerate(CALLS[tongue])]
    # Between people: behind the second, the fifth, the seventh and the tenth call, once the talk before is over.
    for n, at in reversed(list(enumerate((2, 5, 7, 10)))):
        out.insert(at, {**row(f"{tongue}-people-{n + 1}", "between people", "nothing", PEOPLE[tongue][n], n + 1), "begin": 25})
    return out


def lay_out(tongue, told, played):
    bus = sorted(told, key=lambda row: row[0])
    begins = [case["said"][0]["from"] for case in played] + [float("inf")]
    whole = {row["id"]: row for row in cases(tongue)}
    out = []
    for case, since, until in zip(played, begins, begins[1:]):
        its = whole[case["id"]]
        inside = [(topic, body) for at, topic, body in bus if since <= at < until]
        said = [body for topic, body in inside if topic == "voice/line" and body.get("by", "lamp") == "lamp" and (body.get("text") or "").strip()]
        asked = [word for word in words(its["say"][0][1]) if word not in ("hey", "lamp")]
        last = collections.OrderedDict((body["line"], words(body.get("words"))) for topic, body in inside if topic == "hearing/line" and body.get("final"))
        has = lambda body: re.search(rf"(?<!\w)({its['want']})(?!\w)", plain(body["text"]))
        good = [body for body in said if its["kind"] == "called" and has(body)]
        out.append({
            "id": case["id"], "called": its["kind"] == "called",
            "how": "right" if any(not body.get("cut") for body in good) else "cut" if good else "other words" if said else "nothing",
            "tongue": bool(good) and all(OWN[tongue].search(plain(body["text"])) for body in good if not body.get("cut")),
            "whole": any(sum(word in heard for word in asked) >= 0.8 * len(asked) for heard in last.values()),
            "by": collections.Counter((body.get("sound") or {}).get("heard_by") or "not told" for topic, body in inside if topic == "hearing/line" and body.get("final") and body.get("again") in (None, "coming")),
            "taken": any(topic == "call/verdict" and body.get("settled") and (body.get("called") or {}).get("open") for topic, body in inside),
        })
    return out


def report(tongue, rows, out=print):
    out("| case | read whole | taken | answer | in its tongue |\n|---|---|---|---|---|")
    yes = lambda one: "yes" if one else "no"
    for row in rows:
        out(f"| {row['id']} | {yes(row['whole'])} | {yes(row['taken'])} | {row['how']} | {yes(row['tongue']) if row['how'] == 'right' else ''} |")
    calls, people = [row for row in rows if row["called"]], [row for row in rows if not row["called"]]
    right, foreign = [row for row in calls if row["how"] == "right"], sum(row["how"] == "right" and not row["tongue"] for row in calls)
    answered, by = sum(row["how"] != "nothing" for row in people), sum((row["by"] for row in rows), collections.Counter())
    out(f"\nright {len(right)} of {len(calls)}, cut {sum(row['how'] == 'cut' for row in calls)}; right and not in its tongue {foreign}; read whole {sum(row['whole'] for row in calls)}; between people answered {answered} of {len(people)}; heard by: " + (" · ".join(f"{name} {many}" for name, many in sorted(by.items())) or "nobody"))
    if len(calls) < 10 or len(people) < 4:
        return out("\n**not the whole list: no verdict**")
    missed = [what for what, bad in (("right", len(right) < 9), ("in its tongue", foreign), ("between people", answered), ("Parakeet heard", tongue == "vi" and by["parakeet"])) if bad]
    out("\n**" + (f"missed: {', '.join(missed)}" if missed else "held") + "**")


def test():
    for tongue in CALLS:
        assert len(cases(tongue)) == 14 and len({row["id"] for row in cases(tongue)}) == 14
        json.dumps(cases(tongue))
    played, told, at = [], [], 1_000
    answers = {"vi": "Dạ, đáp án là {}.", "fr": "C'est {} !"}
    first = {"xanh lá|xanh lục|màu lục": "xanh lá"}
    for row in cases("vi"):
        played.append({"id": row["id"], "said": [{"from": at, "to": at + 900, "words": row["say"][0][1]}]})
        told.append((at + 1_500, "hearing/line", {"line": row["id"], "final": True, "words": unicodedata.normalize("NFD", row["say"][0][1]), "sound": {"heard_by": "nova"}}))
        if row["kind"] == "called":
            told.append((at + 1_600, "call/verdict", {"line": row["id"], "settled": True, "called": {"open": True}}))
            told.append((at + 4_000, "voice/line", {"by": "lamp", "text": answers["vi"].format(first.get(row["want"], row["want"].split("|")[0]))}))
        at += 10_000
    said = []
    report("vi", lay_out("vi", told, played), said.append)
    assert said[-1] == "\n**held**" and "right 10 of 10" in said[-2] and "Pháp" not in "".join(said), said
    # Two wrong, one in English, one between people answered, and the quick reader among those who heard.
    spoilt = [row for row in told if not (row[1] == "voice/line" and 1_000 <= row[0] < 21_000)]
    spoilt += [(1_000 + 3 * 10_000 - 4_000, "voice/line", {"text": "Sure, me too!"}), (2_000, "hearing/line", {"line": "z", "final": True, "words": "x", "sound": {"heard_by": "parakeet"}})]
    spoilt = [(when, topic, {**body, "text": "It is 7."}) if topic == "voice/line" and 31_000 <= when < 41_000 else (when, topic, body) for when, topic, body in spoilt]
    said.clear()
    report("vi", lay_out("vi", spoilt, played), said.append)
    assert said[-1] == "\n**missed: right, in its tongue, between people, Parakeet heard**", said[-2:]
    cut = [(when, topic, {**body, "cut": True}) if topic == "voice/line" else (when, topic, body) for when, topic, body in told]
    assert {row["how"] for row in lay_out("vi", cut, played) if row["called"]} == {"cut"}
    said.clear()
    report("vi", lay_out("vi", told, played)[:5], said.append)
    assert "no verdict" in said[-1]
    for tongue in CALLS:
        for ask, answer in CALLS[tongue]:
            assert tongue == "vi" and "mật ong" in ask or not re.search(rf"(?<!\w)({answer})(?!\w)", plain(ask)), ask
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) == 3 and sys.argv[1] == "make":
        for tongue in CALLS:
            with open(os.path.join(sys.argv[2], f"home-{tongue}.json"), "w", encoding="utf-8") as file:
                json.dump(cases(tongue), file, ensure_ascii=False, indent=0)
        return print("home-vi.json, home-fr.json")
    if len(sys.argv) != 4 or sys.argv[1] != "read" or sys.argv[2] not in CALLS:
        sys.exit(__doc__)
    tongue, run = sys.argv[2], sys.argv[3].rstrip("/")
    changed.WANTED = ("hearing/line", "voice/line", "act/progress", "call/verdict")
    path = next((path for path in (os.path.join(run, name) for name in ("cases.jsonl", "cases.jsonl.gz", "cases.jsonl.xz")) if os.path.exists(path)), None)
    if not path:
        sys.exit("no cases.jsonl: NOT COUNTED")
    with changed.opened(path) as file:
        played = [case for case in (json.loads(row) for row in file if row.strip()) if case.get("said") and case["said"][0].get("from")]
    told = list(why_it_took_them.rows([run]))
    missing = {"hearing/line", "voice/line", "call/verdict"} - {topic for _, topic, _ in told}
    if missing:
        sys.exit(f"no {', '.join(sorted(missing))} in it: NOT COUNTED")
    report(tongue, lay_out(tongue, told, sorted(played, key=lambda case: case["said"][0]["from"])))


if __name__ == "__main__":
    main()
