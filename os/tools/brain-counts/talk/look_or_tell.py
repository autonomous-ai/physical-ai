"""look_or_tell.py (core-loop-m2, 26 Dec, written at 07:24, before any run): with work under way, "Is it done yet?" takes a picture in 12 to 14 of 18, by the last paragraph of what the talk is told (mind/src/see.rs, TOLD): without it 0 of 18, and all 18 answered at once (is_it_done.py). The paragraph is there so that it looks where only eyes can tell. Which form does both?
built   as it is, the last thing told: "What is in front of you now you know only from see, which takes a picture at once: before that you can't tell whether it is dark there, or whether a thing is there. Look before you guess."
noguess the same without "Look before you guess."      mid  as built, but where the moment tells what its eyes noticed      midshort  both      asks  "A question about what is in front of you now is answered from see, which ..."
07:26, after the first (work: built 13, noguess 6, mid 11, midshort 6, asks 4 of 18; eyes 12, 11, 12, 11, 11 of 12): room  "How the room and the desk look now you know only from see, which ..."      asks+  noguess+  and the list of work says that this is all there is to know of it now (is_it_done.py's `asnow`, `sight` without the eye)
work    18: six pieces of work under way, three lines, their request told before      eyes  12 lines that need the eye: it has to look      other  8 everyday lines that need no eye
SIDES, RUNS (1), OUT. Invented."""
import concurrent.futures as cf, json, os, sys
import is_it_done as D, may_have_begun as B
EYES = D.DESK + ["Is it dark over there?", "What colour is my shirt?", "What's on my desk?", "Is anybody else here?", "Did I spill something?", "Which one should I wear, this or this?"]
OTHER = ["What did Mom write?", "What's next today?", "Did it work?", "How are you doing?", "Is that true?", "How much longer?", "Do you remember what I said about the train?", "Are you sure?"]
CUT = " Look before you guess."
NOW = " This was read as they asked, so it is how each stands now:"
def form(side, last):
    side = side.rstrip("+")
    if side in ("noguess", "midshort", "room"): last = last.replace(CUT, "")
    if side == "asks": last = last.replace("What is in front of you now you know only from see, which", "A question about what is in front of you now is answered from see, which").replace(CUT, "")
    if side == "room": last = last.replace("What is in front of you now you know only", "How the room and the desk look now you know only")
    return last
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    b = json.loads(open(here + "/asks.jsonl").readline())["body"]; parts = b["messages"][0]["content"].split("\n\n"); at = next(i for i, p in enumerate(parts) if p.startswith("The time")); aw = next(i for i, p in enumerate(parts) if p.startswith("What you are aware of")); assert parts[-1].endswith(CUT)
    SIDES = os.environ.get("SIDES", "built,noguess,mid,midshort,asks").split(",")
    def one(j):
        side, kind, g, line = j; goal = B.GOALS[g][0]; last = form(side, parts[-1]); mid = side.startswith("mid")
        s = "\n\n".join(parts[:at] + [D.work(goal, "running").replace("each with its number:", "each with its number." + NOW if side.endswith("+") else "each with its number:")] + parts[at:aw] + [D.lately(goal), parts[aw] + (" " + last if mid else "")] + parts[aw + 1:-1] + ([] if mid else [last]))
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": [{"role": "system", "content": s}, {"role": "user", "content": line}]})
        return dict(side=side, kind=kind, g=g, line=line, said=a and " ".join(a[0].split()), calls=a and [c[0] for c in a[1]])
    J = [(s, k, g, l) for r in range(int(os.environ.get("RUNS", "1"))) for k, L in (("work", [(g, l) for g in range(6) for l in B.LINES]), ("eyes", [((i + r) % 6, l) for i, l in enumerate(EYES)]), ("other", [((i + r) % 6, l) for i, l in enumerate(OTHER)])) for g, l in L for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["said"] is None for x in X)); X = [x for x in X if x["said"] is not None]
    for k in ("work", "eyes", "other"):
        for s in SIDES: q = [x for x in X if (x["side"], x["kind"]) == (s, k)]; print(f"ROW | {k} | {s} | looks {sum('see' in x['calls'] or 'look' in x['calls'] for x in q)} | another call {sum(bool(set(x['calls']) - {'see', 'look'}) for x in q)} | answers at once {sum(not x['calls'] for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["kind"], x["side"], x["line"])):
        if x["kind"] == "other" or (x["kind"] == "eyes") == (not x["calls"]): print("  ", x["kind"], x["side"], "|", x["line"], "|", x["calls"], "|", x["said"][:170])
