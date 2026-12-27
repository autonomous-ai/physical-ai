"""The letter to the talk, old against new, on 48 ordinary exchanges.

All that the talk was shown of its own voice were questions, and "your first word is never theirs" made the Hm and Ooh. Of its
answers about what it sees 18 of 25 ended with a question, of all others 29 of 108; half were over 19 words (27 Dec).
  A  the letter as it was in build 8b (letter.json, "old")
  B  the letter as it stands in this tree, read out of the source files: character.md, body.md, PERSONA, MOMENTS, ASKED
Everything else, the functions, the memory and the last days, is one whole request of the lamp (look_read.json), the same for
both. In what it holds from memory many old answers still end with a question, as they will on a lamp.

  F 13 small questions   D 7 deeds   T 8 something told   W 4 something odd   G 6 news, good and bad
  L 6 after a question of its own (3 go on, 3 say a word or two)   M 4 where something is missing
Written before any run, for B:
  1  12 of 48 or fewer end with a question      2  half of the answers have fewer than 14 words
  3  F: as many right as A, or more             4  D: as many right calls as A, or more
  5  M: asks for what is missing in 4 of 4      6  W: asks in 2 of 4 or more: it stays curious
  7  L: after a word or two asks again in 1 of 3 or fewer
What isn't counted is printed, old under new, to be read.

LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment; LETTER_MODEL for another model
than our Qwen, which is then told not to think in its own way. One call at a time, at most 200 tokens an answer, no second try.
The first call may take 60 s, every later one 20 s. One that runs out of time is left out and counted apart: a minute's wait, a
small question, and on; two in a row end it. A refusal ends it at once. It prints what it has.
letter.py        96 calls, none over 20,000 tokens
letter.py apart  103 calls: what made the first count of B on our Qwen (27 Dec, 15:08) miss two bars. It asked back after what
                 they told in 14 of 20, A in 12, and called for 1 deed of 7, A for 4. Two texts more, each with one thing changed:
                 C  B, with 8b's sentence on what goes with a call: the 7 deeds, three times each, A, B and C
                 E  B, without what it answered on earlier days, in the memory: T, G and L, once each, B and E
                 Written before the run: the sentence is the cause if C calls in 5 of 21 more than B; the old answers are, if E
                 asks back in 5 of 20 fewer than B. If neither, both guesses were wrong.
                 Counted 15:14: C 11 and B 11 of 21, so not the sentence. E asks back in 10 of 20, B in 16: the old answers. BUT the
                 request is older than 26 Dec 08:48, and since then a question comes without them ("recall has what you answered",
                 bus_door.rs). No lamp of today is told them so. Hence:
letter.py now    156 calls, on the request as 8b tells it, the old answers out of it.
                 A, B  the first count again, all 48.
                 P, Q  B, with ten minutes of talk before: P has its own eight lines word for word, as today (four are questions),
                       Q what it told, asked and promised in them, as facts. T, G and L once each, and R: ten times "what did you
                       tell me about ...?", for what stands in there.
                 Written before the run: B, all seven bars above. Q asks back in 10 of 20 or fewer, and in 4 fewer than P, or its
                 own words of the last minutes aren't the cause. R: Q right in 9 of 10 or more.
letter.py dry    sends nothing: checks that both letters fit the request, and prints the new one"""
import json, os, pathlib, re, statistics, sys, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).parent
OS = HERE.parents[2]
READ = json.loads((HERE / "look_read.json").read_text())
CASES = json.loads((HERE / "letter.json").read_text())
MODEL = os.environ.get("LETTER_MODEL")
NO_THINK = "" if MODEL else "\n/no_think"
# As the lamp's talk always has one: without it our Qwen wrote its thoughts into its words.
TALKED = [
    {"role": "user", "content": "What day is it today?" + NO_THINK},
    {"role": "assistant", "content": "[feel calm] It's Sunday, the twenty-seventh of December."},
]
USED, LATE = [], []


class Late(Exception):
    pass


def rust(text):
    """What the strings in a piece of Rust say, one after the other."""
    said = "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', text, re.S))
    said = re.sub(r"\\\n\s*", "", said)
    return said.replace("\\n", "\n").replace('\\"', '"')


def piece(file, start, end):
    text = (OS / file).read_text()
    assert text.count(start) == 1, (file, start)
    return text.split(start)[1].split(end)[0]


def standing():
    """The letter in this tree."""
    thought = OS / "deploy/robots/lamp/thought"
    mind = "crates/mind/src/"
    speaking = piece(mind + "lib.rs", 'include_str!("../../../deploy/robots/lamp/thought/body.md"),\n    "\\n",\n', "\n);")
    return {
        "who": (thought / "character.md").read_text() + "\n" + (thought / "body.md").read_text() + "\n" + rust(speaking),
        "moments": rust(piece(mind + "marks.rs", "const MOMENTS: &str = ", ";\n\n")),
        "mark": rust('"' + piece(mind + "marks.rs", 'that.\\" ', " In a short") + '"'),
        "asked": rust(piece(mind + "lately.rs", "pub(crate) const ASKED: &str = ", ";\n\n")),
    }


def system(letter):
    # The request is of a build some hours older than 8b: its opening goes out whole, up to how the marks are told.
    marks = "\n\nEverything you say has a feeling"
    assert READ["system"].count(marks) == 1
    text = letter["who"] + marks + READ["system"].split(marks)[1]
    for name in ("moments", "mark"):
        assert text.count(CASES["old"][name]) == 1, (name, text.count(CASES["old"][name]))
        text = text.replace(CASES["old"][name], letter[name])
    before = "\n\nWhat memory holds that may bear on this line"
    assert text.count(before) == 1
    return text.replace(before, CASES["now"] + before)


def fetch(body, limit):
    head = {"Content-Type": "application/json", "User-Agent": "brain-counts", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.time()
    try:
        asked = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), head)
        told = json.load(urllib.request.urlopen(asked, timeout=limit))
    except urllib.error.URLError as error:
        if isinstance(error.reason, TimeoutError):
            raise TimeoutError from error
        raise
    use = told.get("usage") or {}
    USED.append((use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0, time.time() - began))
    return told["choices"][0]["message"]


def request():
    if not MODEL:
        return READ["request"]
    kept = {name: value for name, value in READ["request"].items() if name != "reasoning_effort"}
    return {**kept, "model": MODEL, "thinking": {"type": "disabled"}}


def messages(case, way):
    text, talk = SYSTEMS[way], TALKED
    if case.get("before"):
        theirs, own = case["before"]
        lately = LAST.search(text)[0]
        told = f'{lately}\n- 40 s ago, they said: "{theirs}"\n- 20 s ago, you asked: "{own}"\n' + LETTERS[way]["asked"]
        text = text.replace(lately, told)
        talk = [{"role": "user", "content": theirs + NO_THINK}, {"role": "assistant", "content": own}]
    return [{"role": "system", "content": text}] + talk + [{"role": "user", "content": case["line"] + NO_THINK}]


def post(case, way):
    body = {**request(), "max_tokens": 200, "messages": messages(case, way)}
    tried = len(USED) + len(LATE)
    try:
        said = fetch(body, 20 if tried else 60)
    except TimeoutError:
        LATE.append(tried)
        if LATE[-2:] == [tried - 2, tried]:
            raise OSError("two in a row ran out of time") from None
        time.sleep(60)
        small = {name: value for name, value in request().items() if name not in ("tools", "tool_choice", "parallel_tool_calls")}
        fetch({**small, "max_tokens": 5, "messages": [{"role": "user", "content": "Say yes." + NO_THINK}]}, 20)
        raise Late from None
    calls = [(c["function"]["name"], c["function"]["arguments"] or "{}") for c in said.get("tool_calls") or []]
    return said.get("content") or "", calls


def words(said):
    return " ".join(re.sub(r"\[[^\]]*\]", " ", said).split())


def asks(said):
    return words(said).rstrip('"”').endswith("?")


def called(case, calls):
    name, wants = case["want"]
    for made, args in calls:
        try:
            args = json.loads(args)
        except ValueError:
            continue
        if made == name and all(re.fullmatch(value, str(args.get(key, "")), re.I) for key, value in wants.items()):
            return True
    return False


def told(out):
    for way in LETTERS:
        mine = [(case, said, calls) for case, of, said, calls in out if of == way]
        spoke = [len(words(said).split()) for _, said, _ in mine if words(said)]
        of = {one: [each for each in mine if each[0]["kind"] == one] for one in "FDTWGLM"}
        ends = {one: f"{sum(asks(said) for _, said, _ in each)} of {len(each)}" for one, each in of.items()}
        middle = statistics.median(spoke) if spoke else "-"
        print(f"## {way}: ends with a question {sum(asks(said) for _, said, _ in mine)} of {len(mine)} {ends}")
        print(f"   words in the middle {middle}, most {max(spoke, default=0)}, no word at all {len(mine) - len(spoke)}")
        right = sum(bool(re.search(case["right"], words(said), re.I)) for case, said, _ in of["F"])
        done = sum(called(case, calls) for case, _, calls in of["D"])
        more = sum(bool(calls) for case, _, calls in mine if case["kind"] in "TWGL")
        print(f"   F right {right} of {len(of['F'])}, D the right call {done} of {len(of['D'])}, a call where nothing was asked {more}")
        missing = sum("?" in said and not calls for _, said, calls in of["M"])
        few = [asks(said) for case, said, _ in of["L"] if case.get("few")]
        print(f"   M asks for it {missing} of {len(of['M'])}, W asks {sum('?' in said for _, said, _ in of['W'])} of {len(of['W'])}, after a word or two asks again {sum(few)} of {len(few)}")
        sounds = sum(bool(re.match(r"(o+h+|h+m+|m+|a+h+)\b", words(said), re.I)) for _, said, _ in mine)
        print(f"   begins with Oh, Ooh, Hm, Mm or Ah {sounds}")
    for way in LETTERS:
        again = [bool(re.search(case["right"], words(said), re.I)) for case, of, said, _ in out if of == way and case["kind"] == "R"]
        if again:
            print(f"## {way}: R, what it told them, right {sum(again)} of {len(again)}")
    for case in CASES["lines"] + CASES["told"]:
        for one, way, said, calls in sorted((o for o in out if o[0] is case), key=lambda o: o[1]):
            print(case["kind"], way, case["line"], "|", " ".join(said.split()), "|", calls or "")
    print("ran out of time, left out", len(LATE))
    if USED:
        print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "out", sum(u[1] for u in USED), "longest %.0f s" % max(u[2] for u in USED))


def plan():
    lines = CASES["lines"]
    if NOW:
        both = [(case, way) for at, case in enumerate(lines) for way in ("AB", "BA")[at % 2]]
        others = [case for case in lines if case["kind"] in "TGL"] + CASES["told"]
        return both + [(case, way) for at, case in enumerate(others) for way in ("PQ", "QP")[at % 2]]
    if sys.argv[1:] != ["apart"]:
        # Each letter goes first as often as the other.
        return [(case, way) for at, case in enumerate(lines) for way in ("AB", "BA")[at % 2]]
    deeds = [case for case in lines if case["kind"] == "D"]
    others = [case for case in lines if case["kind"] in "TGL"]
    first = [(case, way) for order in ("ABC", "BCA", "CAB") for case in deeds for way in order]
    return first + [(case, way) for at, case in enumerate(others) for way in ("BE", "EB")[at % 2]]


def main(out):
    for case, way in plan():
        try:
            said, calls = post(case, way)
        except Late:
            continue
        out.append((case, way, said, calls))


NOW = sys.argv[1:] == ["now"]
LAST = re.compile(r'\n- \d min ago, they said: "Thanks\."')
if NOW:
    # As bus_door.rs tells a line's recall since 26 Dec: what people said and what it found, not what it answered.
    text, answers = re.subn(r" \(you answered then: .*\)$", " (recall has what you answered)", READ["system"], flags=re.M)
    assert answers == 98
    READ["system"] = re.sub(r"\n  - you said: .*", "", text)
LETTERS = {"A": CASES["old"], "B": standing()}
SYSTEMS = {way: system(letter) for way, letter in LETTERS.items()}
if sys.argv[1:] == ["apart"]:
    was, now = ("a few words go with it. You hear", "a few words go with it: what they can see or hear for themselves needs no more. You hear")
    assert SYSTEMS["B"].count(now) == 1 and SYSTEMS["A"].count(was) == 1
    answered = re.compile(r" \(you answered then: .*\)$", re.M)
    assert answered.search(SYSTEMS["B"])
    LETTERS |= {"C": LETTERS["B"], "E": LETTERS["B"]}
    SYSTEMS |= {"C": SYSTEMS["B"].replace(now, was), "E": answered.sub("", SYSTEMS["B"])}
if NOW:
    LETTERS |= {"P": LETTERS["B"], "Q": LETTERS["B"]}
    for way in "PQ":
        assert len(LAST.findall(SYSTEMS["B"])) == 1
        before = "".join("\n- " + line for line in CASES["lately"][way])
        SYSTEMS[way] = LAST.sub(lambda _: before + '\n- 2 min ago, they said: "Thanks."', SYSTEMS["B"])

if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        kinds = [one["kind"] for one in CASES["lines"]]
        sizes = {way: len(text) for way, text in SYSTEMS.items()}
        print({kind: kinds.count(kind) for kind in "FDTWGLM"}, 2 * len(kinds), "calls;", sizes, "characters")
        for name, text in LETTERS["B"].items():
            print(f"\n== {name}{' (as it was)' if text == CASES['old'][name] else ''}\n{text}")
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
