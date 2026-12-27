#!/usr/bin/env python3
"""Whose was the line that took an unheard answer away? (`os/docs/an-owed-answer.md`, #13006 8121742217, 1)

    python3 -IB took_along.py LIST.txt [LIST.txt ...]    # lines as "20:40:13.34 hearing/line {...}": hearing/line, call/verdict, mind/decision

It asks no model and prints counts alone, no words and no ids. An answer counts that was decided, of which nobody heard a word (`said: false` after
`said: true`), and whose line is among the `also` of a later decision: the later line took it along. By the number of the voice on both lines: the same, another, or
none on one of them. For each also whether the first line called the lamp, and how long after its end somebody heard an answer to it.
"""
import collections
import json
import statistics
import sys


def read(path):
    with open(path, encoding="utf-8", errors="replace") as lines:
        for line in lines:
            parts = line.rstrip("\n").split(None, 2)
            if len(parts) == 3 and parts[1] in ("hearing/line", "call/verdict", "mind/decision"):
                try:
                    hour, minute, second = parts[0].split(":")
                    yield int(hour) * 3600 + int(minute) * 60 + float(second), parts[1], json.loads(parts[2])
                except ValueError:
                    continue


def main():
    whose, called, waited, answers = collections.Counter(), collections.Counter(), [], 0
    for path in sys.argv[1:]:
        voice, over, by_call, decided, lost, heard = {}, {}, {}, set(), {}, {}
        for at, topic, told in read(path):
            if topic == "hearing/line" and told.get("final"):
                voice[told["line"]] = (told.get("sound") or {}).get("voice") or voice.get(told["line"])
                over.setdefault(told["line"], at)
            elif topic == "call/verdict" and told.get("settled") and told["called"].get("open"):
                by_call[told["line"]] = told["called"].get("why") != "for_me"
            elif topic == "mind/decision" and told.get("cause") == "line":
                line, also = told["cause_id"], told.get("also") or []
                if told.get("said"):
                    if told["id"] not in decided:
                        answers += 1
                        for old in also:
                            if old in lost and lost[old] is None:
                                lost[old] = line
                    decided.add(told["id"])
                    if told.get("over"):
                        for one in [line, *also]:
                            heard.setdefault(one, at)
                elif told["id"] in decided and line not in heard:
                    lost.setdefault(line, None)
        for old, new in lost.items():
            if new is None:
                continue
            one, two = voice.get(old), voice.get(new)
            kind = "nobody can tell" if not one or not two else "the same voice" if one == two else "another voice"
            whose[kind] += 1
            called[kind] += bool(by_call.get(old))
            if old in heard and old in over:
                waited.append(heard[old] - over[old])
    print(f"answers begun {answers}; taken along unheard by a newer line {sum(whose.values())}")
    for kind in ("the same voice", "another voice", "nobody can tell"):
        print(f"  {kind:16}{whose[kind]:4}, of lines that called the lamp {called[kind]}")
    if waited:
        print(f"until an answer to them was over: middle {statistics.median(waited):.1f} s, longest {max(waited):.1f} s")


if __name__ == "__main__":
    main()
