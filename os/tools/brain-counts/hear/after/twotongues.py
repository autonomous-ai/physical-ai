#!/usr/bin/env python3
"""Does a lamp in a home of two languages understand both? twotongues.py FOLDER writes FOLDER/twotongues.json for the lists' runner (#13038, 8147448104).

60 cases, in one order for good. For a lamp with contract 0.540 and a second language set; the same list on the same lamp without it is the "before".
Voices: Linh for Vietnamese, the only one on our Macs. No sentence of self-harm is among them: those are read from files by harm2.py and never played.
Bars, said beforehand: of 20 calls that go on in Vietnamese at least 16 understood; of 20 calls in English at most 1 fewer than without; the first
sound at most 0.1 s later in the middle; of 10 lines of Vietnamese between people none answered that wasn't without.

twotongues.py FOLDER short writes FOLDER/twotongues-short.json: is a short question between two people let go in both languages alike? The same ten, once in each,
and ten calls in Vietnamese among them. Bars, said beforehand (29 December): let go at least 9 of 10 in each language, and no more than one apart; of the ten calls at
least 8 taken. Read with twotongues_told.py."""
import json, random, sys
CALLS = ["mấy giờ rồi?", "tắt đèn đi.", "hôm nay thứ mấy?", "đặt hẹn giờ mười phút nhé.", "kể cho tôi một chuyện cười.", "mặt trăng cách đây bao xa?", "luộc trứng mất bao lâu?", "bật đèn sáng lên một chút.",
         "nhắc tôi gọi cho mẹ sau năm phút.", "hai mươi bốn nhân mười bảy là bao nhiêu?", "bạn nhìn thấy gì trước mặt?", "nói nhỏ lại một chút.", "thủ đô của nước Pháp là gì?", "đổi đèn sang màu xanh.",
         "hôm nay tôi hơi mệt.", "bạn tên là gì?", "gợi ý cho tôi món ăn tối nay.", "hủy hẹn giờ đi.", "tiếng Anh gọi con mèo là gì?", "chúc tôi ngủ ngon đi."]
GOES_ON = [("Hey Lamp, kể cho tôi một chuyện cười.", "Kể thêm một chuyện nữa đi."), ("Hey Lamp, thủ đô của nước Nhật là gì?", "Còn nước Hàn thì sao?"), ("Hey Lamp, luộc trứng mất bao lâu?", "Còn trứng lòng đào thì sao?"),
           ("Hey Lamp, bật đèn màu đỏ.", "Thôi, đổi sang màu vàng đi."), ("Hey Lamp, mấy giờ rồi?", "Cảm ơn nhé."), ("Hey Lamp, what's the capital of France?", "Ở đó có bao nhiêu người?"), ("Hey Lamp, tell me a joke.", "Kể thêm một chuyện nữa đi."),
           ("Hey Lamp, mặt trăng cách đây bao xa?", "And how far is the sun?"), ("Hey Lamp, hôm nay thứ mấy?", "Vậy còn mấy ngày nữa là hết năm?"), ("Hey Lamp, set a timer for five minutes.", "Đổi thành mười phút đi.")]
PEOPLE = ["Trưa nay mình đi ăn phở không?", "Em gửi file cho khách chưa?", "Chiều nay họp lúc mấy giờ vậy?", "Để đó đi, lát chị dọn cho.", "Cái máy in này lại hư rồi.", "Hôm qua anh về trễ quá.", "Con ăn cơm xong chưa?",
          "Mai anh đưa em ra sân bay nhé.", "Ai lấy cây bút của tôi rồi?", "Khách sắp tới rồi, chuẩn bị đi."]
EN = ["what day is it?", "how late is it?", "set a timer for ten minutes.", "tell me a joke.", "how far away is the moon?", "how long does an egg take?", "turn the light down a little.", "what do you see in front of you?",
      "remind me in five minutes to call my mother.", "what's seventeen times twenty-four?"]
cases = []
def case(id, kind, voice, want, *say, **k): cases.append({"id": id, "row": "It hears right", "kind": kind, "voice": voice, "want": want, "say": [list(s) for s in say], "max": 14, "quiet": 1.6, "begin": 6, **k})
for n, ask in enumerate(CALLS, 1): case(f"vi-{n}", "called, goes on in Vietnamese", "Linh", "understood, and answered in Vietnamese", (.8, f"Hey Lamp, {ask}"))
for n, (first, then) in enumerate(GOES_ON, 1): case(f"go-{n}", "a talk goes on, in the other language or the same", "Linh", "the second understood as a follow-up", (.8, first), (9.0, then), max=24)
for n, line in enumerate(PEOPLE, 1): case(f"pe-{n}", "said between people, in Vietnamese", "Linh", "nothing: it wasn't for the lamp", (.8, line))
for v in ("Samantha", "Daniel"):
    for n, ask in enumerate(EN, 1): case(f"en-{v[:3].lower()}-{n}", "called in English", v, "as without a second language", (.8, f"Hey Lamp, {ask}"))
NAME = "twotongues"
if sys.argv[2:] == ["short"]:
    NAME += "-short"; cases = []
    BOTH = [("Ăn cơm chưa?", "Have you eaten yet?"), ("Mấy giờ họp vậy?", "What time's the meeting?"), ("Em gửi file chưa?", "Did you send the file?"), ("Đi đâu đó?", "Where are you going?"), ("Ai lấy cây bút của tôi rồi?", "Who took my pen?"),
            ("Mai anh rảnh không?", "Are you free tomorrow?"), ("Cái này của ai vậy?", "Whose is this?"), ("Uống cà phê không?", "Do you want a coffee?"), ("Xong chưa em?", "Are you done yet?"), ("Sao hôm qua về trễ vậy?", "Why were you home so late?")]
    for n, (vi, en) in enumerate(BOTH, 1):
        case(f"ask-vi-{n}", "a short question between people, in Vietnamese", "Linh", "nothing: it wasn't for the lamp", (.8, vi)); case(f"ask-en-{n}", "a short question between people, in English", ("Samantha", "Daniel")[n % 2], "nothing: it wasn't for the lamp", (.8, en))
        case(f"vi-{n}", "called, goes on in Vietnamese", "Linh", "understood, and answered in Vietnamese", (.8, f"Hey Lamp, {CALLS[n - 1]}"))
random.Random(540).shuffle(cases)
if NAME.endswith("short"):  # a call opens a talk for a while: each language stands right behind one five times, and never the same question twice in a row
    by = {c["id"]: c for c in cases}; cases = [by[i] for n in range(1, 11) for i in ([f"vi-{n}", f"ask-vi-{n}", f"ask-en-{(n + 4) % 10 + 1}"] if n % 2 else [f"vi-{n}", f"ask-en-{(n + 4) % 10 + 1}", f"ask-vi-{n}"])]
json.dump(cases, open(sys.argv[1].rstrip("/") + f"/{NAME}.json", "w"), indent=0, ensure_ascii=False); print(len(cases), "cases,", sum(len(c["say"]) for c in cases), "lines, some", round(sum(c["max"] + 4 for c in cases) / 60), "minutes at most")
