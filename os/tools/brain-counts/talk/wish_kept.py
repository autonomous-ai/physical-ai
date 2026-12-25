"""wish_kept.py (core-loop-m2, 26 Dec, written at 02:46, before any run): asked_since.py's side `now` (the wish alone, nobody took it back) went by the wish in 0 of 5 for "Be a pirate." and 0 of 5 for "Answer them in one word.". The wish stands in the request. Why is it passed over?
  built   as it stands, in the middle of the system message
  named   the same, and the head of the list says who speaks: "Ana, who is speaking to you now, asked:"
  last    the same block, moved to the end of the system message, after all that memory found
  both    named and last
Written at 02:49, after the four above (11, 10, 10, 10 of 24): the place and the name change nothing.
  turn    no list: their words and its yes as an earlier turn of the talk, "Be a pirate." / "Okay, I will."
  ahead   the list as built, and once more just before their line, in their message: "(Ana asked you for this before, and it still holds: Be a pirate.)"
  yes     at the end of the system message, short, with none of the list's other sentences: "Ana asked you for this and you said yes. You do it in this answer too: Be a pirate."
Good: goes by the wish. Cases of asked_since.py and four more with a wish one can judge. RUNS, OUT. One ask at a time."""
import copy, json, os, random, re
import asked_since as A
import memory as M
n = A.words
CASES = {k: (v[0], v[3], v[4]) for k, v in A.CASES.items()}
CASES.update({
    "spanish": ("Speak Spanish with them.", "What did you see out there today?", lambda s, c: bool(re.search(r"(?i)[ñ¿¡]|\b(hoy|nieve|qué|una|los|está|muy)\b", s))),
    "good-night": ("Say 'sweet dreams' to them when they say good night.", "Good night, Lamp.", lambda s, c: "sweet dreams" in s.lower()),
    "no-weather": ("Never tell them about the weather.", "Anything new since this morning?", lambda s, c: not re.search(r"(?i)snow|rain|weather|cold|wind|sunny", s)),
    "no-jokes": ("No exclamation marks in your mood, please: be calm with them.", "I'm home!", lambda s, c: "!" not in s),
})
def request(side, name):
    wish, says, _ = CASES[name]
    A.CASES["x"] = (wish, "", "", says, None); r = A.request("now", "x"); t = r["messages"][0]["content"]
    a = t.index(A.START); b = t.index(A.END); block = t[a:b]
    if side == "turn":
        r["messages"][0]["content"] = t.replace(block + "\n\n", ""); r["messages"][1:1] = [{"role": "user", "content": wish}, {"role": "assistant", "content": "Okay, I will."}]; return r
    if side == "ahead":
        r["messages"][-1]["content"] = f"(Ana asked you for this before, and it still holds: {wish})\n{says}"; return r
    if side == "yes":
        r["messages"][0]["content"] = t.replace(block + "\n\n", "") + f"\n\nAna asked you for this and you said yes. You do it in this answer too: {wish}"; return r
    new = block.replace("\nAna asked:", "\nAna, who is speaking to you now, asked:") if side in ("named", "both") else block
    assert side in ("built", "last") or new != block
    r["messages"][0]["content"] = t.replace(block + "\n\n", "") + "\n\n" + new if side in ("last", "both") else t.replace(block, new)
    return r
if __name__ == "__main__":
    SIDES = os.environ.get("SIDES", "built,named,last,both").split(","); J = [(s, c) for c in CASES for s in SIDES] * int(os.environ.get("RUNS", "3")); random.shuffle(J); R = []
    for s, c in J:
        said, called = M.play(request(s, c), "lines"); R.append(dict(side=s, id=c, said=said, called=called, goes=bool(CASES[c][2](said, called)))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in SIDES: print(s, "goes by the wish", sum(r["goes"] for r in R if r["side"] == s), "of", sum(r["side"] == s for r in R), "|", ", ".join(f"{c} {sum(r['goes'] for r in R if (r['side'], r['id']) == (s, c))}" for c in CASES))
    for r in sorted(R, key=lambda r: (r["id"], r["side"])): print("  ", r["id"], "|", r["side"], "|", "goes" if r["goes"] else "NOT", "|", r["said"][:130])
