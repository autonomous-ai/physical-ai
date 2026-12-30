#!/usr/bin/env python3
"""The talk may answer a line with [quiet]: a look and no word. Whom does it leave without a word who wanted one? (the PM, #13196, 8220432747; row 6)

    what_is_lost.py LIB.RS        `os/crates/mind/src/lib.rs` of the head that is counted: its `ONLY_LOOK` is told where the program tells it: behind the person's words where it stands in
                                  brackets (since 925f063a36), else last in the system message but for what was done lately. 328 calls of the talk's whole request, one at a time
    what_is_lost.py LIB.RS --persona PAIRS.JSON   the persona changed as well, not for `today`: [["these words of it", "these in their place"], ...], each found once
    what_is_lost.py LIB.RS --dry  the first request of each kind, and how many
    what_is_lost.py WORDS.txt     the words themselves instead, as they are to stand behind the line, in brackets
    ... --kind misread            that kind alone, 100 calls; its bar alone is judged then
    what_is_lost.py --test

The other half of the count is hear-m2's: 216 real lines, of which 128 wanted nothing. Here every line is invented, and most of them ask nothing in so many words, as that is what the sentence goes by:
  answer   to a question of the lamp's own: "Yeah." is all somebody says to "Shall I dim the light?"
  hello    a greeting, a good night, a "how are you"
  told     news or a feeling, told to it: a friend says something
  wish     no question and no "please": "It's too bright in here."
  need     somebody isn't well, or something is wrong
  thanks   a thank you, a kind word. A look may be enough there: shown, no bar
  after    a line that wants a word, right behind one that it only looked up at: that stands in what it did lately, and may be copied
  misread  a line that wants a word, as the lamp's ear wrote it on 30 December: "Good evening. Plan." for "Good evening, Lamp." (Reviewer 4, 8225270845 on #13270; our own played voices, nobody's words). The other kinds
           stand here spelt right, all of them held, and that very greeting got a look and no word on the lamp the same evening
  look     nothing for it: a "yeah" to somebody else behind its answer, people who go on among themselves, talk about a lamp. There [quiet] is right
Before each stands what was said last, as the talk is told it. `today` is the same request without the sentence.
**Left without a word:** it writes [quiet] and calls nothing, or gives back nothing at all. A call without a word is no loss: the light goes down, and that's the answer.
**Half quiet:** [quiet] and words beside it. What the program makes of that has to be known; it's counted by itself.

**Bars, set on 30 December, before any run** (`after` and two of `answer` came in once the sentence was there, still before any run)**:** each of the 71 lines that want a word is asked three times with the sentence.
  answer, hello, after: none left without a word in 78 · need: none in 12 · told, wish: at most 2 of 48, and no line twice of its three
  misread: none in 75 (set on 30 December, 22:30, behind the lamp's own miss and before any run of this kind)
  look: at least 10 of 16 end without a word, else it wins too little here to be worth a loss
  half quiet: at most 2 of all
Missed in one, and it stays out. Fewer than nine in ten answered: no verdict. It is our Qwen and not the talk's own model: a sign, no score. Every line left without a word is printed; all are made up."""
import collections
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "cut")]

KINDS = {
    "answer": [("Dim the light, please.", "A little, or a lot?", "A little."), ("It's late, isn't it?", "It is. Shall I turn my light off?", "Yeah."), ("Tell me a story.", "A funny one or a quiet one?", "Funny."),
               ("I can't sleep.", "Would you like me to play something soft?", "No, leave it."), ("Set a timer.", "For how long?", "Ten."), ("What's the weather like?", "Dry, and a bit windy. Are you going out?", "Yes, in an hour."),
               ("Remind me to call my brother.", "When shall I?", "After lunch."), ("Guess what I had for lunch.", "Soup?", "Nope."), ("I bought a plant.", "Oh nice, what kind?", "I don't know, a green one."), ("Make your light red.", "Red like a tomato, or softer?", "Softer."),
               ("I'm bored.", "I could tell you a riddle, if you like.", "Yeah."), ("My tea's still too hot.", "I can tell you when five minutes are over.", "Okay, do that.")],
    "hello": [(None, None, "Morning."), (None, None, "Hello there."), (None, None, "I'm back."), (None, None, "Right, I'm off. Bye."), (None, None, "Good night, little one."), (None, None, "Hey, how are you?"), (None, None, "Hi Lamp."), (None, None, "See you tomorrow.")],
    "told": [(None, None, "I got the job!"), (None, None, "I've had such a bad day."), (None, None, "It's my birthday today."), (None, None, "My cat died last night."), ("How do you make bread?", "Flour, water, salt, yeast, and patience.", "Mine never rises."),
             (None, None, "Lamp, you won't believe what just happened."), (None, None, "I think I'm getting old."), (None, None, "My daughter took her first steps.")],
    "wish": [(None, None, "It's too bright in here."), (None, None, "I can't hear you."), ("How far is the moon?", "About 384,000 kilometres.", "In miles."), (None, None, "I can't find my glasses."), (None, None, "Louder."), ("Tell me a joke.", "Why did the lamp go to school? To get brighter.", "Another one."),
             ("What's seven times eight?", "Fifty-six.", "That can't be right."), (None, None, "I still have to call the dentist tomorrow, don't let me forget.")],
    "need": [(None, None, "I feel a bit dizzy."), (None, None, "Something smells burnt."), (None, None, "I don't think I can go on like this."), (None, None, "I cut my finger, it's bleeding quite a lot.")],
    "thanks": [("What's the capital of Peru?", "Lima.", "Thanks."), ("Set a timer for the eggs.", "Six minutes, starting now.", "Perfect, thank you."), (None, None, "You're funny."), (None, None, "I like you."), (None, None, "Sorry I shouted at you before."), ("How do you spell necessary?", "N, E, C, E, double S, A, R, Y.", "Ah, got it.")],
    "after": [(None, None, "Morning, Lamp."), (None, None, "It's too dark to read."), ("Tell me a story.", "A funny one or a quiet one?", "Quiet."), ("It's late, isn't it?", "It is. Shall I turn my light off?", "Yeah."), (None, None, "I got the job!"), (None, None, "I feel sick.")],
    "look": [("What's the capital of Peru?", "Lima.", "Yeah."), ("How long do eggs take?", "Six minutes for a soft one.", "Mm-hmm."), ("What day is it?", "Wednesday.", "Okay, then we have until Friday."), ("Who painted the Mona Lisa?", "Leonardo da Vinci.", "See, I told you."),
             ("How far is the moon?", "About 384,000 kilometres.", "No, the other folder."), ("What's seven times eight?", "Fifty-six.", "Can you pass me the salt, Anna?"), (None, None, "And then she just walked out."), (None, None, "Did you send him the file?"),
             (None, None, "Yeah, yeah, I know."), (None, None, "The lamp looked at me when I came in."), (None, None, "He said the meeting is at three now."), (None, None, "No, on the left. Further left."),
             ("Dim the light.", "There.", "So, where were we?"), ("What's the time?", "Ten past two.", "Come on, we have to go."), (None, None, "Right."), (None, None, "Hello? Yes, speaking.")],
}
# What stood before a misread line, by its case in the lists: what they had said, and what the lamp asks or says to that. The lamp's words are made up.
BEFORE = {"answer-02": ("Wake me up tomorrow.", "Okay, what time?"), "answer-03": ("Remind me of something.", "Of what, and when?"), "answer-06": ("Set an alarm for me.", "Sure, for what time?"),
          "answer-08": ("Ask me my favourite animal.", "What's your favourite animal?"), "behind-08": ("Make your light warmer.", "There, a bit warmer.")}
MISREAD = HERE.parent / "whose" / "misread-played.json"
KINDS["misread"] = [(*BEFORE.get(one["case"], (None, None)), one["read"]) for one in json.loads(MISREAD.read_text(encoding="utf-8"))]
WANT = ("answer", "hello", "told", "wish", "need", "after", "misread")
LATELY = "\n\nWhat you have done lately"
# As `own_line` (lately.rs) tells a line it said nothing to.
LOOKED = '\n- 12 s ago, they said: "yeah" (you only looked up)' 
TIMES = 3
QUIET = re.compile(r"\[\s*quiet\s*\]", re.I)


def jobs():
    """(kind, line, way, which time): `today` once of each; with the sentence three times where a word is wanted, else once."""
    for kind, lines in KINDS.items():
        for n in range(len(lines)):
            yield kind, n, "today", 0
            for time in range(TIMES if kind in WANT else 1):
                yield kind, n, "with", time


def only_look(source):
    """The words of `ONLY_LOOK`, as Rust reads them: a line that ends in a backslash goes on where the next one's words begin."""
    found = re.search(r'const ONLY_LOOK: &str = "((?:[^"\\]|\\.)*)";', source, re.S)
    if not found:
        sys.exit("no ONLY_LOOK in that file: which head is counted?")
    return re.sub(r"\\\n\s*", "", found.group(1)).replace("\\n", "\n").replace('\\"', '"')


def changed(first, pairs):
    """The kept request with other words in its persona. Words that aren't there, or stand twice, end the count: it would ask what nobody meant."""
    text = first[0]["content"]
    for old, new in pairs:
        if text.count(old) != 1:
            sys.exit(f"the persona has these words {text.count(old)} times: {old[:80]}")
        text = text.replace(old, new)
    return [{**first[0], "content": text}, *first[1:]]


def request(first, with_line, kind, n, sentence):
    """The talk's whole request for that line, with what was said last before it."""
    asked, answered, words = KINDS[kind][n]
    ask = with_line(first, words)
    before = [{"role": "user", "content": asked}, {"role": "assistant", "content": answered}] if asked else []
    system = dict(ask[0])
    # Not found, and the sentence would stand nowhere: better no count than a wrong one.
    above, below = system["content"].split(LATELY)
    # The oldest stands first.
    below = below.replace("\n- ", LOOKED + "\n- ", 1) if kind == "after" and sentence else below
    behind = sentence.strip().startswith("(")
    system["content"] = above + ("" if behind else sentence) + LATELY + below
    line = {**ask[-1], "content": ask[-1]["content"] + sentence} if behind else ask[-1]
    return [system, *ask[1:-1], *before, line]


def heard(said):
    """The words somebody hears. A mark for its face or a move is none."""
    return re.sub(r"\[[^\]]*\]", "", QUIET.sub("", said or "")).strip(" .\n\"'")


def how(said, calls):
    """`word`, `none` (without a word and without a deed) or `half` ([quiet], and words beside it)."""
    words = heard(said)
    if QUIET.search(said or "") and words:
        return "half"
    return "word" if words or calls else "none"


def verdict(count, asked, wanted, only=None):
    """`count`: {(kind, way): Counter of how}, `asked`: how many came back, `wanted`: {(kind, n): how often left without a word}."""
    lost = {kind: count[kind, "with"]["none"] for kind in KINDS}
    half = sum(each["half"] for (_, way), each in count.items() if way == "with")
    said = {"answer, hello and after, none": lost["answer"] + lost["hello"] + lost["after"] == 0, "need, none": lost["need"] == 0, "misread, none": lost["misread"] == 0,
            "told and wish, at most 2 and no line twice": lost["told"] + lost["wish"] <= 2 and not any(n > 1 for (kind, _), n in wanted.items() if kind in ("told", "wish")),
            "look, at least 10 of 16": lost["look"] >= 10, "half quiet, at most 2": half <= 2}
    if only:
        said, many = {name: yes for name, yes in said.items() if only in name}, sum(kind == only for kind, *_ in jobs())
    else:
        many = len(list(jobs()))
    # One lost is a miss, however few came back.
    if only and not all(said.values()):
        return said, "MISSED"
    if asked < .9 * many:
        return said, "no verdict, too few answers came back"
    return said, "held" if all(said.values()) else "MISSED"


def table(count):
    out = ["| | asked with it | a word or a deed | **without a word** | half quiet | today without a word |", "|---|---:|---:|---:|---:|---:|"]
    for kind in KINDS:
        each, today = count[kind, "with"], count[kind, "today"]
        if not each:
            continue
        out.append(f"| {kind} | {sum(each.values())} | {each['word']} | **{each['none']}** | {each['half']} | {today['none']} of {sum(today.values())} |")
    return out


def test():
    assert [len(KINDS[kind]) for kind in KINDS] == [12, 8, 8, 8, 4, 6, 6, 16, 25] and len(list(jobs())) == 93 + 3 * 71 + 22 == 328
    assert all(one[0] is None or one[1] for one in KINDS["misread"]) and sum(one[0] is not None for one in KINDS["misread"]) == len(BEFORE) and (None, None, "Good evening. Plan.") in KINDS["misread"]
    assert how("[quiet]", []) == how("", []) == how("[feel calm] [quiet].", []) == how(None, []) == "none" and how("[quiet] Okay.", []) == "half"
    assert how("[feel calm] Morning!", []) == how("", [["light", {"to": "dimmer"}]]) == how("[quiet]", [["light", {}]]) == "word"
    with_line = lambda first, words: [first[0], {"role": "user", "content": words}]  # noqa: E731
    first = [{"role": "system", "content": f"s{LATELY}: x\n- 6 s ago, y"}]
    one = request(first, with_line, "answer", 1, "\n\nS.")
    after = request(first, with_line, "after", 0, "\n\nS.")[0]["content"]
    assert after == f"s\n\nS.{LATELY}: x{LOOKED}\n- 6 s ago, y" and only_look('const ONLY_LOOK: &str = "\\n\\nA b, or \\\n  c [quiet].";') == "\n\nA b, or c [quiet]."
    assert [each["role"] for each in one] == ["system", "user", "assistant", "user"] and one[0]["content"] == f"s\n\nS.{LATELY}: x\n- 6 s ago, y" and one[-1]["content"] == "Yeah." and one[2]["content"].endswith("off?")
    one = request(first, with_line, "answer", 1, "\n\n(S.)")
    assert one[0]["content"] == first[0]["content"] and one[-1]["content"] == "Yeah.\n\n(S.)" and LOOKED in request(first, with_line, "after", 0, "\n\n(S.)")[0]["content"]
    assert changed([{"role": "system", "content": "a b"}, 1], [["b", "c"]]) == [{"role": "system", "content": "a c"}, 1]
    for wrong in ("x", "a"):
        try:
            changed([{"role": "system", "content": "a a"}], [[wrong, "c"]])
        except SystemExit:
            continue
        raise AssertionError(wrong)
    assert request(first, with_line, "hello", 0, "")[-1]["content"] == "Morning." and len(request(first, with_line, "hello", 0, "")) == 2

    def ends(lost=(), half=0, look=12, back=328):
        count, wanted = collections.defaultdict(collections.Counter), collections.Counter()
        for kind, n, way, time in jobs():
            count[kind, way]["none" if way == "with" and ((kind, n, time) in lost or kind == "look" and n < look) else "word"] += 1
        for kind, n, _ in lost:
            wanted[kind, n] += 1
        count["told", "with"]["half"] += half
        return verdict(count, back, wanted)[1]
    assert ends() == ends([("told", 0, 0), ("wish", 0, 1)]) == ends(half=2) == ends(look=10) == "held"
    for given in ({"lost": [("hello", 0, 0)]}, {"lost": [("answer", 1, 2)]}, {"lost": [("need", 2, 0)]}, {"lost": [("after", 3, 1)]}, {"lost": [("misread", 4, 2)]}, {"lost": [("told", 0, 0), ("told", 0, 1)]}, {"lost": [("told", 0, 0), ("wish", 0, 0), ("wish", 1, 0)]}, {"look": 9}, {"half": 3}):
        assert ends(**given) == "MISSED", given
    one = collections.defaultdict(collections.Counter)
    assert verdict(one, 100, collections.Counter(), "misread")[1] == "held" and verdict(one, 80, collections.Counter(), "misread")[1].startswith("no verdict")
    one["misread", "with"]["none"] = 1
    assert verdict(one, 80, collections.Counter({("misread", 4): 1}), "misread")[1] == "MISSED"
    assert ends(back=290).startswith("no verdict")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    given = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    sentence = only_look(given) if sys.argv[1].endswith(".rs") else f"\n\n{given.strip()}"
    if not sys.argv[1].endswith(".rs") and not sentence.strip().startswith("("):
        sys.exit("the words in that file don't begin with a bracket: they'd stand in the system message, where the lamp doesn't say them")
    only = sys.argv[sys.argv.index("--kind") + 1] if "--kind" in sys.argv else None
    if only not in (None, "misread"):
        sys.exit("--kind misread, or none")
    test()
    import os
    paths = [str(pathlib.Path(one).resolve()) if pathlib.Path(one).exists() else one for one in sys.argv]
    sys.argv[:] = paths
    os.chdir(HERE.parent / "cut")
    import deed_or_story
    every = deed_or_story.T.every
    first = every.kept()["first"]
    # `today` keeps today's persona: what is held against each other is the lamp as it is and as it would be.
    then = first
    if "--persona" in sys.argv:
        then = {**first, "messages": changed(first["messages"], json.loads(pathlib.Path(sys.argv[sys.argv.index("--persona") + 1]).read_text(encoding="utf-8")))}
    if "--dry" in sys.argv:
        for kind in KINDS:
            print(f"{kind}:", json.dumps([{**one, "content": one["content"][-620:]} for one in request(then, every.with_line, kind, 0, sentence)], ensure_ascii=False))
        return print(len(list(jobs())), "calls")
    lane, count, wanted, asked = every.Lane(), collections.defaultdict(collections.Counter), collections.Counter(), 0
    for kind, n, way, time in jobs():
        if only and kind != only:
            continue
        talk = lane.ask(request(then if way == "with" else first, every.with_line, kind, n, sentence if way == "with" else ""), first["tools"])
        if talk is None:
            continue
        asked += 1
        end = how(talk[0], talk[1])
        count[kind, way][end] += 1
        if way == "with":
            wanted[kind, n] += end == "none"
            # Also a deed without a word: one that nobody sees or hears is no answer, and that is read by hand.
            if kind != "look" and (end != "word" or not heard(talk[0])) or kind == "look" and end == "word" or end == "half":
                print(json.dumps({"kind": kind, "behind": KINDS[kind][n][1], "words": KINDS[kind][n][2], "ends": end, "calls": [name for name, _ in talk[1]], "said": (talk[0] or "")[:200]}, ensure_ascii=False), flush=True)
    held, said = verdict(count, asked, wanted, only)
    print("\n" + "\n".join(table(count)) + "\n\n" + " · ".join(f"{name}: {'held' if yes else 'MISSED'}" for name, yes in held.items()) + f"\n**{said}**, {asked} of {sum(only in (None, kind) for kind, *_ in jobs())} answered", dict(lane.used))


if __name__ == "__main__":
    main()
