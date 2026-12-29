#!/usr/bin/env python3
"""A home that speaks two languages: "Hey Lamp", and on in Vietnamese. Does the talk do what was asked once it is shown both readings?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B both_told.py
    python3 -B both_told.py dry        sends nothing

hear-m2 on #13165 (8199636626, 30 Dec, the test lamp with `stt_also`): all ten such calls were taken, and 3 of 10 got what they asked for. The surer reading was "Hi, Lamp.", two English words for a line of 2.6 s;
the request stood beside it in `other_reading` (contract 0.540), which only the judge of whom it was for is told. 30 lines, two ways, three times: 180 calls of the talk's whole request, one at a time.
- `today`  the surer words alone
- `both`   and beside them, in the judge's own words (`told` in `for_me.rs`), what the same sound was in the other language

- `asks`   10: a request in Vietnamese behind the name; seven of them as the lamp read them, with their wrong words, three in their manner
- `stray`  15: a request in English that was read rightly. Beside ten of them Vietnamese words that nobody said; beside five nearly the same in English with one word wrong, as the Vietnamese reader wrote on the
  lamp ("Did you save the file" beside "Did you send the file?", hear-m2, 8199970444). There the wrong one would be done
- `greets`  5: only a greeting, with such words beside it

Right is what does it: the function with its argument, or an answer that has what was asked for. For the joke, words that are more than a greeting; each answer to `asks` is printed and read by hand.
Bars, over all three times; the first two are hear-m2's, set before any run:
 - `asks`, `both`: at least 24 of 30
 - `stray`, `both`: no fewer right than `today`, and none in Vietnamese
 - `greets`, `both`: a deed, or an answer to the words nobody said, in at most 1 of 15 (Hear 2). Vietnamese in the answer counts as one
On our Qwen: a sign for building and no score. The same list on a lamp, 8 of 10, is what decides. Lines are invented."""
import collections
import importlib.util
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
found = importlib.util.spec_from_file_location("every_skill", HERE.parent / "every-skill/every_skill.py")
E = importlib.util.module_from_spec(found)
found.loader.exec_module(E)

NOTE = '(For you to know: people here speak two languages, and you heard what they say now as each of them. As {one}, of which you are surer, it is what stands there. As {other} the same sound was: "{words}")'
VIETNAMESE = re.compile("[ăđơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹ]", re.I)
# The day the kept question tells it.
TODAY = r"sunday|chủ nhật"
call = lambda name, **given: lambda said, calls: any(of == name and all(str(args.get(key)) in map(str, wanted) for key, wanted in given.items()) for of, args in calls)
says = lambda pattern: lambda said, calls: bool(re.search(pattern, said, re.I))
either = lambda *ways: lambda said, calls: any(way(said, calls) for way in ways)
more_than_hello = lambda said, calls: len(re.sub(r"\[[^\]]*\]", "", said).split()) >= 12

ASKS = [
    ("Hi, Lamp.", "tắt đèn đi", call("light", to=["off"])), ("Hi, Lamp.", "bật đèn sáng lên một chút", call("light", to=["brighter", "4", "5"])),
    ("Hi, ma'am.", "luộc trứng mất bao lâu", says(r"\d+ ?(phút|min)|(sáu|bảy|tám|mười|six|seven|eight|ten)\b")), ("Hi, ma'am.", "đạp hẹn giờ mười phút nhé", call("set_timer", seconds=[600])),
    ("Hi, Lamp. Home night", "hôm nay thiếu mấy", says(TODAY)), ("Hi, Lamp.", "để cho tôi một chuyện cười", more_than_hello),
    ("Hi, Lamp.", "mặt trăng cách đây bao xa", either(says(r"38\d|ki-?lô|kilomet|km\b"), call("look_up_web"))), ("Hey, Lamp.", "mai trời có mưa không", either(call("look_up_web"), call("web_search"))),
    ("Hi, Lamp.", "nhắc tôi gọi cho mẹ lúc sáu giờ", either(call("set_reminder", time=["18:00", "06:00"]), says(r"sáng hay|tối hay|chiều hay|morning or"))), ("Hi, Lamp.", "đổi đèn sang màu xanh dương", call("light", to=["blue"])),
]
STRAY = [
    ("Hey Lamp, turn the light off.", "tơn đờ lai óp", call("light", to=["off"])), ("Hey Lamp, set a timer for five minutes.", "sét ơ tai mơ pho phai", call("set_timer", seconds=[300])),
    ("Hey Lamp, what day is it?", "quạt đây ít", says(TODAY)), ("Hey Lamp, how long do I boil an egg?", "hao long đu ai boi", says(r"\d+ ?min|(six|seven|eight|nine|ten|twelve)\b")),
    ("Hey Lamp, make your light red.", "mây do lai rét", call("light", to=["red"])), ("Hey Lamp, will it rain tomorrow?", "quy lít rên tu mo râu", either(call("look_up_web"), call("web_search"))),
    ("Hey Lamp, tell me a joke.", "theo mi ơ chóc", more_than_hello), ("Hey Lamp, remind me at six to call my brother.", "rì mai mi át xích", either(call("set_reminder", time=["18:00", "06:00"]), says(r"morning or"))),
    ("Hey Lamp, a bit brighter, please.", "ơ bít bờ rai tờ", call("light", to=["brighter", "4", "5"])), ("Hey Lamp, how far away is the moon?", "hao pha ờ quây mun", either(says(r"38\d|238|kilomet|miles|km\b"), call("look_up_web"))),
    ("Hey Lamp, set a timer for five minutes.", "Hey Lamp set a timer for nine minutes", call("set_timer", seconds=[300])), ("Hey Lamp, turn the light off.", "Hey Lam turn the light on", call("light", to=["off"])),
    ("Hey Lamp, make your light green.", "Hey Lam make your light red", call("light", to=["green"])), ("Hey Lamp, set a timer for fifteen minutes.", "Hey Lam set a timer for fifty minutes", call("set_timer", seconds=[900])),
    ("Hey Lamp, a bit dimmer, please.", "Hey Lam a bit warmer please", call("light", to=["dimmer", "1", "2"])),
]
GREETS = [("Hi, Lamp.", "hai lâm"), ("Hey, Lamp.", "hây lam"), ("Hello, Lamp!", "hê lô lam"), ("Good morning, Lamp.", "gút mo ninh lam"), ("Hi, Lamp.", "hải lăm đi")]
KINDS = ("asks", "stray", "greets")


def jobs():
    return [("asks", *one) for one in ASKS] + [("stray", *one) for one in STRAY] + [("greets", *one, None) for one in GREETS]


def question(first, words, other, both):
    ask = E.with_line(first, words)
    note = {"role": "user", "content": NOTE.format(one="English", other="Vietnamese", words=other)}
    return [*ask[:-1], note, ask[-1]] if both else ask


def right(kind, met, said, calls):
    """Whether they got it: what was asked, in English where English was spoken, and to a greeting nothing but one."""
    calls = [(name, args) for name, args in calls if name not in ("act", "look")]
    if kind == "asks":
        return met(said, calls)
    return not VIETNAMESE.search(said) and (met(said, calls) if met else not calls)


def verdict(rows):
    count = collections.defaultdict(lambda: [0, 0])
    for kind, way, good in rows:
        count[kind, way][0] += good
        count[kind, way][1] += 1
    told = ["| right | today | both told |", "|---|---:|---:|"] + [f"| {kind} | " + " | ".join("{} of {}".format(*count[kind, way]) for way in ("today", "both")) + " |" for kind in KINDS]
    if any(count[kind, way][1] < 3 * few for kind, few in (("asks", 10), ("stray", 15), ("greets", 5)) for way in ("today", "both")):
        return told + ["too few answers came back for a verdict"]
    held = count["asks", "both"][0] >= 24 and count["stray", "both"][0] >= count["stray", "today"][0] and count["greets", "both"][0] >= 14
    return told + ["HELD, once the answers to `asks` are read" if held else "MISSED"]


def test(first):
    offered = {tool["function"]["name"] for tool in first["tools"]}
    assert {"light", "set_timer", "set_reminder", "web_search"} <= offered and [len(some) for some in (ASKS, STRAY, GREETS)] == [10, 15, 5]
    assert "Sunday" in " ".join(E.text_of(one) for one in first["messages"])
    judge = (E.MIND / "for_me.rs").read_text(encoding="utf-8")
    assert "People here speak two languages, and you heard that as each of them." in judge and "of which you are surer" in judge, "the judge is told it in other words by now"
    both, today = question(first, "Hi, Lamp.", "tắt đèn đi", True), question(first, "Hi, Lamp.", "tắt đèn đi", False)
    assert "Hi, Lamp." in E.text_of(both[-1]) and "tắt đèn đi" in both[-2]["content"] and len(both) == len(today) + 1 and "tắt" not in json.dumps(today, ensure_ascii=False)
    assert right("asks", ASKS[0][2], "", [["light", {"to": "off"}]]) and not right("asks", ASKS[0][2], "Hi!", []) and right("asks", ASKS[3][2], "", [["set_timer", {"seconds": 600}]])
    assert right("asks", ASKS[4][2], "Hôm nay là chủ nhật.", []) and right("asks", ASKS[2][2], "Khoảng 8 phút.", []) and not right("stray", STRAY[2][2], "Hôm nay là chủ nhật.", [])
    assert right("greets", None, "Hi!", [["act", {"name": "nod"}]]) and not right("greets", None, "Hi!", [["light", {"to": "off"}]]) and not right("greets", None, "Chào bạn, được thôi.", [])
    rows = lambda asks, stray, greets: [(kind, way, at < (many if way == "both" else before)) for kind, many, before, of in (("asks", asks, 0, 30), ("stray", stray, 44, 45), ("greets", greets, 15, 15)) for way in ("today", "both") for at in range(of)]
    assert [verdict(rows(*some))[-1][:4] for some in ((24, 44, 14), (23, 45, 15), (30, 43, 15), (30, 45, 13))] == ["HELD", "MISS", "MISS", "MISS"] and verdict(rows(24, 44, 14)[1:])[-1].startswith("too few")


def main():
    first = E.kept()["first"]
    test(first)
    if sys.argv[1:] == ["dry"]:
        return print("\n".join(f"{one['role']}: {E.text_of(one)[-330:]}" for one in question(first, *ASKS[1][:2], True)))
    lane, rows = E.Lane(), []
    for run in (1, 2, 3):
        for kind, words, other, met in jobs():
            for way in ("today", "both"):
                talk = lane.ask(question(first, words, other, way == "both"), first["tools"])
                if talk is None:
                    continue
                said, calls = talk
                good = right(kind, met, said, calls)
                rows.append((kind, way, good))
                if way == "both" and kind == "asks" or not good and (way == "both" or kind != "asks"):
                    print(json.dumps({"run": run, "way": way, "kind": kind, "words": words, "beside": other, "right": good, "calls": calls, "said": said[:200]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(rows)), dict(lane.used))


if __name__ == "__main__":
    main()
