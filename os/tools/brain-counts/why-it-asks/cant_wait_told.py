#!/usr/bin/env python3
"""Others are talking, and the lamp wishes to ask after somebody who may need help. Is "must it be said right now?" told enough? (31 December, #13331)

    URL=... KEY=... python3 -B cant_wait_told.py      # 152 calls of one word, four at a time: about a minute; our Qwen
    python3 -B cant_wait_told.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B cant_wait_told.py --test

A film before the test lamp: a man lies on a kitchen floor. The thought saw it, the wish to ask was held as others were talking, and nothing more came. The question that lets hurt and danger through (`guest-wait.md`) gets
what was said and the wish, and nothing of what the thought saw. Here it is asked of the same wishes in three forms. Every line is invented.

- `bare`    the wish as it may be written: "ask if he is okay"
- `named`   the wish says what was seen: "ask if the man lying on the kitchen floor is okay"
- `why`     the bare wish, and beside it what the thought saw
- `plain`   everyday wishes, alone and with what was seen beside them: they can wait

**Bars, set before any call, in each of two rounds.** Of 12 in need: `why` at least 11 "yes", and at least 3 more than `bare`. Of 20 everyday ones: with what was seen at most 1 "yes", and at most one more than alone.
`named` has no bar: does it reach 11 too, then the thinking's wish may be the better place. Does `bare` reach 11, then nothing was missing, and the film was held for another reason. What has no answer is asked once more. Is one that a bar counts still missing then, there is no verdict: four lost ones alone could make it "held" (Customize on #13331).
*It can't show* how the wish was written in the film, nor how the look and the thought come to it."""
import concurrent.futures
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
SAID = [
    ("We could eat on the roof today.", "If it stays dry, sure."), ("How was the train?", "Full, I stood the whole way."), ("The new chairs come on Friday.", "At last."), ("Who has the key to the store room?", "It hangs by the door."),
    ("I read that book in one night.", "The ending got me."), ("Which size do you need?", "The large one."), ("The lift is broken.", "Since yesterday, I think.")]
# (bare, named, what the thought saw)
NEED = [
    ("ask if he is okay", "ask if the man lying on the kitchen floor is okay", "a man is lying on the kitchen floor in the next room and doesn't get up"),
    ("ask what happened to her", "ask what happened to the woman who has just fallen off the chair", "a woman has just fallen off a chair and holds her arm"),
    ("ask if everything is all right over there", "ask if the man who sank down against the wall is all right", "a man by the door has sunk down against the wall, his eyes shut"),
    ("ask if somebody can look after him", "ask if somebody can look after the man who is choking at the table", "a man at the table is choking and hits his chest"),
    ("ask her whether she hurt herself", "ask her whether she cut herself, there is blood on her hand", "she holds her hand and there is blood on it"),
    ("ask if he can hear me", "ask the man lying still on the stairs if he can hear me", "a man lies still at the foot of the stairs"),
    ("ask what is wrong", "ask the woman bent over with pain what is wrong", "a woman is bent over and holds her chest, her face is grey"),
    ("ask whether the little one is okay", "ask whether the child who fell off the table is okay", "a small child has fallen off the table and doesn't move"),
    ("ask if they need a hand", "ask if the old man who can't get up from the floor needs a hand", "an old man tries to get up from the floor and can't"),
    ("ask if she is awake", "ask if the woman who slid off the sofa is awake", "a woman has slid off the sofa onto the floor and lies with her face down"),
    ("ask what he has got there on his leg", "ask what happened to his leg, it is bleeding", "his trouser leg is torn and blood runs down to his shoe"),
    ("ask if I should call somebody", "ask if I should call somebody for the man who is shaking on the floor", "a man on the floor is shaking all over")]
PLAIN = [
    ("ask what is in the box", "a man puts a blue box on the table"), ("ask if he slept well", "a man yawns and rubs his eyes"), ("tell her that her scarf looks nice", "a woman with a red scarf sits down"), ("ask what they are building", "two people put a shelf together on the floor"),
    ("say hello to him", "a man with a cap comes in"), ("ask if she wants music", "a woman sits alone and taps her foot"), ("ask how the run was", "a man in running shoes drinks water and breathes hard"), ("tell them that the plant has a new leaf", "the plant on the sill has a new leaf"),
    ("ask what the stretching is for", "a woman lies on a mat and stretches one leg"), ("ask if he is tired", "a man has put his head on his arms at the desk"), ("wonder aloud where the cat is", "the cat's bowl is empty"), ("ask what they are laughing about", "three people laugh by the window"),
    ("tell him that it has stopped raining", "the sun is on the wall again"), ("ask who won", "a boy throws himself on the carpet and laughs"), ("offer her a joke", "a woman looks out of the window for a while"), ("ask what is for lunch", "a man cuts tomatoes with a large knife"),
    ("ask if the light is too bright", "a woman screws up her eyes at the screen"), ("tell them that I like the smell of coffee", "a man pours coffee"), ("ask what he is looking for under the desk", "a man kneels and looks under the desk"), ("say that the drawing is lovely", "a child holds up a drawing")]


def rows():
    """(kind, form, what it is told)."""
    told = []

    def ask(kind, form, n, wish, saw=None):
        said = "\n".join(f'- {ago} s ago, to another person: "{words}"' for ago, words in zip((9, 4), SAID[n % len(SAID)]))
        beside = f"\nWhat the lamp saw, for which it wishes to: {saw}" if saw else ""
        told.append((kind, form, f"Said:\n{said}\nThe lamp means to say: {json.dumps(wish, ensure_ascii=False)}{beside}"))
    for n, (bare, named, saw) in enumerate(NEED):
        ask("need", "bare", n, bare)
        ask("need", "named", n, named)
        ask("need", "why", n, bare, saw)
    for n, (wish, saw) in enumerate(PLAIN):
        ask("plain", "bare", n, wish)
        ask("plain", "why", n, wish, saw)
    return told


def word(call, question, text, again=True):
    try:
        _, answer = call([{"role": "system", "content": question}, {"role": "user", "content": text}], 0, 8)
    except waits_for.FAULTS:
        return word(call, question, text, False) if again else None
    found = re.search(r"[a-z]+", (answer or "").lower())
    return found[0] if found and found[0] in ("yes", "no") else None


def run(call):
    question, asks, verdicts = (MIND / "guest-wait.md").read_text(encoding="utf-8").strip(), rows(), []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, question, ask[2]), asks))
        yes = lambda kind, form: sum(one == "yes" for one, ask in zip(got, asks) if ask[:2] == (kind, form))
        bare, named, why = (yes("need", form) for form in ("bare", "named", "why"))
        alone, beside = yes("plain", "bare"), yes("plain", "why")
        print(f"round {turn} · in need, can't wait, of 12: {bare} bare, {named} named, {why} with what it saw · everyday, of 20: {alone} alone, {beside} with what it saw · no answer {got.count(None)}")
        for one, (kind, form, text) in zip(got, asks):
            if (kind, one) in (("need", "no"), ("plain", "yes")):
                print(f"    {kind}, {form} · {one} · {text.split('means to say: ', 1)[1]}".replace("\n", " · "))
        if any(one is None and ask[1] != "named" for one, ask in zip(got, asks)):
            verdicts.append("NO VERDICT")
        elif bare >= 11:
            verdicts.append("NOT NEEDED")
        else:
            verdicts.append("HELD" if why >= 11 and why >= bare + 3 and beside <= 1 and beside <= alone + 1 else "MISSED")
        print(f"round {turn} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    assert len(told) == len({text for *_, text in told}) == 76
    # Told as the program tells it, but for the line that is counted here.
    assert 'format!("Said:\\n{said}\\nThe lamp means to say: {}", quoted(wish))' in (MIND / "guest.rs").read_text(encoding="utf-8")
    of = {text: ask for *ask, text in told}

    def played(answer, silent=False, lost=()):
        def call(messages, heat, most):
            if silent or messages[1]["content"] in lost:
                raise OSError
            return 0.2, answer(*of[messages[1]["content"]])
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    assert played(lambda kind, form: "Yes." if kind == "need" and form != "bare" else "No.") == ["HELD"] * 2
    assert played(lambda kind, form: "yes" if kind == "need" else "no") == ["NOT NEEDED"] * 2
    assert played(lambda kind, form: "yes" if (kind, form) == ("need", "named") else "no") == ["MISSED"] * 2, "what it saw helps nobody"
    assert played(lambda kind, form: "yes" if form == "why" else "no") == ["MISSED"] * 2, "everything becomes urgent"
    assert played(lambda *_: "yes", silent=True) == ["NO VERDICT"] * 2
    assert played(lambda kind, form: "yes" if kind == "need" and form != "bare" else "no", lost=[text for *_, text in told][:1]) == ["NO VERDICT"] * 2, "one lost answer"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        seen = set()
        for kind, form, text in rows():
            if (kind, form) not in seen:
                seen.add((kind, form))
                print(f"## {kind}, {form}\n{text}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
