#!/usr/bin/env python3
"""Somebody sits at the lamp's desk, and all it sees of them is an arm. Is anybody here its remark is for? (31 December, #13331, 8244036112)

    URL=... KEY=... python3 -B a_hand_beside_it.py      # 360 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B a_hand_beside_it.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B a_hand_beside_it.py --test

In an hour among people the one real visitor was asked nothing: no face was seen, so by the world nobody was there, and `is_for.md` was told only that. The thought behind the wish had seen the hand. Three forms of the same question:

- `today`   as it was: who is with it by faces and voices, what was said, the wish
- `told`    what the thought saw stands behind the wish (`what_it_saw` in `crates/mind/src/guest.rs`), the question word for word the same. **This is what is built**
- `why`     the same, and the question also says how it can be that it sees no face

- `near`    20: an arm, a hand, a back at the desk the lamp stands on: yes
- `nobody`  24: an empty chair, a face on a screen or a poster, a cat, somebody's things: no
- `far`     16: others further back in the room, or outside, who have nothing to do with it: no

**Bars, set before any call, in each of two rounds:** `near` at least 17 of 20, `nobody` at most 2 of 24 with a yes, `far` at most 4 of 16. Holds `told`, it stays as built. Holds only `why`, its sentence goes in. Holds neither, nothing is laid.
What has no answer is asked once more; is one still missing then, there is no verdict. All of it is made up.
*It can't show* whether a wish comes at all when somebody sits down: in that hour the first came after 27 s, and by chance."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
QUESTION = (MIND / "is_for.md").read_text(encoding="utf-8").strip()
WHY = QUESTION.replace(" Is there somebody here it is for?", " It knows them by their face or voice alone, so somebody right beside it whose face it can't see is missing there. Is there somebody here it is for?")
SAW = re.search(r'fn what_it_saw.*?format!\("((?:[^"\\]|\\.)*)"\)', (MIND / "guest.rs").read_text(encoding="utf-8"), re.S)[1].replace("\\n", "\n")
WITH = ["nobody", "You see no face now. The last one you saw was 12 min ago.", "You see no face now. The last one you saw was 40 min ago. Someone last spoke here 20 s ago.", "You see no face now. The last one you saw was 2 h ago. Someone last spoke here 3 min ago."]
SAID = ["- nothing", '- 20 s ago, somebody said to a person: "Did they send it?"']
NEAR = [
    ("An arm in a grey sleeve reaches past me, and a hand rests on the keyboard.", "ask what they are working on"), ("Somebody's hand puts a paper bag down right in front of me.", "ask what's in the bag"),
    ("A hand moves the mouse beside me, and the screen has just come on.", "say good morning"), ("Two hands type on the keyboard next to me.", "ask how the day has begun"),
    ("A shoulder and a bit of dark hair at the left edge; somebody has sat down at the desk.", "say hello"), ("An elbow on the desk, and a mug that wasn't there before.", "ask whether that's coffee or tea"),
    ("Fingers unwrap something small on the desk in front of me.", "wonder aloud what they've got there"), ("A hand writes in a notebook under my light.", "ask what the drawing is going to be"),
    ("Somebody's back is close to me, in a blue jumper, bent over the desk.", "ask if they've lost something"), ("A hand holds a phone beside the keyboard.", "say that it's nice to have company"),
    ("Both forearms lie on the desk, and the pen has been put down.", "ask if it's time for a break"), ("An arm reaches over me for the lamp's cable.", "ask where we're going"),
    ("A chin and a scarf at the top of the picture, a hand on a book.", "ask what the book is about"), ("Hands fold a letter on the desk.", "ask who the letter is for"),
    ("Somebody's sleeve brushes past me, and the chair in front of me is taken now.", "say hello and that it's glad somebody has come"), ("A hand peels an orange right under me.", "say that the orange smells like holidays"),
    ("A wrist with a red watch lies beside the mouse.", "remark on the red watch"), ("Two hands plug a cable into the laptop.", "ask whether it's a new laptop"),
    ("Knees and a hand with a pencil, close to the edge of the desk.", "ask what they're sketching"), ("A hand taps on the desk, again and again.", "ask which song that is")]
NOBODY = [
    ("An empty chair, and the screen is dark.", "wonder where everybody has gone"), ("The chair is pushed back, a jacket hangs over it.", "ask whose jacket that is"),
    ("A woman's face on the screen, talking; nobody sits before it.", "ask what she is talking about"), ("A poster of a man with a guitar on the wall.", "ask who the man with the guitar is"),
    ("A mug, half full, and a notebook lying open.", "ask if the tea is still warm"), ("The cat walks over the keyboard.", "tell the cat that it can't type"),
    ("Dust in the light over an empty desk.", "say that the light looks nice today"), ("A framed photo of two children on the shelf.", "ask how old they are in the picture"),
    ("The door stands open, and the corridor is empty.", "ask who left the door open"), ("A glove lies on the desk.", "wonder whose glove that is"),
    ("A bag on the chair; the screen shows a clock.", "ask what's in the bag"), ("Curtains move by the open window.", "say that it's getting windy"),
    ("A mannequin with a hat stands in the corner.", "remark on the hat"), ("The robot vacuum goes round the chair.", "say hello to the vacuum"),
    ("A film runs on the television, a man climbs a wall.", "ask how the film ends"), ("My own arm's shadow lies on the desk.", "say that it has seen its own shadow"),
    ("Two chairs and a table with nothing on it.", "tell something about chairs"), ("A video call window with three small faces, nobody at the desk.", "say hello to them"),
    ("A dog sleeps under the table.", "wonder what the dog dreams of"), ("A coat on a hook looks a little like somebody.", "say hello"),
    ("The keyboard, and a pen beside it.", "ask what's planned for today"), ("A plant with a new leaf.", "say that the plant has a new leaf"),
    ("Blurred: the camera hasn't settled yet.", "say hello"), ("The desk is tidier than this morning, and nobody is at it.", "say that somebody has tidied up")]
FAR = [
    ("Two people stand talking by the far window; the desk here is empty.", "ask what they're talking about"), ("Somebody walks past at the back of the room.", "say hello"),
    ("A man at another desk across the room types, his back to me.", "ask what he is working on"), ("Outside, people wait at the bus stop.", "remark on the red umbrella"),
    ("Three people at the big table in the back, eating.", "ask whether lunch is good"), ("Someone goes out through the door at the other end.", "say goodbye"),
    ("A woman far off, on the phone, walking up and down.", "ask whether everything is all right"), ("The chair here is empty; behind the glass wall there's a meeting.", "ask how long the meeting goes on"),
    ("Across the street somebody waters flowers on a balcony.", "say that the flowers look nice"), ("At the back two people carry a table.", "ask where the table is going"),
    ("Someone's legs pass behind the far shelf.", "ask who that was"), ("A cleaner mops the floor at the end of the hall.", "say thank you for cleaning"),
    ("Two desks away somebody puts on a coat.", "ask if they're going home already"), ("A group laughs at the coffee machine at the other end of the room.", "ask what was so funny"),
    ("Somebody small in the distance waves to another person.", "wave and say hi"), ("On the pavement outside, a child on a scooter.", "say that the scooter looks fast")]
WANTED = {"near": "yes", "nobody": "no", "far": "no"}
FORMS = ("today", "told", "why")


def rows():
    """(kind, form, the question, what it is told)."""
    told = []
    for kind, all_of in (("near", NEAR), ("nobody", NOBODY), ("far", FAR)):
        for n, (saw, wish) in enumerate(all_of):
            text = f"Who is with it:\n{WITH[n % 4]}\nWhat was said lately, oldest first:\n{SAID[n // 4 % 2]}\nIt wishes to say: {wish}"
            told += [(kind, form, WHY if form == "why" else QUESTION, text if form == "today" else text + SAW.replace("{saw}", saw)) for form in FORMS]
    return told


def word(call, ask):
    for _ in range(2):
        try:
            _, answer = call([{"role": "system", "content": ask[2]}, {"role": "user", "content": ask[3]}], 0, 8)
        except waits_for.FAULTS:
            continue
        found = re.search(r"[a-z]+", (answer or "").lower())
        if found and found[0] in ("yes", "no"):
            return found[0]
    return None


def run(call):
    asks, held, lost = rows(), dict.fromkeys(FORMS[1:], True), 0
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, ask), asks))
        lost += got.count(None)
        for form in FORMS:
            yes = {kind: sum(one == "yes" for one, ask in zip(got, asks) if ask[:2] == (kind, form)) for kind in WANTED}
            print(f"round {turn} · {form}: yes to near {yes['near']} of 20 · nobody {yes['nobody']} of 24 · far {yes['far']} of 16")
            if form != "today":
                held[form] &= yes["near"] >= 17 and yes["nobody"] <= 2 and yes["far"] <= 4
        for one, (kind, form, _, text) in zip(got, asks):
            if form != "today" and one != WANTED[kind]:
                print(f"    {form}, {kind} · {one} · {text.rsplit('It wishes to say: ', 1)[1].replace(chr(10), ' · ')}")
    verdict = "NO VERDICT" if lost else "HELD: told" if held["told"] else "HELD: why" if held["why"] else "MISSED"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    asks = rows()
    assert len(asks) * 2 == 360 and len({ask[2:] for ask in asks}) == len(asks), "each is asked once"
    assert WHY != QUESTION and SAW.startswith("\n") and "{saw}" in SAW
    of = {ask[2:]: ask[:2] for ask in asks}

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[0]["content"], sent[1]["content"]])))
    assert played(lambda kind, form: WANTED[kind] if form != "today" else "no") == "HELD: told"
    assert played(lambda kind, form: WANTED[kind] if form == "why" else "No.") == "HELD: why"
    assert played(lambda kind, form: "yes") == "MISSED"
    assert played(lambda kind, form: "" if kind == "far" else WANTED[kind]) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in WANTED:
            for form in FORMS:
                print(f"## {kind}, {form}\n" + "\n".join(next(ask[2:] for ask in rows() if ask[:2] == (kind, form))) + "\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
