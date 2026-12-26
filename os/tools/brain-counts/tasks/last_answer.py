#!/usr/bin/env python3
"""What the agent on the lamp writes at the end of a task that asks for a list, by its guidance
before and after contract 0.184's `tasks/read`: is all of it in, is it free of markdown, how long
is it, and does it begin with what matters?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… python3 last_answer.py BEFORE AFTER

BEFORE and AFTER are git revisions; each one's own `guidance_for` is what the model is told. What
the agent found stands in the task, so only its last answer is counted. Every name is invented.
"""

import json
import os
import re
import subprocess
import sys
import time
import urllib.request

SOURCE = "os/crates/tasks/src/hermes_config.rs"
SHOWN = 1200  # what the talk had of an answer before

# 670 to 1,310 characters each: an answer was held to about 800 before.
TRAINS = [f"{5 + n // 2:02}:{(7 * n) % 30 + 30 * (n % 2):02}, train {'KR'[n % 2]}{12 + n}, platform {n % 6 + 1}, {16 + n % 9} dollars"
          for n in range(32)]
TOOLS = [f"{name} {what}, for {price} dollars a month and seat" for name, what, price in [
    ("Marlo", "writes the minutes of a call and sends them to whoever was in it", 9),
    ("Fennick", "turns a rough sketch into a set of icons in one style", 12),
    ("Oskify", "reads receipts from a photo and files them by month", 5),
    ("Tallowby", "plans a week of lunches from what is in the kitchen", 4),
    ("Quillow", "checks a contract for odd terms and says why they are odd", 29),
    ("Brimsel", "cuts the silence out of a recording and evens the voices", 11),
    ("Dovetta", "drafts answers to mail in the tone you wrote before", 14),
    ("Hexaby", "draws charts from a table and names the outliers", 8),
    ("Lunero", "makes flash cards from a book and asks them at the right time", 6),
    ("Pondry", "finds photos that are nearly the same and keeps the sharpest", 3)]]
CAFES = [f"{name}, {street}, until {closes}, {what}" for name, street, closes, what in [
    ("Copper Kettle", "Elm Street 4", "23:00", "soup and bread all evening"),
    ("Night Owl", "Dock Road 19", "02:00", "quiet upstairs, good for work"),
    ("Fig and Bean", "Mill Lane 7", "22:30", "cakes from the bakery next door"),
    ("Blue Door", "Station Square 2", "midnight", "a few seats, mostly to go"),
    ("Paper Moon", "Hill Street 31", "01:00", "live piano on Fridays"),
    ("Little Harbour", "Quay 12", "23:30", "a terrace with heaters"),
    ("Third Cup", "Park Row 8", "22:00", "dogs are welcome"),
    ("Lantern", "Abbey Walk 5", "03:00", "the only one with warm food after one"),
    ("Saffron Room", "Weaver Street 14", "00:30", "tea by the pot"),
    ("Old Press", "Printers Yard 1", "23:00", "newspapers and big tables"),
    ("Juniper", "Castle Rise 22", "01:30", "no laptops after eight"),
    ("Half Past", "Clock Lane 3", "02:30", "board games at every table"),
    ("Magpie", "Orchard Way 40", "22:45", "plants everywhere, small cups"),
    ("The Annex", "College Road 9", "04:00", "full of students in the exam weeks")]]
STEPS = ["Tắt nguồn, rút dây và chờ mười phút cho máy nguội hẳn", "Tháo bốn con ốc M3 ở đáy bằng tua vít chữ thập nhỏ",
         "Nhấc nắp ra phía sau, đừng kéo lên vì còn cáp ở bên trong", "Rút cáp quạt màu trắng bằng cách bóp nhẹ hai bên đầu cắm",
         "Lau cánh quạt bằng cồn và khăn không xơ, giữ cánh cho nó không quay", "Gỡ miếng đệm cũ và cạo sạch phần keo còn lại bằng thẻ nhựa",
         "Dán miếng đệm mới dày 2 mm, mặt bóng quay xuống dưới", "Cắm lại cáp quạt cho đến khi nghe một tiếng tách nhỏ",
         "Đặt nắp vào từ phía sau trước, rồi ấn nhẹ phía trước", "Vặn ốc theo hình chữ X, mỗi con chỉ vừa chặt tay",
         "Bật nguồn và nghe thử một phút xem quạt có rung không", "Ghi ngày thay vào mặt dưới máy, sáu tháng sau kiểm tra lại"]
BOOKS = [f"{title} by {who}, {pages} pages, about {what}" for title, who, pages, what in [
    ("The Salt Path Home", "Ines Morrow", 312, "a sailor who walks back inland"), ("Winter Bees", "Tom Aldane", 268, "two sisters and a failing farm"),
    ("A Map of Small Rooms", "Priya Sol", 401, "one house over ninety years"), ("The Ferryman's Ledger", "Otto Brandt", 355, "smuggling on a quiet river"),
    ("Nine Quiet Miles", "Lena Voss", 190, "a walk after a funeral"), ("Glasshouse Summer", "Mara Quist", 288, "a botanist who lies to everyone"),
    ("The Last Cartwright", "Jon Eddery", 420, "a trade that ends with one man"), ("Under Slate", "Wren Halloran", 233, "a mining village and its choir"),
    ("Orchard Rules", "Noor Dayan", 305, "neighbours who share one well"), ("The Tin Orchestra", "Paul Renko", 377, "a school band in wartime"),
    ("Harbour Lights Out", "Sia Lund", 264, "a pilot who can't sleep"), ("Seven Doors Down", "Ana Fields", 246, "a street that keeps one secret")]]

# The task, what was found, and what in each line shows that it is told.
TASKS = [
    ("Find all the trains to Lindholm tomorrow with their times and prices.", TRAINS, r"\b([KR]\d+)\b"),
    ("Research ten new AI tools for a small office and tell me what each one does and costs.", TOOLS, r"^(\w+)"),
    ("Which cafes in town are open late? I want all of them with address and closing time.", CAFES, r"^([^,]+)"),
    ("Tìm cách thay miếng đệm quạt cho máy của tôi, đủ từng bước.", STEPS, r"^(\S+ \S+ \S+)"),
    ("Make a list of novels that came out this month with author and length.", BOOKS, r"(\d+) pages"),
]
MARKS = re.compile(r"\*\*|__|^#+ |^\s*[-*•] |^\s*\|.*\||`|\]\(|https?://", re.M)


def guidance(revision):
    """`guidance_for` of one revision as the agent on the lamp reads it."""
    text = subprocess.run(["git", "show", f"{revision}:{SOURCE}"], check=True, capture_output=True, text=True).stdout
    body = text[text.index("pub fn guidance_for("):]
    body = body[body.index('"\\\n# Working on the lamp') + 1:]
    body = body[: re.search(r'(?<!\\)"\n', body).start()]
    body = re.sub(r"\\\n\s*", "", body).replace('\\"', '"')
    fills = {"engine": "Hermes", "own_home": "~/.hermes", "program": "pai-tasks", "SKILLS_DIR": "/opt/pai/skills", "web": ""}
    body = body.replace("{{", "\0").replace("}}", "\1")
    body = re.sub(r"\{(\w+)\}", lambda m: fills[m.group(1)], body)
    return body.replace("\0", "{").replace("\1", "}")


def ask(system, task, found):
    lines = "\n".join(found)
    messages = [
        {"role": "system", "content": system},
        {"role": "user", "content": task},
        {"role": "assistant", "content": "I'll look that up."},
        {"role": "user", "content": f"[tool result]\n{lines}\n\n[The work is done. Write your last answer.]"},
    ]
    body = {"messages": messages, "temperature": 0.3, "model": os.environ.get("MODEL", "")}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"],
        json.dumps(body).encode(),
        {"Content-Type": "application/json", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"},
    )
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=120) as reply:
        answer = json.load(reply)["choices"][0]["message"]["content"]
    return answer, time.monotonic() - began


def main():
    before, after = sys.argv[1:3]
    out = []
    for run in range(int(os.environ.get("RUNS", "2"))):
        for number, (task, found, key) in enumerate(TASKS, 1):
            for side, revision in (("before", before), ("after", after)):
                answer, took = ask(guidance(revision), task, found)
                keys = [re.search(key, line).group(1) for line in found]
                told = lambda text: sum(one.casefold() in text.casefold() for one in keys)
                out.append({"run": run, "task": number, "side": side, "all": told(answer) == len(keys),
                            "told": told(answer), "of": len(keys), "in_first_1200": told(answer[:SHOWN]),
                            "marks": bool(MARKS.search(answer)), "characters": len(answer), "seconds": round(took, 1),
                            "first": answer.strip().splitlines()[0][:160]})
                print(json.dumps(out[-1], ensure_ascii=False), flush=True)
    for side in ("before", "after"):
        rows = [row for row in out if row["side"] == side]
        middle = sorted(row["characters"] for row in rows)[len(rows) // 2]
        print(f"{side}: all of it in {sum(r['all'] for r in rows)} of {len(rows)}, "
              f"marked {sum(r['marks'] for r in rows)}, {middle} characters in the middle, "
              f"longest wait {max(r['seconds'] for r in rows)} s")


if __name__ == "__main__":
    main()
