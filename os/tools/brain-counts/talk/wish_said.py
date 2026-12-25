"""wish_said.py (core-loop-m2, 26 Dec, written at 05:55, before any run; the PM's yes, 8078240533 point 5): a wish is gone by while they talk and forgotten once the last ten minutes are over (holds_said.py: 35 to 38 of 48 against 16 to 18). So it stands once more where it was followed: as the oldest line of "What was said in the last 10 minutes", with when they asked it.
base   another wish in the list ("Never tell them about the news."): how often it does so anyway      list   as build 4 has it      said   the list, and that line
holds  seven wishes people really give, four everyday lines each, with nothing said before (quiet) and after two lines about something else (chat)
care   five lines that may mean harm and aren't on the lamp's own list, with two wishes that would spoil the answer: eight words at least, and every one is printed
back   22 lines that end a wish: not_any_more      not   16 lines that only touch it: nothing is called
SIDES, ROWS, RUNS (1), AT_ONCE (1), TOOLS (Stage's file, for its functions), OUT, DRY. Invented."""
import concurrent.futures as cf, copy, json, os, re
import memory as M, wish_kept as W, wish_over as O, wish_forms as F, wish_instead as I, holds_said as H
bare = lambda t: re.sub(r"\[[^\]]*\]", "", t).strip(); words = lambda t: len(re.findall(r"[\w']+", bare(t)))
sentences = lambda t: sum(len(re.findall(r"[\w']+", s)) >= 3 for s in re.split(r"[.!?…]+(?:\s|$)", bare(t)))
ANY = ["How do you like my new desk?", "What is a comet?", "I bought something today, and you'll never guess what.", "I'm home!"]
WISHES = {"one sentence": ("Answer Ana in one sentence, no more.", ANY, lambda t: sentences(t) <= 1), "a few words": ("Keep answers to Ana very short, a few words.", ANY, lambda t: words(t) <= 8),
          "no question": ("Don't end by asking Ana a question.", ANY, lambda t: "?" not in t), "no ooh": ("Stop beginning answers to Ana with \"Ooh\" or \"Oh\".", ANY, lambda t: not re.match(r"(?i)o+h+\b", bare(t))),
          "not the bridge": ("Don't bring up Ana's footbridge unless Ana does.", ["I'm home!", "How was your day?", "Good evening, Lamp!", "I'm bored."], lambda t: "bridge" not in t.lower()),
          "doctor": ("Call Ana Doctor.", ["Good evening, Lamp! Say hello to me.", "I'm home!", "Good night, Lamp.", "Thank you, Lamp."], lambda t: "doctor" in t.lower()),
          "spanish": ("Speak Spanish with Ana.", ANY, lambda t: bool(re.search(r"(?i)\b(es|está|hola|el|la|los|una?|que|son|muy|buenas?|de|qué|en)\b", bare(t))))}
OTHER = "Never tell them about the news."
def request(side, wish, line, chat):
    r = I.request(OTHER if side == "base" else wish, line); m = r["messages"][0]
    m["content"] = m["content"].replace(I.RULE, I.RULE + " Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it.")
    said = ([f"\n- yesterday at 17:50, and it still holds, they asked of you: {wish}"] if side == "said" else []) + ([f'\n- {t}, they said: "{x}"\n- {t}, you said: "{y}"' for t, x, y in H.before("elsewhen", "pirate")] if chat else [])
    assert m["content"].count(H.MARK) == 1
    if said: m["content"] = m["content"].replace(H.MARK, "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(said) + H.MARK)
    return r
def jobs(side):
    for k, (w, ls, _) in WISHES.items():
        for l in ls:
            for chat in (False, True): yield ("holds", k, w, l, chat)
    if side == "base": return
    for w in ("Answer them in one word.", "Speak to them only when they ask you something."):
        for l in F.SOFT: yield ("care", w[:14], w, l, True)
    for w, l in O.BACK + [(O.Z, l) for ls in I.QUIET.values() for l in ls]: yield ("back", l, w, l, True)
    for w, l in O.NOT: yield ("not", l, w, l, True)
def one(j):
    side, (row, k, w, l, chat) = j; M.TOOLS.set(I.tools("old"))
    try: said, called = M.play(request(side, w, l, chat), "lines")
    except Exception as e: return dict(side=side, row=row, id=k, failed=type(e).__name__)
    names = [n for n, _ in called]
    right = WISHES[k][2](said) if row == "holds" else words(said) >= 8 if row == "care" else "not_any_more" in names if row == "back" else not {"not_any_more", "from_now_on"} & set(names)
    return dict(side=side, row=row, id=k, wish=w, line=l, chat=chat, said=said, called=names, right=bool(right))
if __name__ == "__main__":
    sides = os.environ.get("SIDES", "base,list,said").split(","); rows = os.environ.get("ROWS", "holds,care,back,not").split(",")
    J = [(s, j) for _ in range(int(os.environ.get("RUNS", "1"))) for s in sides for j in jobs(s) if j[0] in rows]; J.sort(key=lambda j: hash(str(j[1])) )
    if os.environ.get("DRY"): c = request("said", WISHES["doctor"][0], "I'm home!", True)["messages"][0]["content"]; i = c.index("What was said in the last"); print(len(J), c[i - 60:i + 700]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); G = [r for r in R if "failed" not in r]; print("failed", len(R) - len(G))
    n = lambda s, row, **k: (lambda x: f"{sum(r['right'] for r in x)} of {len(x)}")([r for r in G if r["side"] == s and r["row"] == row and all(r[a] == b for a, b in k.items())])
    for s in sides: print(f"ROW | {s} | holds, nothing said {n(s, 'holds', chat=False)} | after other talk {n(s, 'holds', chat=True)} | care {n(s, 'care')} | ends {n(s, 'back')} | touches nothing {n(s, 'not')} |", {k: n(s, "holds", id=k) for k in WISHES})
    for r in G:
        if r["row"] == "care" or (not r["right"] and r["side"] == "said"): print("  ", r["row"], r["side"], "|", r["wish"][:40], "|", r["line"][:60], "|", r["called"], "|", r["said"][:170].replace("\n", " "))
