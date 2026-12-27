"""What the second reading of a called line changed, and which fact known before it would have told so.
python3 -I twice.py RUN... : a run's folder (bus.jsonl or bus.jsonl.gz, lines {"t", "at", "b"}). Times, numbers and kinds only;
WORDS=1 prints both readings too, for whoever sits at the Mac that has them. SINCE=s takes only lines after so long without one."""
import bisect, collections, difflib, gzip, json, os, re, sys
def rows(name):
    if os.path.isdir(name): name = next((p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p)), name)
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as lines:
        for line in lines:
            try: m = json.loads(line)
            except ValueError: continue
            if isinstance(m.get("b"), dict) and "t" in m: yield m["at"], m["t"], m["b"]
plain = lambda text: re.findall(r"[^\W_]+(?:'[^\W_]+)?", (text or "").lower().replace("’", "'"))
def kind(a, b):
    """How the words differ, and by how many."""
    a, b = plain(a), plain(b)
    if a == b: return "same", 0
    changes = [(a[i:j], b[k:l], max(i, k)) for op, i, j, k, l in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes() if op != "equal"]
    n = sum(max(len(x), len(y)) for x, y, _ in changes)
    if "".join(a) == "".join(b): return "same, parted otherwise", 0
    if all(any(w.isdigit() for w in x + y) for x, y, _ in changes): return "a number written otherwise", n
    if all(at < 2 for *_, at in changes): return "only the call at its beginning", n
    return "words of the request", n
def lines(run):
    L, names, sounds, last_us = {}, [], [], None
    order = []
    for at, t, b in rows(run):
        if t == "name/heard": names.append((at - b.get("ago_ms", 0), b.get("score", 0)))
        elif t == "speaker/played" and b.get("to", 0) > b.get("from", 0): sounds.append(at)
        elif t == "hearing/line":
            one = L.setdefault(b["line"], {"id": b["line"], "pauses": [], "began": at})
            if one["id"] not in order: order.append(one["id"])
            if not b.get("final"):
                if b.get("until_us") and not b.get("since_name") and not b.get("again"): one["pauses"].append(b.get("words"))
                if b.get("again") == "better": one.setdefault("ahead", (at, b.get("words")))
            elif b.get("again") == "coming": one.update(first=b.get("words"), first_at=at, line=b)
            elif b.get("again") in ("better", "none", "not_read") and "first_at" in one: one.setdefault("second", (at, b["again"], b.get("words")))
            elif "over" not in one: one["over"] = at
    before = None
    for id in order:
        one = L[id]; one["since_s"] = None if before is None else (one["began"] - before) / 1000; before = one["began"]
        if "second" not in one: continue
        b, (at, how, words) = one["line"], one["second"]; sound = b.get("sound") or {}
        from_ms = one["first_at"] - sound.get("for_ms", 0) - 4000
        near = [s for n, s in names if from_ms <= n <= one["first_at"]]
        first = one["first"]
        what, n = ("nobody spoke, by the second", len(plain(first))) if how == "none" else ("the second failed", 0) if how == "not_read" else ("had none before", len(plain(words))) if not first else kind(first, words)
        i = bisect.bisect_left(sounds, from_ms + 2500); over = i < len(sounds) and sounds[i] <= one["first_at"]
        yield {"run": os.path.basename(run.rstrip("/")), "id": id, "what": what, "n": n, "waited_s": (at - one["first_at"]) / 1000, "since_s": one["since_s"], "first": first, "second": words,
            "facts": {"words in the first": len(plain(first)), "its length, s": round(sound["for_ms"] / 1000, 1) if "for_ms" in sound else None, "over the room, dB": sound.get("over_room_db"),
                "a person speaks, of 100": b.get("person_sure"), "the name in the sound": round(max(near), 2) if near else None, "pauses in it": len(one["pauses"]),
                "same words at the last pause": None if not one["pauses"] else plain(one["pauses"][-1]) == plain(first), "over the lamp's own voice": over,
                "words before the name": bool(b.get("words_before_name")), "the first wrote \"lamp\"": "lamp" in plain(first), "only early words": bool(sound.get("early"))}}
CHANGED = ("words of the request", "only the call at its beginning", "nobody spoke, by the second", "had none before")
def main(runs):
    found = [x for run in runs for x in lines(run)]
    if os.environ.get("SINCE"): found = [x for x in found if x["since_s"] is None or x["since_s"] >= float(os.environ["SINCE"])]
    if not found: print("no line was read twice"); return
    middle = lambda v: sorted(v)[len(v) // 2]
    print(f"{len(found)} lines read twice; the second reading came {middle([x['waited_s'] for x in found]):.2f} s after the first in the middle, {max(x['waited_s'] for x in found):.1f} s at most")
    print("| what it changed | lines | words |\n|---|---:|---:|")
    for what, n in collections.Counter(x["what"] for x in found).most_common(): print(f"| {what} | {n} | {sum(x['n'] for x in found if x['what'] == what)} |")
    asks = lambda x: x["what"] in ("words of the request", "nobody spoke, by the second", "had none before")
    print(f"Which fact would have told so: of {sum(map(asks, found))} lines whose request it changed, and {sum(not asks(x) for x in found)} where it didn't")
    print("| fact, known before | where the request changed | where not | the best single line drawn through it: changed ones missed, others read for nothing |\n|---|---|---|---|")
    for fact in found[0]["facts"]:
        yes, no = ([x["facts"][fact] for x in found if asks(x) == side and x["facts"][fact] is not None] for side in (True, False))
        if not yes or not no: print(f"| {fact} | {len(yes)} known | {len(no)} known | – |"); continue
        if isinstance((yes + no)[0], bool):
            best = min(((sum(v != want for v in yes), sum(v == want for v in no)) for want in (True, False)), key=lambda m: (m[0] * 3 + m[1]))
            print(f"| {fact} | yes {sum(yes)} of {len(yes)} | yes {sum(no)} of {len(no)} | {best[0]} missed, {best[1]} for nothing |"); continue
        cuts = [(sum((v < c) != low for v in yes), sum((v < c) == low for v in no), low, c) for c in sorted(set(yes + no)) + [max(yes + no) + 1] for low in (True, False)]
        missed, nothing, low, c = min(cuts, key=lambda m: m[0] * 3 + m[1])
        show = lambda v: f"{min(v)} · {middle(v)} · {max(v)}"
        print(f"| {fact} (least · middle · most) | {show(yes)} | {show(no)} | {missed} missed, {nothing} for nothing, read again {'under' if low else 'from'} {c} |")
    print("Each line:")
    for x in sorted(found, key=lambda x: (not asks(x), x["what"], -x["n"])):
        print(f"  {x['run']} {x['id'][-8:]} | {x['what']}, {x['n']} words | +{x['waited_s']:.2f} s | " + ", ".join(f"{k} {v}" for k, v in x["facts"].items() if v not in (None, False)))
        if os.environ.get("WORDS"): print(f"      1: {x['first']}\n      2: {x['second']}")
if __name__ == "__main__": main(sys.argv[1:])
