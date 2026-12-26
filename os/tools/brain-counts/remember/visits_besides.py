"""visits_besides.py (core-loop-m2, 27 Dec, 01:32, before any run): Builder #2's 11eb0b12e5. The page as it is ("before" of visits.py); memory's answer to a day asked with words as built, or with what the day has besides. KEPT=1: such a search also finds what was kept that day, as the real store does (Learn, 8100130789). BESIDES=1. SET and PLAY as in visits.py."""
import os, visits as v
as_built = v.recall
def recall(args):
    got = as_built(args); dated = args.get("from") or args.get("to")
    if not (dated and args.get("words")) or (not got["ok"] and not (args.get("from") or args["to"]) <= v.DAY <= (args.get("to") or args["from"])): return got
    if os.environ.get("WHOLE") == "1":  # b858532b22 (02:23): a day asked for with words brings all that was said on it
        return {"ok": True, "found": [v.y.under(v.y.THAT_DAY, (["kept (number 31), from someone: keep the blue gate in mind"] if os.environ.get("KEPT") == "1" else []) + v.TALK)]}
    found = list(got.get("found", [])); n = sum(len([l for l in f.split("\n") if l.strip().startswith("- ")]) for f in found if isinstance(f, str))
    if os.environ.get("KEPT") == "1" and not found: found = ["Kept on Friday, 25 December: they asked you to keep the blue gate in mind."]
    out = {"ok": True, "found": found} if found else {"ok": False, "why": "nothing_found"}
    left = 4 - (1 if n else 0)
    if os.environ.get("BESIDES") == "1" and left > 0: out["besides"] = f"Exchanges of those days that aren't told here: {left}. Ask for the days without words to see what else was said."
    return out
v.recall = recall
v.main()
