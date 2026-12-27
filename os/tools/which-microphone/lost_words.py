"""lost_words.py RUN... : which played words of a list came out otherwise, line by line, in the first reading and in the last.

RUN: a folder of a list played to the lamp, with cases.jsonl (`said`: from, to, words) and bus.jsonl (.gz too).
It prints the played words that are missing (they are the list's own, invented), and never what was written in their place."""
import collections, json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from loudness import opened, words as plain


def words(text):
    """Its plain words; "any more" and "anymore" are one."""
    return " ".join(plain(text)).replace("any more", "anymore").split()


def main(runs):
    lost, lines, first_right, last_right, unheard = collections.Counter(), 0, 0, 0, 0
    print("| line | voice | over the room, dB | lost in the first reading | lost in the last |\n|---|---|---:|---|---|")
    for run in runs:
        read = {}
        for text in opened(run + "/bus.jsonl"):
            if '"hearing/line"' not in text[:90]:
                continue
            event = json.loads(text)
            body = event.get("b") or {}
            line = read.setdefault(body.get("line"), {"at": event["at"], "words": [], "db": None})
            if body.get("words") and not body.get("since_name") and (body.get("final") or body.get("until_us")):
                line["words"].append(words(body["words"]))
            line["db"] = (body.get("sound") or {}).get("over_room_db") or line["db"]
        used = set()
        for case in (json.loads(text) for text in opened(run + "/cases.jsonl") if text.strip()):
            for said in case.get("said") or []:
                fits = [one for one in read if one not in used and said["from"] - 500 <= read[one]["at"] <= said["to"] + 1_500]
                lines += 1
                if not fits:
                    unheard += 1
                    print(f"| {case['id']} | {said.get('voice') or case.get('voice') or '?'} | | no line of its own | |")
                    continue
                one = min(fits, key=lambda one: abs(read[one]["at"] - said["from"]))
                used.add(one)
                wanted = words(said["words"])
                missing = lambda got: list((collections.Counter(wanted) - collections.Counter(got)).elements())
                readings = read[one]["words"] or [[]]
                a, b = missing(readings[0]), missing(readings[-1])
                first_right, last_right = first_right + (not a), last_right + (not b)
                lost.update(b)
                if a or b:
                    print(f"| {case['id']} | {said.get('voice') or case.get('voice') or '?'} | {read[one]['db']} | {' '.join(a) or '–'} | {' '.join(b) or '–'} |")
    print(f"\n{lines} lines, {unheard} without one of their own. Every played word there: {first_right} in the first reading, {last_right} in the last.")
    print("Lost in the last: " + ", ".join(f"{word} {n}" for word, n in lost.most_common()))


if __name__ == "__main__":
    sys.exit(__doc__) if len(sys.argv) < 2 else main(sys.argv[1:])
