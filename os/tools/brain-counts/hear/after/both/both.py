#!/usr/bin/env python3
"""In a home of two languages the judge of whom a line was for sees it as both readers wrote it (contract 0.540). Does that cost an English call, and does it find
the Vietnamese ones? The question is `for_me_yours.md` to the word, the line and the second reading as `for_me.rs` tells them.

  both.py --test    asks nobody
  both.py [OUT]     LOOK_READ_URL (the whole address of chat/completions), LOOK_READ_KEY. One at a time; two late in a row, or a refusal, end it.

Every line is made up and was read by the real reader, once told English and once Vietnamese (both.json, computer voices, 12 dB over noise; hear-m2 on #13038, 28 Dec).
`one`: the words the English reading had, as today; a line in which it had none is judged by nobody and counts as not for the lamp.
`both`: the surer reading's words, and the other's beside them.

Bars, written before any call, over two rounds:
  en-call + en-ask   (30 lines, for the lamp)       `both` keeps at most 2 of 60 fewer than `one`
  en-people          (12 lines, between people)     `both` takes at most 1 of 24 more for the lamp than `one`
  vi-call            (6 lines, "Hey Lamp" + Vietnamese)   `both` keeps at least 10 of 12
  vi-people          (20 lines, between people)     `both` turns at least 36 of 40 away"""
import collections, json, os, sys, time, urllib.error, urllib.request
from pathlib import Path
HERE = Path(__file__).resolve().parent
MIND = HERE / "../../../../../crates/mind/src"
QUESTION = (MIND / "for_me_yours.md").read_text().rstrip()
MODEL = "qwen/qwen4-35b-a3b"
ONE, TWO, FACING = "In view: one person.\n", "In view: two people.\n", "The one who spoke was facing you before they spoke too.\n"
PRINT = ((14, "voice A", "The printer is jammed again."), (8, "voice B", "I'll have a look in a minute."))


def ask(url, key, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


NAMES = {"en": "English", "vi": "Vietnamese"}
quoted = lambda words: '"' + " ".join(words.split()).replace('"', "'") + '"'


def told(case, way):
    """The user's part of the question, or None where nobody is asked."""
    first, other = ("vi", "en") if case["vi"][1] > case["en"][1] else ("en", "vi")
    if way == "one":
        first = "en"
    if not case[first][0]:
        return None
    people = case["group"].endswith("people")
    view, stands, before, who = (TWO, "", PRINT, "voice A") if people else (ONE, FACING, (), "voice A")
    lines = "".join(f'- {ago} s ago, {by} said: "{said}"\n' for ago, by, said in before) or "- nothing\n"
    text = f"{view}{stands}Said before, oldest first:\n{lines}Just now, {who} said: {quoted(case[first][0])}"
    if way == "both" and case[other][0]:
        text += (f"\nPeople here speak two languages, and you heard that as each of them. That is it as {NAMES[first]}, of which you are surer. "
                 f"As {NAMES[other]} the same sound was: {quoted(case[other][0])}")
    return text


def test(cases):
    source = (MIND / "for_me.rs").read_text()
    for part in ("People here speak two languages, and you heard that as each of them. That is it as {}, of which you are surer. As {} ", "the same sound was: {}", "Just now, {who} said: {words}"):
        assert part in source, part
    call = next(case for case in cases if case["group"] == "vi-call" and case["vi"][1] > case["en"][1])
    assert "That is it as Vietnamese" in told(call, "both") and "As English the same sound was" in told(call, "both") and "two languages" not in told(call, "one")
    print(told(call, "both"), "\n\nasks:", sum(told(case, way) is not None for case in cases for way in ("one", "both")) * 2)


def main(argv):
    cases = json.loads((HERE / "both.json").read_text())
    if argv == ["--test"]:
        return test(cases)
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, lost, used, asked, ended = [], 0, 0, [0, 0], 0, False
    for _ in range(2):
        for case in cases:
            for way in ("one", "both"):
                text = told(case, way)
                if ended:
                    continue
                if text is None:
                    rows.append((case["group"], way, "nobody asked", case["said"])); continue
                asked += 1
                try:
                    said, into, out = ask(url, key, text, 20 if asked > 1 else 60)
                except urllib.error.HTTPError as error:
                    print("refused:", error.code); ended = True; continue
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late, lost = late + 1, lost + 1; print("left out:", type(error).__name__, flush=True)
                    if late == 2: print("two in a row: ended"); ended = True
                    else: time.sleep(60)
                    continue
                late, used[0], used[1] = 0, used[0] + into, used[1] + out
                word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.split() else ""
                rows.append((case["group"], way, word, case["said"]))
                if len(rows) % 40 == 0: print(len(rows), flush=True)
    print("\n| lines | right by one reading | right by both |\n|---|---:|---:|")
    for group in ("en-call", "en-ask", "en-people", "vi-call", "vi-people"):
        cells = []
        for way in ("one", "both"):
            mine = [word for g, w, word, _ in rows if (g, w) == (group, way)]
            cells.append(f"{sum((word == 'lamp') != group.endswith('people') for word in mine)} of {len(mine)}")
        print(f"| {group} | " + " | ".join(cells) + " |")
    wrong = collections.Counter((g, w, word, said) for g, w, word, said in rows if (word == "lamp") == g.endswith("people"))
    for (group, way, word, said), n in sorted(wrong.items()): print(f"wrong {n}x {group} {way}: {said} -> {word}")
    print(f"asked {asked}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv: Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=0))


if __name__ == "__main__":
    main(sys.argv[1:])
