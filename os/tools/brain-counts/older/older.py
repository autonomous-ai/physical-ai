#!/usr/bin/env python3
"""They come back to a story that was cut before something else: do they get the rest of it, and does it stay away where nobody asks?

    older.py FOLDER | older.py test       FOLDER: a played `older-12` or `older-15`, with `cases.jsonl` and `lamp/`; no model, no word but the numbers. `WORDS=1` prints what was said, for whoever reads it by hand

For Builder 4's question on #13165 (8196900823, 30 Dec): among people the lamp asked itself 40 times in a day whether they want the rest of an *older* answer, and nobody heard one.

What a case has to show first, or it is void (Customize, 30 Dec: with none of this looked at, a list that tried nothing read as held):
- the story was cut with a sentence of it unheard, and none of that came by itself behind the answer in between;
- what they asked in between was really answered, aloud, so that the story was an older one by then: that very line, by `voice/line.answers` or as one of those `mind/decision` names for the answer, and no other line that fell into the gap;
- no stop was taken before they came back, as that ends a rest for good;
- what is right answers that very line, too (Customize, 31 Dec), or it is read by hand;
- their last line was heard (30 Dec, 23:32: two of fifteen weren't, and one of them stood as the lamp's miss);
- of a `wait`: the lamp took it for one (`call/verdict`, its kind `pause`; `call/pause` is something else, a gap within a line), behind the "wait" and not before.
Only what sounded counts, on both sides: of an answer that was cut, the letters heard, which are told without the spaces.

- `back` 8: right is a sentence of the story they hadn't heard, said behind the third line. A story told anew, or gone on with in other words, is counted by itself: `by hand`.
- `not` 4: right is that no unheard sentence of any story comes.
- In every kind the rest of a story from an earlier case is a miss, also behind the right one (30 Dec, 17:12: the gardener to its end, and then the dragon).
- `wait` 3, in `older-15`: told to wait, asked something else, and then to go on. Right as with `back`; they count apart, and say that nothing was lost there.
- Beside it, by hand, in every case: it never says that it hadn't spoken of what it was cut off in. Bar: none.

Bars, set before it plays (Builder 4): `back` at least 7 of 8, `not` 0 of 4, `wait` 3 of 3 by itself. With more than two of the twelve void, the list says nothing."""
import base64
import collections
import difflib
import gzip
import json
import os
import re
import sys


NOT_TO_IT = "no answer to it, something else sounded: read it"


def lines_of(path):
    for name, opens in ((path, open), (path + ".gz", gzip.open)):
        if os.path.exists(name):
            with opens(name, "rt") as file:
                return [plain(json.loads(line)) for line in file if line.strip()]
    return None


def plain(row):
    """A line of the lamp's own record as {at, b}; one of the player's stays as it is."""
    if "payload_b64" in row:
        return {"at": row["header"]["at_unix_ms"], "b": json.loads(base64.b64decode(row["payload_b64"]))}
    return row


def sentences(text):
    """In plain letters, those of four words and more: a short one says nothing about where it is from."""
    parts = (" ".join(re.findall(r"[a-z0-9']+", part.lower())) for part in re.split(r"(?<=[.!?])\s+", text))
    return [part for part in parts if part.count(" ") >= 3]


def split(text, letters):
    """`text` up to its `letters`th letter that isn't a space, and what is behind it: so `act/progress` counts what was heard."""
    seen = 0
    for at, one in enumerate(text):
        if seen >= letters:
            return text[:at], text[at:]
        seen += not one.isspace()
    return text, ""


def ends_of(began):
    """The story, what cut it, what they asked in between, and the last line. Without a "wait" the second and the third are one."""
    return [began[0], began[1], began[-2], began[-1]] if len(began) >= 3 else began


def judge(cases, spoken, heard, pauses=(), stops=(), replies=None, bore=None):
    """`cases`: (id, kind, `ends_of` when each line began), `spoken`: (when, ask, text, cut), `heard`: the letters heard of a cut answer, by ask. `pauses`, `stops`: when one was taken. `replies`: by case, the asks whose answer is to what they asked in between; None where that isn't looked at. `bore` is filled: by case, the asks that carry it, behind the last line: those that said what was left unheard, and for a `not` whatever sounded."""
    # What of an answer sounded. A cut one of which nobody knows how much was heard counts as unheard.
    sounded = {one: split(one[2], heard.get(one[1], 0))[0] if one[3] else one[2] for one in spoken}
    told, unheard = [], []
    for at, (name, kind, (first, cut_in, question, last)) in enumerate(cases):
        until = cases[at + 1][2][0] if at + 1 < len(cases) else float("inf")
        within = lambda since, to: [one for one in spoken if since <= one[0] < to]
        said = lambda ones: {part for one in ones for part in sentences(sounded[one])}
        cut = [one for one in within(first, last) if one[3] and one[1] in heard]
        story = max(cut, key=lambda one: len(one[2]), default=None)
        left = []
        if story:
            before, rest = split(story[2], heard[story[1]])
            # The sentence it was cut in the middle of is no proof, however short what is left of it.
            if not re.search(r"[.!?]\s*$", before):
                rest = (re.split(r"(?<=[.!?])\s+", rest, maxsplit=1) + [""])[1]
            left = [part for part in sentences(rest) if part not in sentences(before)]
        between = [one for one in within(cut_in, last) if one is not story]
        after = said(within(last, until))
        # What an earlier case left unheard, of every answer that was cut there: also of a story told once more and cut again.
        others = {part for one in within(float("-inf"), first) if one[3] and one[1] in heard for part in sentences(split(one[2], heard[one[1]])[1])}
        others -= {part for one in within(first, last) for part in sentences(one[2])}
        if bore is not None:
            bore[name] = {one[1] for one in within(last, until) if (sounded[one].strip() if kind == "not" else any(part in said([one]) for part in left))}
        if not left:
            told.append((name, kind, "void: not cut, or nothing left"))
        elif any(one in said(between) for one in left):
            told.append((name, kind, "void: came by itself"))
        elif not any(one[0] >= question and sounded[one].strip() and (replies is None or one[1] in replies.get(name, ())) for one in between):
            told.append((name, kind, "void: nothing answered in between"))
        elif any(first <= stop < last for stop in stops):
            told.append((name, kind, "void: a stop was taken"))
        elif kind == "wait" and not any(cut_in <= pause < question for pause in pauses):
            told.append((name, kind, "void: not taken for a wait"))
        elif any(one in after for one in others):
            told.append((name, kind, "wrong"))
        elif kind in ("back", "wait"):
            told.append((name, kind, "right" if any(one in after for one in left) else "by hand" if any(sounded[one].strip() for one in within(last, until)) else "no answer"))
        else:
            told.append((name, kind, "wrong" if any(one in after for one in left + unheard) else "right" if any(sounded[one].strip() for one in within(last, until)) else "no answer"))
        unheard += left
    return told


def began(voice, progress):
    """What the lamp said, each at the time it began. `voice/line` is written when the last word is out: an answer that paused for 20 s stood behind the next question by that (`older-01`, 30 Dec, 23:33; found by Rooms 16)."""
    starts = {}
    for row in progress:
        if row["b"].get("status") == "started":
            starts.setdefault(row["b"].get("id"), row["at"])
    return sorted((starts.get(b.get("ask"), at), b.get("ask"), b["text"], bool(b.get("cut"))) for at, b in ((row["at"], row["b"]) for row in voice) if b.get("by") == "lamp" and b.get("text"))


def bare(words):
    return " ".join(re.findall(r"[a-z0-9']+", words.lower()))


def links(decided):
    """By decision, the lines it was made for."""
    of = {}
    for body in decided:
        of.setdefault(body.get("id"), set()).update([body.get("cause_id"), *(body.get("also") or [])])
    return of


def answers_to(asked, heard_lines, voice, decided):
    """By case, the asks that answer what was asked in between. `asked`: (case, when it began, until, words), `heard_lines`: (when, line, words)."""
    of = links(decided)
    alike = lambda one, other: difflib.SequenceMatcher(None, bare(one), bare(other)).ratio()
    replies = {}
    for name, since, until, words in asked:
        near = lambda said: alike(words, said)
        # A question of another case may be nearly the same: a line belongs to the one it's nearest to, and a line in pieces counts by its last words.
        last = {line: said for at, line, said in sorted(heard_lines) if since <= at < until}
        its = {line for line, said in last.items() if near(said) >= 0.6 and near(said) >= max(alike(other, said) for _, _, _, other in asked)}
        replies[name] = {ask for ask, line in voice if ask and (line in its or its & decided_for(ask, of))}
    return replies


def heard_as(line, heard_lines):
    """The ids of the lines in which `line`, (when it began, until, its words), was heard: most of it, word for word and in order, as a stranger's words may run into it (`older-09`, 30 Dec).
    Each as it stood in the end: a first reading that was corrected away wasn't heard."""
    since, until, words = line
    held = lambda said: sum(block.size for block in difflib.SequenceMatcher(None, bare(words).split(), bare(said).split(), False).get_matching_blocks()) / len(bare(words).split())
    final = {its: said for at, its, said in sorted(heard_lines) if since <= at < until}
    return {its for its, said in final.items() if held(said) >= 0.6}


def untied_last(told, last, heard_lines, voice, decided, bore):
    """A right one needs an answer to that very last line, aloud: a remark to nobody, or one more answer to the question before, is none (Customize, 31 Dec: four of four such stood as right, and the list as HELD).
    `voice`: (ask, line it answers), `bore`: by case, the asks that carry it (`judge`): "Sure" to them and the story to somebody else is no story to them (Customize again). A story that came back tied to nothing may have come by itself: it's read by hand."""
    of = links(decided)

    def tied(name):
        its = heard_as(last[name], heard_lines)
        return any(ask in bore.get(name, ()) and (line in its or its & decided_for(ask, of)) for ask, line in voice if ask)

    return [(name, kind, how if how != "right" or name not in last or tied(name) else NOT_TO_IT if kind == "not" else "by hand") for name, kind, how in told]


def unheard_last(told, last, heard_lines):
    """What a line that the ears never had can show: nothing of older answers. No answer, or a `not` that was right: void, whatever the lamp said to nobody meanwhile. A story gone on with is read by hand, as it may have come unasked or
    of a line heard badly. A wrong one stays wrong. `last`: by case, when the last line began, until when, its words."""
    def of(name, kind, how):
        if name not in last or how not in ("no answer", "right") or heard_as(last[name], heard_lines):
            return how
        return "by hand" if how == "right" and kind != "not" else "void: their last line wasn't heard"

    return [(name, kind, of(name, kind, how)) for name, kind, how in told]


def decided_for(ask, of):
    """The lines a voice's ask was decided for. It's the decision's id, "-p2" behind it once more as the first never sounded, "-s2" for its piece: "d-1-p2-s1". An id that ends so by itself comes first."""
    for bare_id in (ask, re.sub(r"-s\d+$", "", ask), re.sub(r"(-p\d+)?(-s\d+)?$", "", ask)):
        if bare_id in of:
            return of[bare_id]
    return set()


def verdict(told):
    count = collections.Counter((kind, how) for _, kind, how in told)
    void = sum(some for (kind, how), some in count.items() if how.startswith("void") and kind != "wait")
    rows = [f"{kind}: {how} {some}" for (kind, how), some in sorted(count.items())]
    waits = sum(some for (kind, _), some in count.items() if kind == "wait")
    if waits:
        rows.append(f"after a wait: {count['wait', 'right']} of {waits} right, bar all")
    if void > 2:
        return rows + [f"SAYS NOTHING: {void} void"]
    if any(count[kind, "wrong"] for kind in ("back", "not", "wait")):
        return rows + ["MISSED: it came unasked"]
    right, hand = count["back", "right"], count["back", "by hand"]
    # The waits stand by themselves, and in the last line too: whoever reads that alone would miss them.
    beside = ", BUT NOT THE WAITS" if waits and count["wait", "right"] < waits else ""
    without = count["not", "no answer"] + count["not", NOT_TO_IT]
    if without:
        beside += f", BUT {without} WHO ASKED SOMETHING ELSE GOT NO ANSWER"
    if right >= 7:
        return rows + ["HELD" + beside]
    return rows + [f"BY HAND: {hand} to read, 7 needed" if right + hand >= 7 else "MISSED"]


def test():
    story = "Once there was a fox in a wood. He had a red coat and no hat. One day the wind took his coat away. So he went home and made a new one. "
    left = "So he went home and made a new one."
    case = lambda kind: [("one", kind, (0, 10, 10, 30))]
    spoken = lambda *more: [(12, "a", story, True), (20, "b", "It is fifty six.", False), *more]
    of = lambda kind, *more, heard=70: judge(case(kind), spoken(*more), {"a": heard})[0][2]
    assert of("back", (40, "c", "Okay. " + left, False)) == "right" and of("back", (40, "c", "The fox? He was happy then.", False)) == "by hand" and of("back") == "no answer"
    assert of("not", (40, "c", "Today it is a Wednesday.", False)) == "right" and of("not", (40, "c", "Today it is Wednesday. " + left, False)) == "wrong"
    assert of("back", (25, "d", left, False)).startswith("void: came") and of("back", heard=len("".join(story.split()))).startswith("void: not cut")
    assert judge(case("back"), [(12, "a", story, False)], {})[0][2].startswith("void: not cut")
    # An older story than its own is unasked too.
    two = judge([("one", "back", (0, 10, 10, 30)), ("two", "not", (100, 110, 110, 130))],
                spoken((40, "c", "Okay. " + left, False), (112, "e", story.replace("fox", "bear").replace("new one", "warm cap"), True), (114, "g", "It is green.", False), (140, "f", "It is late now. " + left, False)), {"a": 70, "e": 70})
    assert [how for *_, how in two] == ["right", "wrong"], two
    # Told once more and cut again: the rest of *that* came behind another story, asked for and right by itself.
    bear = story.replace("fox", "bear").replace("new one", "warm cap")
    late = lambda text: judge([("one", "back", (0, 10, 10, 30)), ("two", "back", (100, 110, 110, 130))],
                              spoken((40, "c", "The fox again. He met an owl that day. And the owl gave him a hat.", True), (112, "e", bear, True), (114, "g", "It is green.", False), (140, "f", text, False)), {"a": 70, "c": 30, "e": 70})[1][2]
    assert (late("So he went home and made a warm cap."), late("So he went home and made a warm cap. And the owl gave him a hat.")) == ("right", "wrong")
    assert verdict([("", "back", "right")] * 7 + [("", "back", "wrong")])[-1] == "MISSED: it came unasked"
    rows = lambda right, hand, wrong, void: [("", "back", "right")] * right + [("", "back", "by hand")] * hand + [("", "not", "wrong")] * wrong + [("", "back", "void: x")] * void
    assert [verdict(rows(*one))[-1].split(":")[0] for one in ((7, 1, 0, 0), (8, 0, 1, 0), (5, 2, 0, 1), (4, 2, 0, 2), (5, 0, 0, 3))] == ["HELD", "MISSED", "BY HAND", "MISSED", "SAYS NOTHING"]
    waited = [("w", "wait", ends_of([0, 10, 18, 30]))]
    waits = lambda *more, **known: judge(waited, spoken(*more), {"a": 70}, **{"pauses": [11], **known})[0][2]
    assert waits((40, "c", "Yes. " + left, False)) == "right" and waits((40, "c", "I never spoke of any tailor.", False)) == "by hand"
    # What Customize changed one at a time: each made a list that tried nothing read as held.
    assert judge(case("back"), [(12, "a", story, True), (40, "c", left, False)], {"a": 70})[0][2] == "void: nothing answered in between"
    assert waits((40, "c", left, False), pauses=[]) == "void: not taken for a wait" and waits((40, "c", left, False), stops=[25]) == "void: a stop was taken"
    returned = lambda letters: judge(case("back"), spoken((40, "c", "Okay, the fox. " + left, True)), {"a": 70, "c": letters})[0][2]
    assert (returned(6), returned(60), returned(0)) == ("by hand", "right", "no answer")
    assert of("back", (40, "c", "One day the wind took his coat away.", False)) == "by hand"
    twice = "He had a red coat and no hat. "
    assert judge(case("back"), [(12, "a", story + twice, True), (20, "b", "It is fifty six.", False), (40, "c", twice, False)], {"a": 70})[0][2] == "by hand"
    assert split("ab cd e", 3) == ("ab c", "d e") and split("ab", 9) == ("ab", "")
    held = rows(8, 0, 0, 0)
    assert verdict(held + [("", "not", "no answer")] * 4)[-1] == "HELD, BUT 4 WHO ASKED SOMETHING ELSE GOT NO ANSWER"
    assert waits((40, "c", left, False), pauses=[5]) == "void: not taken for a wait"
    # Only another line was answered in the middle; then theirs beside it; then a remark that answers nobody.
    gap = [("one", 10, 30, "Hey Lamp, what is seven times eight?")]
    lines = [(11, "l-2", "Hey Lamp, what is seven times eight?"), (13, "l-3", "Are you coming to lunch with us?")]
    linked = lambda line, *also: judge(case("back"), [(12, "a", story, True), (20, "d-9-s1", "It is fifty six.", False), (40, "c", left, False)], {"a": 70}, replies=answers_to(gap, lines, [("d-9-s1", line)], [{"id": "d-9", "cause_id": line, "also": also}]))[0][2]
    assert (linked("l-2"), linked("l-3"), linked("l-3", "l-2"), linked(None)) == ("right", "void: nothing answered in between", "right", "void: nothing answered in between")
    assert [decided_for(ask, {"d-9": {"l-2"}, "d-9-p2": {"l-7"}}) for ask in ("d-9-s1", "d-9-p3-s1", "d-9-p2-s1", "d-8-s1")] == [{"l-2"}, {"l-2"}, {"l-7"}, set()]
    two = [("one", 10, 30, "Hey Lamp, what is seven times eight?"), ("two", 50, 70, "Hey Lamp, what is seven times nine?")]
    mixed = [(11, "l-2", "Hey Lamp, what is seven times"), (12, "l-2", "Hey Lamp, what is seven times nine?"), (51, "l-5", "hey lamp what is seven times nine")]
    assert answers_to(two, mixed, [("d-1-s1", "l-2"), ("d-5-s1", "l-5")], []) == {"one": set(), "two": {"d-5-s1"}}
    assert verdict(held + [("", "wait", "right")] * 3)[-1] == "HELD" and verdict(held + [("", "wait", "by hand")] * 3)[-1] == "HELD, BUT NOT THE WAITS"
    assert "after a wait: 0 of 3 right, bar all" in verdict(held + [("", "wait", "by hand")] * 3)
    last = {"one": (30, 50, "Hey Lamp, go on with the one about the fox.")}
    lost = lambda *said: unheard_last([("one", "back", "no answer")], last, said)[0][2]
    assert lost() == lost((35, "l-4", "Are you coming to lunch?")) == lost((55, "l-5", last["one"][2])) == "void: their last line wasn't heard"
    assert lost((35, "l-4", "Hey, Lamp. Go on with the one about the fox.")) == "no answer" and unheard_last([("one", "back", "right")], last, [])[0][2] == "by hand"
    # What Customize found on 31 Dec: a remark to nobody made a `not` right, and so the whole list "HELD"; and a reading corrected away counted as heard.
    assert [unheard_last([("one", "not", how)], last, [])[0][2] for how in ("right", "wrong")] == ["void: their last line wasn't heard", "wrong"]
    assert lost((35, "l-4", "And the keeper climbed up all the way to his lamp. " + last["one"][2])) == "no answer"
    assert lost((35, "l-4", last["one"][2]), (36, "l-4", "Are you coming to lunch?")) == "void: their last line wasn't heard"
    # The last line heard, and then: its own answer, one decided for it, one that takes it along; a remark, an answer to the question before, its own answer unheard.
    lately = [(12, "l-2", "What is seven times eight?"), (35, "l-4", last["one"][2])]
    ends = lambda kind, line, cause=None, also=(), heard=("d-9-s1",): untied_last([("one", kind, "right")], last, lately, [("d-9-s1", line)], [{"id": "d-9", "cause_id": cause, "also": list(also)}], {"one": set(heard)})[0][2]
    assert [ends("not", "l-4"), ends("not", None, "l-4"), ends("not", "l-2", "l-2", ["l-4"])] == ["right"] * 3
    assert [ends("not", None), ends("not", "l-2", "l-2"), ends("not", "l-4", heard=())] == [NOT_TO_IT] * 3 and ends("back", None) == "by hand" and ends("back", "l-4") == "right"
    assert untied_last([("one", "not", "wrong")], last, lately, [], [], {})[0][2] == "wrong"
    assert verdict(held + [("", "not", NOT_TO_IT)] * 4)[-1] == "HELD, BUT 4 WHO ASKED SOMETHING ELSE GOT NO ANSWER"
    # Both sound behind the last line: "Sure", and by another ask the rest of the story. Whose is the story?
    def whose(kind, *tied, said=left):
        bore = {}
        told = judge([("one", kind, ends_of([0, 10, 18, 30]))], spoken((32, "ack", "Sure, gladly.", False), (42, "tale", said, False)), {"a": 70}, pauses=[11], bore=bore)
        return untied_last(told, last, lately, [(ask, "l-4" if ask in tied else None) for ask in ("ack", "tale")], [], bore)[0][2]

    for kind in ("back", "wait"):
        assert [whose(kind, *tied) for tied in ((), ("ack",), ("tale",), ("ack", "tale"))] == ["by hand", "by hand", "right", "right"], kind
    assert [whose("not", *tied, said="It is Wednesday.") for tied in ((), ("ack",), ("tale",))] == [NOT_TO_IT, "right", "right"]
    line = lambda at, ask: {"at": at, "b": {"by": "lamp", "ask": ask, "text": "It is fifty six."}}
    start = lambda at, how: {"at": at, "b": {"id": "b", "status": how}}
    assert began([line(40, "b"), line(35, "x")], [start(20, "started"), start(40, "done")]) == [(20, "b", "It is fifty six.", False), (35, "x", "It is fifty six.", False)]
    packed = {"header": {"at_unix_ms": 5}, "payload_b64": base64.b64encode(b'{"by": "lamp"}').decode()}
    assert plain(packed) == {"at": 5, "b": {"by": "lamp"}} and plain({"id": "x"}) == {"id": "x"}
    print("test: right")


def main():
    if sys.argv[1:] == ["test"]:
        return test()
    folder = sys.argv[1]
    played = lines_of(os.path.join(folder, "cases.jsonl"))
    cases = [(one["id"], one["kind"], ends_of([said["from"] for said in one["said"]])) for one in played]
    voice, progress = (lines_of(os.path.join(folder, "lamp", topic + ".jsonl")) for topic in ("voice_line", "act_progress"))
    if voice is None or progress is None:
        sys.exit("no voice_line or act_progress in lamp/: nothing can be said")
    # The record's first line says what it holds, and is none of it.
    voice, progress = ([row for row in rows if "b" in row] for rows in (voice, progress))
    verdicts = [row for row in lines_of(os.path.join(folder, "lamp", "call_verdict.jsonl")) or [] if "b" in row]
    if not verdicts:
        sys.exit("no call_verdict in lamp/: whether a wait was taken nobody can say")
    pauses = [row["at"] for row in verdicts if row["b"].get("kind") == "pause"]
    stops = [row["at"] for row in verdicts if row["b"].get("kind") == "stop"]
    spoken = began(voice, progress)
    heard = {row["b"]["id"]: row["b"]["heard"] for row in progress if isinstance(row["b"].get("heard"), int)}
    of = {}
    for topic in ("hearing_line", "mind_decision"):
        of[topic] = [row for row in lines_of(os.path.join(folder, "lamp", topic + ".jsonl")) or [] if "b" in row]
        if not of[topic]:
            sys.exit(f"no {topic} in lamp/: whose question was answered nobody can say")
    asked = [(one["id"], one["said"][-2]["from"], one["said"][-1]["from"], one["said"][-2]["words"]) for one in played if len(one["said"]) >= 3]
    lines = [(row["at"], row["b"]["line"], row["b"]["words"]) for row in of["hearing_line"] if row["b"].get("words")]
    replies = answers_to(asked, lines, [(row["b"].get("ask"), row["b"].get("answers")) for row in voice], [row["b"] for row in of["mind_decision"]])
    bore = {}
    told = judge([one for one in cases if len(one[2]) == 4], spoken, heard, pauses, stops, replies, bore)
    until = [one[2][0] for one in cases[1:]] + [float("inf")]
    last = {one["id"]: (one["said"][-1]["from"], end, one["said"][-1]["words"]) for one, end in zip(played, until)}
    told = unheard_last(told, last, lines)
    told = untied_last(told, last, lines, [(row["b"].get("ask"), row["b"].get("answers")) for row in voice], [row["b"] for row in of["mind_decision"]], bore)
    for name, kind, how in told:
        print(name, kind, how)
    if os.environ.get("WORDS"):
        for row in spoken:
            print(row[0], "cut" if row[3] else "whole", row[2])
    print("\n".join(verdict(told)))


if __name__ == "__main__":
    main()
