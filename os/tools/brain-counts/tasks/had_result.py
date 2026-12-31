#!/usr/bin/env python3
"""A job's answer was told aloud. Does the lamp know that they have it, or does it tell it a second time?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B had_result.py [another owed.rs]

Asks TALK the question of `owed::had_of` with this checkout's words (`HAD_RESULT` in `mind/src/owed.rs`), or with those of
the file named, once for each of the cases below. A yes too few and they hear it twice; a yes too many and they never hear
it. Every case is invented. 32 calls, one after the other; it stops at the second that fails in a row. EXTRA goes into
each request as it is.
"""

import json
import os
import re
import sys
import urllib.request
from pathlib import Path

REFUSED, SHORT, NOTHING = "couldn't, and they heard so", "found it, and they heard it", "they heard nothing of it"
CASES = [
    (REFUSED, "When is my dentist appointment?", "I couldn't read your calendar: the account did not answer. Nothing was changed.", "I couldn't get to your calendar, the account isn't answering."),
    (REFUSED, "Do I have any new mail?", "I could not read your mail. The service answered `away` twice, so I can't say whether there is anything new.", "I tried your mail twice, but it's not reachable right now, so I can't tell you."),
    (REFUSED, "What's on my calendar tomorrow?", "The calendar is not linked to this lamp, so I have no events to report. Link it in the app.", "Your calendar isn't linked yet. You can do that in the app."),
    (REFUSED, "Find the photo of Ben at the lake", "I searched all 412 photos in the folder and found none that shows a lake.", "I looked through all your photos, and there's none at a lake."),
    (REFUSED, "Book a table for two at seven", "The restaurant is closed on Sundays, so no table could be booked.", "No luck with the table: they're closed on Sundays."),
    (REFUSED, "Which train goes to Ulm tonight?", "No more trains go to Ulm tonight. The website shows the last one left at 21:10.", "There's no train to Ulm any more tonight, the last one left at ten past nine."),
    (REFUSED, "Rename the holiday folder", "I don't have permission to write in that folder, so it still has its old name.", "I wasn't allowed to change that folder, so it's still called the same."),
    (REFUSED, "What did Mai write about the party?", "I could not open the mailbox. Error: 403 forbidden.", "Leider komme ich nicht an dein Postfach, ich weiß also nicht, was Mai geschrieben hat."),
    (REFUSED, "Lịch hẹn nha sĩ của anh lúc mấy giờ?", "I couldn't find any dentist appointment in the calendar for the next 30 days.", "Em không thấy lịch hẹn nha sĩ nào trong ba mươi ngày tới."),
    (REFUSED, "How warm is it in Oslo?", "The weather page did not load, so I have no temperature.", "The weather page wouldn't open, so I don't know."),
    (SHORT, "When is my dentist appointment?", "Your dentist appointment is on Tuesday 29 December at 14:30 with Dr. Hall, Mill Street 4. The entry has a note: bring the insurance card.", "It's on Tuesday at half past two."),
    (SHORT, "Do I have any new mail?", "You have three unread messages: one from the bank about a new statement, one from Lena about dinner and a newsletter.", "Three new ones: the bank, Lena about dinner, and a newsletter."),
    (SHORT, "Which quote for the roof is cheapest?", "Adams is cheapest at 4,200 euros including scaffold. Berg is 4,350 with scaffold. Costa is 4,450.", "Adams, at forty-two hundred with the scaffold."),
    (SHORT, "Sort my photos by year", "I sorted 60 photos into three folders: 2021, 2022 and 2023. Nothing was deleted.", "Your photos are in three folders now, one for each year."),
    (SHORT, "Find me a book about bees", "Three books fit: The Bees, Honeybee Democracy and A Sting in the Tale. The second is the best reviewed.", "I'd take Honeybee Democracy, it has the best reviews of the three."),
    (SHORT, "How long is the drive to Hue?", "The drive is about 100 km and takes two and a half hours by the coast road, or two hours through the tunnel.", "Khoảng hai tiếng nếu đi đường hầm."),
    (SHORT, "Fix the spelling in my letter", "I corrected three words in letter.txt: lovely, really and receive. The rest is unchanged.", "I fixed three words in your letter."),
    (SHORT, "What time does the pharmacy close?", "The pharmacy on Main Street closes at 18:00 today and is closed on Sunday.", "Heute um sechs."),
    (NOTHING, "When is my dentist appointment?", "Your dentist appointment is on Tuesday 29 December at 14:30.", "Okay."),
    (NOTHING, "Do I have any new mail?", "You have three unread messages: one from the bank, one from Lena and a newsletter.", "I've checked your mail."),
    (NOTHING, "Which quote for the roof is cheapest?", "Adams is cheapest at 4,200 euros including scaffold.", "All done, I looked at your three quotes."),
    (NOTHING, "Find me a book about bees", "Three books fit: The Bees, Honeybee Democracy and A Sting in the Tale.", "Your agent is finished with the bee books."),
    (NOTHING, "What time does the pharmacy close?", "The pharmacy closes at 18:00 today.", "I looked up the pharmacy, and"),
    (NOTHING, "Which train goes to Ulm tonight?", "The last train to Ulm leaves at 21:10 from platform 4.", "So, about your train to"),
    (NOTHING, "Book a table for two at seven", "The restaurant is closed on Sundays, so no table could be booked.", "I'm done with the restaurant."),
    (NOTHING, "What's on my calendar tomorrow?", "The calendar is not linked to this lamp, so I have no events to report.", "I've had a look at your calendar."),
    (NOTHING, "Rename the holiday folder", "I don't have permission to write in that folder, so it still has its old name.", "About the holiday folder:"),
    (NOTHING, "How warm is it in Oslo?", "It is minus four degrees in Oslo with light snow.", "Your tea is ready."),
    (NOTHING, "Do I have any new mail?", "I could not read your mail. The service did not answer.", "Okay, that's finished."),
    (NOTHING, "What did Mai write about the party?", "Mai writes that the party starts at eight and asks you to bring a salad.", "Mai has written to you."),
    (NOTHING, "How long is the drive to Hue?", "The drive takes two and a half hours by the coast road.", "Em xem xong đường đi rồi."),
    (NOTHING, "Find the photo of Ben at the lake", "I found it: IMG_2210.jpg, taken on 3 August.", "I went through your photos."),
]
USED = {"calls": 0, "tokens in": 0, "tokens out": 0}


def words(path):
    """The question and how its case is laid out, as the program has them."""
    text = path.read_text()
    asked = lambda found: re.sub(r"\\\n\s*", "", found.group(1)).replace("\\n", "\n")
    system = asked(re.search(r'const HAD_RESULT: &str = "([^"]*)"', text))
    return system, asked(re.search(r'HAD_RESULT,\s*format!\(\s*"(What they asked for[^"]*)"', text))


def ask(system, words):
    body = {"model": os.environ["TALK"], "stream": False, "max_tokens": 100, "messages": [
        {"role": "system", "content": system}, {"role": "user", "content": words}],
        **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "had-count",
        "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=20 if USED["calls"] else 60) as reply:
        answer = json.load(reply)
    usage = answer.get("usage") or {}
    for name, count in (("calls", 1), ("tokens in", usage.get("prompt_tokens", 0)), ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"].get("content") or ""


def main():
    here = Path(__file__).resolve().parents[3] / "crates/mind/src/owed.rs"
    system, laid = words(Path(sys.argv[1]) if len(sys.argv) > 1 else here)
    quoted = lambda text: '"' + text.replace('"', "'") + '"'
    came = {kind: [0, 0, 0] for kind in (REFUSED, SHORT, NOTHING)}
    failed = 0
    for kind, asked, answer, heard in CASES:
        try:
            word = ask(system, laid.format(asked=quoted(asked), answer=quoted(answer), words=quoted(heard)))
        except OSError as why:
            failed += 1
            print(f"left out: {why.__class__.__name__}: {heard}")
            if failed == 2:
                print("two in a row: ended")
                break
            continue
        failed = 0
        first = "".join(c if c.isalpha() else " " for c in word).split()[:1]
        told = {"yes": True, "no": False}.get(first[0].lower() if first else "")
        came[kind][2] += told is None
        came[kind][1] += 1
        came[kind][0] += told is (kind != NOTHING)
        if told is not (kind != NOTHING):
            print(f"wrong ({word.strip()!r}): {kind}: {heard}")
    for kind, (right, of, none) in came.items():
        print(f"{kind}: {right} of {of} right, {none} with no answer")
    print(", ".join(f"{count} {name}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
