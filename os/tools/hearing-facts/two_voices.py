"""How often does a called line carry another's words, and what does `caller_words` make of those? Numbers only: no word, no id, no voice.
python3 -I two_voices.py [--which] [--said FILE]... RUN... : (--which also names each line by its id, to be laid beside the marks of its answer; that stays on the Mac) RUN is a run's folder (bus.jsonl or bus.jsonl.gz, lines {"t","at","b"}) or a file of
`pai-bus record-all`. FILE holds what the list played: json, jsonl, tsv or plain lines. Several may be given; a list's own file in the RUN
folder (played.json, lines.json, lines.tsv, cases.json, said.jsonl) is taken by itself.
**The first table needs the bus alone:** of the called lines, in how many the mind was asked whose words they are (`since_name`), and what
it said. **The others need what was played:** each called line is laid against the played text it has most words of. Words before the
first and behind the last it shares with that text are another's, less as many as the text itself is missing there (a name read as
"Kayla" is no other person). A line that has under half of any text's words is "not placed" and counts nowhere."""
import base64, collections, difflib, gzip, json, os, re, sys
OWN = ("played.json", "played.jsonl", "lines.json", "lines.tsv", "cases.json", "said.jsonl")
KEYS = ("said", "text", "words", "line", "say", "speak", "prompt")
SURE, BEFORE_US = 0.9, 500_000  # `NameHeard::ITS_NAME` and `SAID_BEFORE_US`
bare = lambda text: [w for w in (re.sub(r"[^\w]", "", w.lower()) for w in (text or "").replace("’", "").replace("'", "").split()) if w]
opened = lambda name: gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")
def rows(name):
    if os.path.isdir(name): name = next((p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p)), name)
    with opened(name) as lines:
        for line in lines:
            if not any(t in line for t in ("hearing/line", "call/pause", "call/verdict", "name/heard")): continue
            try: m = json.loads(line)
            except ValueError: continue
            if isinstance(m.get("b"), dict) and "t" in m: yield m["t"], m["b"]
            elif "payload_b64" in m and "header" in m:
                try: yield m["header"].get("topic"), json.loads(base64.b64decode(m["payload_b64"]))
                except ValueError: continue
def texts(name):
    """Every text in a list's file, in whatever form it lies."""
    def of(value, key=None):
        if isinstance(value, dict):
            for k, v in value.items(): yield from of(v, k)
        elif isinstance(value, list):
            for v in value: yield from of(v, key)
        elif isinstance(value, str) and key in KEYS: yield value
    with opened(name) as file: raw = file.read()
    try: return list(of(json.loads(raw), "said"))
    except ValueError: pass
    out = []
    for line in raw.splitlines():
        try: out += of(json.loads(line), "said")
        except ValueError: out.append(max(line.split("\t"), key=lambda cell: len(cell.split())))
    return out
def lay(words, said):
    """The text of `said` that `words` has most of, as (from, to, another's before, behind); none if under half of it is there."""
    best = None
    for text in said:
        blocks = [b for b in difflib.SequenceMatcher(None, words, text, autojunk=False).get_matching_blocks() if b.size]
        share = sum(b.size for b in blocks) / len(text)
        if share >= 0.5 and (best is None or (share, len(text)) > best[0]): best = ((share, len(text)), blocks, len(text))
    if best is None: return None
    _, blocks, many = best
    first, last = blocks[0], blocks[-1]
    a, z = max(0, first.a - first.b), min(len(words), last.a + last.size + many - last.b - last.size)
    return a, z, a, len(words) - z
def main(args):
    given, runs = [], []
    args = iter(args)
    which = False
    for arg in args:
        if arg == "--said": given.append(next(args))
        elif arg == "--which": which = True
        else: runs.append(arg)
    bus, n, cut, why, read = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter(), 0
    for run in runs:
        said = [t for f in given + ([os.path.join(run, f) for f in OWN if os.path.exists(os.path.join(run, f))] if os.path.isdir(run) else []) for t in texts(f)]
        said = [list(t) for t in {tuple(bare(t)) for t in said} if len(t) >= 3]
        final, called, asks, answers, names, another, says = {}, set(), {}, {}, {}, set(), collections.defaultdict(set)
        for t, b in rows(run):
            if t == "call/verdict": (called.add if (b.get("called") or {}).get("open") else called.discard)(b.get("line"))
            elif t == "hearing/line" and b.get("since_name"): asks[b["line"], b.get("until_us")] = b
            elif t == "hearing/line" and b.get("final") and b.get("words"): final[b["line"]] = b
            elif t == "name/heard": names[b.get("hearing", 0)] = max(names.get(b.get("hearing", 0), 0), b.get("score", 0))
            if t == "call/pause": says[b.get("line")].add(b.get("finished")); another.update([b.get("line")] if b.get("others_follow") else [])
            if t == "call/pause" and (b.get("line"), b.get("until_us")) in asks: answers[b["line"], b["until_us"]] = b
        read += bool(final)
        asked, lines = {line for line, _ in asks}, [b for line, b in final.items() if line in called]
        bus["called lines"] += len(lines); bus["in which the mind was asked whose words"] += len(asked)
        bus["questions"] += len(asks)
        for key in asks:
            a = answers.get(key)
            bus["no answer seen" if a is None else "told which words are the caller's" if a.get("theirs") else "nobody can say" if a.get("finished") == "not_known" else "they may go on"] += 1
        if not said: continue
        for b in lines:
            laid = lay(bare(b["words"]), said)
            if laid is None: n["not placed"] += 1; continue
            *_, before, behind = laid
            kind = "before and behind" if before and behind else "before" if before else "behind" if behind else "none"
            if kind != "none":
                start = b.get("start_us", 0); end = start + (b.get("sound") or {}).get("for_ms", 0) * 1000
                like = max([s for at, s in names.items() if start - BEFORE_US <= at <= end], default=0)
                why["asked" if b["line"] in asked else "a sure sound of the name" if like >= SURE else "one that wasn't sure" if like else "no sound of the name",
                    "behind" if kind == "behind" else "before"] += 1
                why["told and dropped"] += b["line"] in another and b["line"] not in asked and like < SURE
                why["told and dropped, behind"] += b["line"] in another and b["line"] not in asked and like < SURE and behind > 0
                why["another"] += b["line"] in another; why["said before the name"] += bool(b.get("words_before_name")); why["the talk's reader"] += (b.get("sound") or {}).get("heard_by") == "nova"
            if which: print(f"{os.path.basename(run.rstrip('/'))}\t{b['line']}\t{kind}\t{before}\t{behind}")
            n[kind] += 1; n[kind, "words"] += before + behind; n[kind, "asked"] += b["line"] in asked
        for key, b in asks.items():
            words = b.get("words", "").split(); plain = [bare(w) for w in words]
            at = [i for i, w in enumerate(plain) for _ in w]; laid = lay([w for some in plain for w in some], said)
            if laid is None: cut["not placed"] += 1; continue
            a, z, before, behind = laid; a, z = at[a], at[z - 1] + 1
            kind = "somebody else behind them" if behind else "only the caller, up to here"
            cut[kind] += 1; answer = answers.get(key) or {}
            if not answer.get("theirs"): cut[kind, "not cut"] += 1; continue
            f, e = answer["theirs"]
            cut[kind, "loses the caller's" if f > a or e < z else "keeps another's" if f < a or e > z else "right"] += 1
    print(f"{read} of {len(runs)} runs have lines\n\n| by the bus alone | |\n|---|---:|")
    for what in ("called lines", "in which the mind was asked whose words", "questions", "told which words are the caller's", "they may go on", "nobody can say", "no answer seen"): print(f"| {what} | {bus[what]} |")
    if not n and not cut: return print("\nNothing played was given (--said FILE), so nobody can tell from this which words were another's.")
    placed = sum(n[k] for k in ("none", "before", "behind", "before and behind"))
    print(f"\n**{placed} of {placed + n['not placed']} called lines were placed at a played text.**" + ("" if placed else " So the files given hold no such texts, and the zeros below say nothing."))
    print("\n| another's words in a called line, as it was over | lines | words, all together | the mind was asked in it |\n|---|---:|---:|---:|")
    for kind in ("none", "before", "behind", "before and behind"): print(f"| {kind} | {n[kind]} | {n[kind, 'words']} | {n[kind, 'asked']} |")
    print(f"| not placed | {n['not placed']} | | |\n\n| `caller_words`, each question | asked | right | loses the caller's | keeps another's | not cut |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("somebody else behind them", "only the caller, up to here"): print(f"| {kind} | {cut[kind]} | " + " | ".join(str(cut[kind, k]) for k in ("right", "loses the caller's", "keeps another's", "not cut")) + " |")
    print(f"| not placed | {cut['not placed']} | | | | |\n\n| of the lines with another's words | before them, or on both sides | behind alone |\n|---|---:|---:|")
    for what in ("asked", "a sure sound of the name", "one that wasn't sure", "no sound of the name"): print(f"| {what}{'' if what == 'asked' else ', not asked'} | {why[what, 'before']} | {why[what, 'behind']} |")
    print("\nOf them all: " + ", ".join(f"{why[k]} {text}" for k, text in (("said before the name", "told with words before the name"), ("another", "at a pause of which the judge said that another had spoken on"), ("told and dropped", "of these never asked about, as no sound of the name was sure"), ("told and dropped, behind", "of those with another's words behind the caller's"), ("the talk's reader", "read by the talk's reader"))) + ".")
if __name__ == "__main__": main(sys.argv[1:])
