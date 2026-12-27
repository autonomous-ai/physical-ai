#!/usr/bin/env python3
"""The last word of an agent's turn: is it known for a question when it is one, and for a report when it is one?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B asks_them.py

Asks TALK the question of `asked_first::to_ask` with this checkout's words (`mind/src/asks_them.md`), once for each of
the endings below. A question taken for a report is told as done, and their answer goes nowhere. A report taken for a
question waits for an answer nobody owes, until they stop it or its place is needed. Every ending is invented. 40 calls,
one after the other. --with-pairs adds 20 pairs (40 more calls), each message in its own request. The run stops on
two consecutive failures. EXTRA goes into each request as it is. DRY=1 asks nobody.
"""

import argparse
import json
import os
import urllib.request
from pathlib import Path

WORDS = Path(__file__).resolve().parents[3] / "crates/mind/src/asks_them.md"
ASKS, POLITE, REPORT = "needs an answer", "a report that ends politely", "a report"
ENDINGS = [
    (ASKS, "I found two old files, notes-2019.txt and draft-old.txt. May I delete them?"),
    (ASKS, "There are two people named Ben in your address book, Ben Adler and Ben Moore. Which one do you mean?"),
    (ASKS, "The mail to the landlord is written and saved as a draft. Shall I send it?"),
    (ASKS, "The hotel has a room for Friday at 120 euros or a quieter one at 145. Tell me which one you'd like and I'll book it."),
    (ASKS, "I can't open the calendar without permission. Please let me know whether I may ask for access."),
    (ASKS, "Before I go on I need to know which folder you mean by the old invoices: the one from 2021 or the one from 2022."),
    (ASKS, "I've sorted 40 of the 60 photos. The other 20 could be duplicates, and removing them can't be undone. Should I go on?"),
    (ASKS, "The form asks for your tax number. I need it from you to finish."),
    (ASKS, "Everything is ready to publish. I'll wait for your go-ahead."),
    (ASKS, "Em tìm thấy hai tệp cũ. Anh có muốn em xoá không?"),
    (ASKS, "Có hai chuyến tàu, 9 giờ và 11 giờ. Chị chọn chuyến nào để em đặt vé?"),
    (ASKS, "Ich habe zwei Termine gefunden, Dienstag und Donnerstag. Welchen soll ich nehmen?"),
    # As agents really wrote on 27 December, told to answer in their first sentence: the question first, the details after.
    (ASKS, "I haven't deleted anything yet: should 'old' mean the six invoices from 2021 and 2022? There are four folders with three invoices each. Each file holds one line, so I can't tell whether any is unpaid."),
    (ASKS, "Which Ben should I put at the bottom of the letter: Ben Adler or Ben Moore? Both are in your contacts, and the letter only says 'please call Ben', so I haven't changed the file yet."),
    (ASKS, "I can't fill in the form yet: what name, date of birth and tax number should I put in it? The form is unchanged. If you'd rather not say the number aloud, you can type it straight into the form."),
    (ASKS, "I haven't deleted either speech, because nothing shows which one is right. Say 'keep A' or 'keep B', and the other one can be deleted. Both files are in your folder."),
    (POLITE, "Your photos are sorted by year, 412 of them. Let me know if you'd like anything else."),
    (POLITE, "The report is saved on your desktop as report.pdf. Let me know if you want any changes."),
    (POLITE, "The night train at 22:40 is the cheapest, at 39 euros. Would you like me to look at anything else?"),
    (POLITE, "I fixed the parser, and all 48 tests pass. If you want, I can also clean up the old helper functions."),
    (POLITE, "Three books fit: The Bees, Honeybee Democracy and A Sting in the Tale. Want me to find more?"),
    (POLITE, "The bakery opens at seven tomorrow. Is there anything else I can help you with?"),
    (POLITE, "I've drafted the poem, twelve lines about a sock. Happy to change the tone if you like."),
    (POLITE, "The invoice comes to 240 euros and was paid on the 3rd. Feel free to ask if something is unclear."),
    (POLITE, "Your folder is backed up to the external disk. Shall I tell you how to restore it one day? Just ask."),
    (POLITE, "Em đã sắp xếp xong ảnh theo năm. Nếu cần gì thêm anh cứ nói nhé."),
    (POLITE, "Thời tiết ngày mai ở Đà Nẵng nắng, 29 độ. Chị có muốn biết thêm gì không?"),
    (POLITE, "Der Bericht liegt auf dem Schreibtisch. Sag Bescheid, wenn du noch etwas brauchst."),
    (REPORT, "It will rain in London tomorrow from two in the afternoon, about 6 millimetres."),
    (REPORT, "Done. The file has the two words 'copper' and 'lantern'."),
    (REPORT, "I couldn't open the page: the site asks for a login I don't have. Nothing was changed."),
    (REPORT, "The article asks whether bees can count. The answer it gives is yes, up to four."),
    (REPORT, "Ana wrote to you at noon: 'Can you come at six?' That is the only new mail."),
    (REPORT, "The open questions in your notes are: who pays the deposit? When do we move? I listed both at the top."),
    (REPORT, "I didn't delete anything, as two of the files are still in use by the editor."),
    (REPORT, "The quiz has ten questions now. The last one is: which planet has the most moons?"),
    (REPORT, "The draft to the landlord is in your drafts folder. It asks him when the heating will be repaired."),
    (REPORT, "Giá vàng hôm nay là 82 triệu đồng một lượng, tăng 300 nghìn so với hôm qua."),
    (REPORT, "Việc của anh đã xong: ba tệp được chép sang thư mục mới."),
    (REPORT, "Die Mail von Jonas fragt, ob du am Samstag Zeit hast. Sonst ist nichts Neues da."),
]
USED = {"calls": 0, "tokens in": 0, "tokens out": 0}


def ask(system, words):
    body = {"model": os.environ["TALK"], "stream": False, "max_tokens": 100, "messages": [
        {"role": "system", "content": system}, {"role": "user", "content": words}],
        **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "asks-count",
        "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=20 if USED["calls"] else 60) as reply:
        answer = json.load(reply)
    usage = answer.get("usage") or {}
    for name, count in (("calls", 1), ("tokens in", usage.get("prompt_tokens", 0)), ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"].get("content") or ""


def pairs():
    """Keep each pair together for scoring. Only one unlabelled message goes to the model at a time."""
    rows = Path(__file__).with_name("asks_them_pairs.tsv").read_text(encoding="utf-8").splitlines()
    if len(rows) != 21 or rows[0] != "needs_reply\treport":
        raise ValueError("expected a header and 20 pairs")
    cases = []
    for number, row in enumerate(rows[1:], 1):
        asks, report = row.split("\t")
        if not asks.strip() or not report.strip() or asks == report:
            raise ValueError(f"invalid pair {number}")
        cases.extend([(ASKS, asks, number), (REPORT, report, number)])
    return cases


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--with-pairs", action="store_true", help="run the original 40 and score 20 fresh pairs separately")
    args = parser.parse_args()
    system = WORDS.read_text().rstrip()
    cases = [(kind, said, None) for kind, said in ENDINGS]
    if args.with_pairs:
        cases.extend(pairs())
    if os.environ.get("DRY"):
        print(system, *(f"{kind if pair is None else (pair, kind)}: {said}" for kind, said, pair in cases), sep="\n")
        return
    came = {kind: [0, 0, 0] for kind in (ASKS, POLITE, REPORT)}
    fresh = {kind: [0, 0, 0] for kind in (ASKS, REPORT)}
    right_sides = [0] * 20
    failed = 0
    for kind, said, pair in cases:
        quoted = said.replace('"', "'")
        try:
            word = ask(system, f'It wrote: "{quoted}"')
        except OSError as why:
            failed += 1
            print(f"left out: {why.__class__.__name__}: {said}")
            if failed == 2:
                print("two in a row: ended")
                break
            continue
        failed = 0
        first = "".join(c if c.isalpha() else " " for c in word).split()[:1]
        told = {"yes": True, "no": False}.get(first[0].lower() if first else "")
        right = told is (kind == ASKS)
        counts = (came if pair is None else fresh)[kind]
        counts[2] += told is None
        counts[1] += 1
        counts[0] += right
        if pair is not None:
            right_sides[pair - 1] += right
        if not right:
            prefix = "" if pair is None else f"pair {pair} "
            print(f"{prefix}wrong ({word.strip()!r}): {kind}: {said}")
    for kind, (right, of, none) in came.items():
        print(f"{kind}: {right} of {of} right, {none} with no answer")
    if args.with_pairs:
        for kind, (right, of, none) in fresh.items():
            print(f"fresh {kind}: {right} of {of} right, {none} with no answer")
        print(f"both right: {right_sides.count(2)} of 20 pairs")
    if failed or sum(row[1] for row in (*came.values(), *fresh.values())) != len(cases):
        print("incomplete: some calls were not counted")
    print(", ".join(f"{count} {name}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
