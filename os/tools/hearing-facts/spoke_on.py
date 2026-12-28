"""The judge says at a pause that another has spoken on after whoever called (`call/pause`, `others_follow`). Can a model say then
which words were the caller's? The lines are those of a list's recording, laid against what was played (`two_voices.py`).

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] [MOST=40] python3 -I spoke_on.py [--said FILE]... RUN...

Each line once with today's question (`caller_words.md`, told that the voices aren't known) and once with `spoke_on.md`, which is told
the one fact that is known: somebody has spoken on. One call after the other, answers limited, the first may take 60 s, each other 20; two
in a row without an answer, or a refusal, end it. It prints numbers and no word, unless WORDS=1 (they stay on the Mac they are on).
**right:** the caller's words are whole, and at least the first of another's behind them is gone. **loses:** one of the caller's is gone.
**The bar for building it:** of the lines with another's words behind, `spoke_on.md` is right in at least 6 of 10, and loses in at most 1 of
20 of all. Under it, nobody is asked more often than now."""
import collections, importlib.util, json, os, re, signal, sys, urllib.error, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("two_voices", os.path.join(HERE, "two_voices.py")); two = importlib.util.module_from_spec(spec); spec.loader.exec_module(two)
TODAY = open(os.path.join(HERE, "../../crates/mind/src/caller_words.md"), encoding="utf-8").read().strip()
NEW = open(os.path.join(HERE, "spoke_on.md"), encoding="utf-8").read().strip()
USED = collections.Counter()
class Late(Exception): pass
def late(*_): raise Late

def ask(system, told):
    body = {"model": os.environ["MODEL"], "max_tokens": 300, "temperature": 0, **json.loads(os.environ.get("THINKS", "{}")),
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": told}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "spoke-on-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    signal.signal(signal.SIGALRM, late); signal.alarm(20 if USED["calls"] else 60); USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply: reply = json.load(reply)
    finally: signal.alarm(0)
    for key, name in (("prompt_tokens", "in"), ("completion_tokens", "out")): USED[name] += (reply.get("usage") or {}).get(key) or 0
    said = reply["choices"][0]["message"].get("content") or ""
    return json.loads(said[said.index("{"):said.rindex("}") + 1])

def stands(copied, words):
    """Where the copied words stand, as `where_they_stand` in the mind has it: by letters and figures alone."""
    bare = lambda word: re.sub(r"[^\w]", "", word.lower())
    want = [w for w in map(bare, copied.split()) if w]; have = [(n, bare(w)) for n, w in enumerate(words) if bare(w)]
    for at in range(len(have) - len(want) + 1):
        if want and [w for _, w in have[at:at + len(want)]] == want: return have[at][0], have[at + len(want) - 1][0] + 1

def cases(args):
    given, runs, args = [], [], iter(args)
    for arg in args: given.append(next(args)) if arg == "--said" else runs.append(arg)
    for run in runs:
        own = [os.path.join(run, f) for f in two.OWN if os.path.exists(os.path.join(run, f))] if os.path.isdir(run) else []
        said = [list(t) for t in {tuple(two.bare(t)) for f in given + own for t in two.texts(f)} if len(t) >= 3]
        lines, called, follow = {}, set(), {}
        for t, b in two.rows(run):
            if t == "call/verdict" and (b.get("called") or {}).get("open"): called.add(b.get("line"))
            elif t == "hearing/line" and b.get("until_us") and b.get("words") and not b.get("since_name"): lines[b["line"], b["until_us"]] = b["words"]
            elif t == "call/pause" and b.get("others_follow"): follow.setdefault(b["line"], b["until_us"])
        for line, until in follow.items():
            words = lines.get((line, until), "").split(); plain = [two.bare(w) for w in words]
            at = [n for n, w in enumerate(plain) for _ in w]; laid = two.lay([w for some in plain for w in some], said) if words and said else None
            if line not in called or laid is None: USED["not placed"] += 1; continue
            a, z, _, behind = laid
            yield words, at[a], at[z - 1] + 1, bool(behind)

def main(args):
    n, lates = collections.defaultdict(collections.Counter), 0
    some = list(cases(args)); most = int(os.environ.get("MOST", "40"))
    # From all over the recordings, not the first ones alone.
    some = [some[int(k * len(some) / most)] for k in range(most)] if len(some) > most else some
    for words, a, z, behind in some:
        text = json.dumps(" ".join(words), ensure_ascii=False)
        ways = {"today": (TODAY, f"Your name sounded near word {a + 1} (counting from one), {json.dumps(words[a], ensure_ascii=False)}.\nCompared with the caller, the first voice is unknown and the latest voice is unknown.\nHeard: {text}"),
                "spoke on": (NEW, f"Heard: {text}")}
        for way, (system, told) in ways.items():
            key = way, "another's words behind" if behind else "the caller's alone, or before them"
            try: answer = ask(system, told)
            except urllib.error.HTTPError as error: print(f"\n**Ended: refused ({error.code}).**"); return report(n, len(some))
            except (Late, OSError, ValueError, KeyError, TypeError, IndexError) as error:
                n[key]["no answer"] += 1; lates += isinstance(error, (Late, OSError))
                if lates == 2: print("\n**Ended: two in a row had no answer.**"); return report(n, len(some))
                continue
            lates = 0
            theirs = answer.get("theirs") if isinstance(answer, dict) else None
            at = stands(theirs, words) if isinstance(theirs, str) else None
            if way == "today" and answer.get("finished") is not True or at and at[1] == len(words) and at[0] <= a: what = "left whole"
            elif at is None: what = "no answer"
            elif at[0] > a or at[1] < z: what = "loses"
            else: what = "right" if at[1] == z or behind and at[1] < len(words) else "left whole"
            n[key][what] += 1
            if os.environ.get("WORDS"): print(json.dumps({"way": way, "of": key[1], "is": what, "words": " ".join(words), "theirs": theirs, "wanted": " ".join(words[a:z])}, ensure_ascii=False), flush=True)
    report(n, len(some))

def report(n, some):
    print(f"\n{some} lines played, {USED['not placed']} more not placed at a played text.\n\n| | | asked | right | loses the caller's | left whole | no answer it can read |\n|---|---|---:|---:|---:|---:|---:|")
    for (way, kind), c in sorted(n.items(), key=lambda one: one[0][::-1]): print(f"| {kind} | {way} | {sum(c.values())} | " + " | ".join(str(c[k]) for k in ("right", "loses", "left whole", "no answer")) + " |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")

if __name__ == "__main__": main(sys.argv[1:])
