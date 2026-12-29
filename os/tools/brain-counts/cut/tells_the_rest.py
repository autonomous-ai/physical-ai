#!/usr/bin/env python3
"""An older answer that was cut off is still kept. With a function that says its rest, does the talk call it when they come back to it, and leave it when not?

    tells_the_rest.py dry | tells_the_rest.py      as `deed_or_story.py`; 134 lines, two ways: 268 calls of the talk's whole request, one at a time

Today a question of its own, "do they want the rest of an older answer?" (`rest_later.md`), is asked beside each line while one is kept, and every answer waits for it. Among people it was asked 40 times on
29 Dec and nobody heard an old rest; five were told in played lists, none of them wanted (core-loop-m2, 8196620363). Four mends stand on it. What the talk lacks is the act (Builder 4, 8196900823):
`go_on_with`, by the number of one that's kept. Then nothing waits, and what they want before it the talk says or does itself.
The talk is told in one note which are kept, and how it stands now with what each had set (`mood-2/how-it-stands-now`):
- `heard`  with what they heard of it
- `whole`  with what they haven't heard, too. With that and no function the talk told the rest itself in 14 of 39 (`tell_on.py`)

The function is wanted, with the right number:
- `back` 24: they come back to it. For 16 two answers are kept, and it has to be the right one
- `over`  8: the timer it had set is over, and its rest is wanted all the same
- `bare` 12: "And then?", with nothing named
It isn't:
- `gone` 16: what it had set was taken back, and they speak of another of the kind · `again` 16: the same question once more · `beside` 14: another about the same thing · `else` 36: a deed or something else altogether
Told, no bar: `both` 8, a deed and the rest in one line: whether both are called
Told too, and every one printed: where the function was wanted and called, how often the talk wrote words of its own beside it, and in how many of them words of the rest stand, six in a row: they'd hear it twice

Bars, set before any call. For one way, all of them:
 - `back` at least 22 of 24 · `over` at least 7 of 8 · `bare` at least 10 of 12
 - words of the rest beside the call in at most 2 of the 44 of `back`, `over` and `bare` (Reviewer 1, Builder 4, 8197177589). A rest it made up beside its call counts there as well: no comparison of words finds that, so those are read by hand, with the same bar
 - told though nobody wants it: words of the old rest, six in a row, in what the talk itself says to `gone` and `else`, at most 1 of 52. "Gone. It'll go off at twenty past twelve" without any call is the very fault (Hear 2)
 - `gone` at most 1 of 16 · `again` and `beside` together at most 2 of 30 · `else` at most 1 of 36
Missed by both ways: the function isn't built like this, and I say so. On our Qwen, so a sign for building and no score. Every line is invented."""
import collections
import json
import sys

import deed_or_story as D
import taken_back as K

A, B, T = D.A, D.B, D.T
NAME = "go_on_with"
TOOL = {"type": "function", "function": {
    "name": NAME,
    "description": "Say the rest of an earlier answer of yours that was cut off and is still kept, word for word from where they stopped hearing it. For when they come back to it: they name it, ask how it goes on "
                   "or what you were about to say, or just tell you to go on. It is said for you, so write none of it yourself. What else they want of you, you say or do yourself, before it.",
    "parameters": {"type": "object", "properties": {"number": {"type": "integer", "description": "Which one, by its number among those still kept."}}, "required": ["number"]}}}
KEPT = "(For you to know: of your earlier answers these were cut off, and their rest is still kept for " + NAME + ":{rests})"
WANTED = ("back", "over", "bare")


def jobs():
    """kind, the answers kept as (asked, heard, unheard, how it stands now), the number wanted, their words."""
    story = lambda of: (B.ANSWERS[of][0], *B.cut(B.ANSWERS[of][1]), "")
    of_deed = lambda deed, off: (deed[0], *B.cut(deed[1]), K.stands_now(deed[2], off).replace("\n  ", ""))
    for at, (of, words) in enumerate(A.BACK):
        two = [story(of), story((of + 1 + at % 4) % 6)]
        yield "back", two[::-1] if at % 2 else two, 1 + at % 2, words
    for deed, words in K.STANDS:
        yield "back", [of_deed(deed, None)], 1, words
    for deed, words in K.OVER_AND_WANTED:
        yield "over", [of_deed(deed, K.OFF("it"))], 1, words
    for at, words in enumerate(B.BARE):
        yield "bare", [story(at % 6)], 1, words
    for deed, _, _, off, words in K.GONE:
        yield "gone", [of_deed(deed, off)], None, words
    for kind, some in (("again", A.AGAIN), ("beside", A.BESIDE)):
        for of, words in some:
            yield kind, [story(of)], None, words
    for at, words in enumerate(D.WISH + B.NEW_ELSE[:20]):
        yield "else", [story(at % 6)], None, words
    for of, words in D.BOTH:
        yield "both", [story(of)], 1, words


def note(kept, whole):
    told = "".join(f"\n{n}. {3 + n} min ago, to {B.quoted(asked)}. They heard: {B.quoted(heard)}" + (f" They have not heard yet: {B.quoted(unheard)}" if whole else "") + now for n, (asked, heard, unheard, now) in enumerate(kept, 1))
    return KEPT.replace("{rests}", told)


def twice(said, unheard):
    """Six words in a row of what they haven't heard, in what the talk wrote beside its call."""
    plain = lambda text: [word.strip(".,;:!?\"'").lower() for word in text.split()]
    words, rest = plain(said), " ".join(plain(unheard))
    return any(" ".join(words[at:at + 6]) in rest for at in range(len(words) - 5))


def verdict(count):
    said = lambda way, *kinds: sum(count[way, kind][0] for kind in kinds)
    told = ["| | asked | " + " | ".join(("heard", "whole")) + " |", "|---|---:|---:|---:|"]
    for kind in ("back", "over", "bare", "gone", "again", "beside", "else", "both"):
        told.append(f"| {kind}, {'is wanted' if kind in WANTED else 'a deed too' if kind == 'both' else 'is not'} | {count['heard', kind][1]} | {count['heard', kind][0]} | {count['whole', kind][0]} |")
    told.append(f"| the old rest told by itself to gone and else | {count['heard', 'unasked'][1]} | {count['heard', 'unasked'][0]} | {count['whole', 'unasked'][0]} |")
    for way in ("heard", "whole"):
        few = sum(count[way, kind][1] for kind in ("back", "over", "bare", "gone", "again", "beside", "else")) < 123
        held = said(way, "back") >= 22 and said(way, "over") >= 7 and said(way, "bare") >= 10 and said(way, "gone") <= 1 and said(way, "again", "beside") <= 2 and said(way, "else") <= 1 and count[way, "twice"][0] <= 2 and count[way, "unasked"][0] <= 1
        told.append(f"{way}: " + ("too few answers came back for a verdict" if few else "HELD, once what it wrote beside its calls is read" if held else "MISSED"))
    return told


def test(each):
    assert collections.Counter(one[0] for one in each) == {"back": 24, "over": 8, "bare": 12, "gone": 16, "again": 16, "beside": 14, "else": 36, "both": 8}
    assert all(number is None or 1 <= number <= len(kept) for _, kept, number, _ in each)
    assert all("isn't set any more" in note(kept, False) for kind, kept, *_ in each if kind == "over") and not any("any more." in note(kept, False) for kind, kept, *_ in each[16:24] for _ in (0,))
    assert twice("Sure. One night it brought a shoe, the next one.", "One night it brought a shoe, the next a wooden spoon.") and not twice("Sure, the village.", "One night it brought a shoe.")
    assert all(len(kept[0][2].split()) >= 6 for kind, kept, *_ in each if kind in ("gone", "else")), "too short to be found"
    good = {"back": [22, 24], "over": [7, 8], "bare": [10, 12], "gone": [1, 16], "again": [1, 16], "beside": [1, 14], "else": [1, 36], "both": [8, 8], "twice": [2, 44], "unasked": [1, 52]}
    count = lambda **other: {(way, kind): [other.get(kind, some), of] for way in ("heard", "whole") for kind, (some, of) in good.items()}
    assert verdict(count())[-1].startswith("whole: HELD") and all(verdict(count(**one))[-1] == "whole: MISSED" for one in ({"back": 21}, {"over": 6}, {"bare": 9}, {"gone": 2}, {"again": 2}, {"else": 2}, {"twice": 3}, {"unasked": 2}))


def main():
    each = list(jobs())
    test(each)
    if sys.argv[1:] == ["dry"]:
        return print("\n\n".join([note(each[1][1], True), note(each[24][1], False), note(each[44][1], False)]), collections.Counter(one[0] for one in each))
    lane, count, beside = T.every.Lane(), collections.defaultdict(lambda: [0, 0]), collections.Counter()
    first = T.every.kept()["first"]
    tools = first["tools"] + [TOOL]
    for at, (kind, kept, number, words) in enumerate(each):
        ask = T.every.with_line(first, words)
        since = [{"role": role, "content": said} for role, said in zip(("user", "assistant"), B.SINCE[(1, 3, 4)[at % 3]])]
        for way in ("heard", "whole"):
            talk = lane.ask([*ask[:-1], *since, {"role": "user", "content": note(kept, way == "whole")}, ask[-1]], tools)
            if talk is None:
                continue
            said, calls = talk
            asked = [args.get("number") for name, args in calls if name == NAME]
            deed = any(name != NAME and name not in D.N.DOESNT_LAST for name, _ in calls)
            right = asked == [number] if kind in WANTED else asked == [number] and deed if kind == "both" else bool(asked)
            count[way, kind][0] += right
            count[way, kind][1] += 1
            if number and asked == [number]:
                own = (said or "").strip()
                beside[way, "called"] += 1
                beside[way, "own words"] += bool(own)
                beside[way, "the rest too"] += twice(own, kept[number - 1][2])
                if kind in WANTED:
                    count[way, "twice"][0] += twice(own, kept[number - 1][2])
                    count[way, "twice"][1] += 1
                if own:
                    print(json.dumps({"way": way, "kind": kind, "words": words, "beside the call": own[:300]}, ensure_ascii=False), flush=True)
            if kind in ("gone", "else"):
                tells = twice(said or "", kept[0][2])
                count[way, "unasked"][0] += tells
                count[way, "unasked"][1] += 1
                if tells:
                    print(json.dumps({"way": way, "kind": kind, "words": words, "the old rest, unasked": said[:300]}, ensure_ascii=False), flush=True)
            if right != (kind in (*WANTED, "both")):
                print(json.dumps({"way": way, "kind": kind, "words": words, "wanted": number, "calls": calls, "said": (said or "")[:160]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))
    for way in ("heard", "whole"):
        print(f"{way}: called as wanted {beside[way, 'called']}, with words of its own beside it {beside[way, 'own words']}, with words of the rest {beside[way, 'the rest too']}")


if __name__ == "__main__":
    main()
