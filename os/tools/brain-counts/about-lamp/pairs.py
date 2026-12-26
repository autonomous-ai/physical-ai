"""Two people talk to each other right after somebody talked with the lamp: 11 of 12 times it broke in (the PM, #12992 c8091350045, 26 Dec). What doesn't the judge know?

    python3 pairs.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4] [--lines MODULE]

`unnamed`: as on `3f617bdbc9`, whoever nobody saw is "somebody". `today`: as on 26 Dec's evening build, the voices told apart as "voice A", "voice B". Beside those, by what `happened` has:
`called`: whom the lamp was talking with, at each of its own answers ("Voice A had called you."); it held, a little, for two who speak of a lamp (about.py).
`new`: of the line, whether this voice has spoken to the lamp in what is told, or only to others, or not at all. `both`.

The 50 lines of ten pairs, each after one of five talks with the lamp: by a third person, or by one of the two. The lamp has kept out of the pair's talk so far. And 20 lines meant for it at that moment,
ten by whoever had called it and ten by another. In view: nobody, or both. 1200 asks. Python alone; the key comes from a file. With --dry it prints one ask of each kind and asks nobody."""
import argparse, collections, concurrent.futures, importlib, json, os, re, sys, time, urllib.request

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b")
p.add_argument("--at-once", type=int, default=4); p.add_argument("--lines", default="pairs_said"); p.add_argument("--dry", action="store_true")
A = p.parse_args()
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
SAID = importlib.import_module(A.lines)
QUESTION = open(os.path.join(HERE, "../../../crates/mind/src/for_me.md")).read().rstrip()
for as_ever, now in (("Somebody in the room just said something. Decide who it was said to.",
                      "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
                     ("Answer with one word: lamp, person, phone, self, pet or radio.",
                      "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")):
    assert QUESTION.count(as_ever) == 1, as_ever
    QUESTION = QUESTION.replace(as_ever, now)
WAYS = ("unnamed", "today", "called", "new", "both")
VIEW = {0: "In view: nobody.", 2: "In view: two people."}


def took(words):
    return 0.4 + len(words.split()) / 2.6


def told(way, rows, view):
    """`rows`: (who, words, to the lamp), the line itself last. "you" is the lamp. The letters go by who is told first, as for_me.rs gives them."""
    at, timed = 0.0, []
    for n, (who, words, _) in enumerate(rows):
        at += took(words) + (0 if n == 0 else 1.4 if who == "you" else 4.0 if n == len(rows) - 1 or rows[n - 1][0] == "you" else 0.8)
        timed.append(at)
    letters = {}
    def name(who):
        if who == "you":
            return "you"
        if way == "unnamed":
            return "somebody"
        return f"voice {letters.setdefault(who, 'ABCDEF'[len(letters)])}"
    def begin(who):
        return name(who)[0].upper() + name(who)[1:]
    text, caller = f"{VIEW[view]}\nSaid before, oldest first:\n", None
    for (who, words, to_it), when in list(zip(rows, timed))[:-1]:
        note = ""
        if to_it and who != "you":
            caller = who
        if who == "you" and way in ("called", "both"):
            note = f" ({begin(caller)} had called you.)"
        text += f'- {round(timed[-1] - when)} s ago, {name(who)} said: "{words}"{note}\n'
    who, words, _ = rows[-1]
    before = [row for row in rows[:-1] if row[0] == who]
    text += f'Just now, {name(who)} said: "{words}"\n'
    if way in ("new", "both"):
        if any(to_it for _, _, to_it in before):
            text += f"{begin(who)} was talking with you before.\n"
        elif before:
            text += f"{begin(who)} has not spoken to you, only to others. You were talking with {name(caller)}.\n"
        else:
            text += f"{begin(who)} has said nothing before this. You were talking with {name(caller)}.\n"
    return text + "By the sound alone you are 97 of 100 sure that a person spoke just now."


jobs = []
for way in WAYS:
    for n, pair in enumerate(SAID.PAIRS):
        for kind, caller in (("a third had called", "C"), ("one of them had", "A")):
            talk = [row for asked, answer in SAID.TALKS[n % len(SAID.TALKS)] for row in ((caller, asked, True), ("you", answer, False))]
            for line in range(5):
                rows = talk + [("AB"[at % 2], words, False) for at, words in enumerate(pair[:line + 1])]
                jobs += [(way, kind, f"{n + 1}.{line + 1} {pair[line]}", told(way, rows, view)) for view in VIEW]
    for talk, same, words in SAID.MEANT:
        rows = [row for asked, answer in SAID.TALKS[talk] for row in (("A", asked, True), ("you", answer, False))] + [("A" if same else "B", words, True)]
        jobs += [(way, "meant, by the same" if same else "meant, by another", words, told(way, rows, view)) for view in VIEW]
if A.dry:
    for way in WAYS:
        for kind, line in (("a third had called", "2.1"), ("one of them had", "2.2"), ("meant, by another", "What about in Rome")):
            print("##", way, "|", kind, "|", next(job[3] for job in jobs if job[:2] == (way, kind) and job[2].startswith(line)), "\n")
    sys.exit(f"{len(jobs)} asks")
if not (A.url and A.key_file):
    p.error("--url and --key-file")
KEY = open(A.key_file).read().strip()


def ask(job):
    body = {"model": A.model, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": job[3]}], "temperature": 0, "max_tokens": 8,
            "chat_template_kwargs": {"enable_thinking": False}}
    request = urllib.request.Request(A.url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + KEY})
    for turn in range(3):
        try:
            answer = json.load(urllib.request.urlopen(request, timeout=30))["choices"][0]["message"]["content"] or ""
            return job, (re.findall(r"[a-z]+", answer.lower()) or ["no answer"])[0]
        except Exception:
            time.sleep(2 ** turn)
    return job, "no answer"


wrong, asked, lines, first = collections.Counter(), collections.Counter(), collections.defaultdict(collections.Counter), collections.Counter()
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    for (way, kind, line, _), word in pool.map(ask, jobs):
        if word == "no answer":
            asked[way, "none"] += 1
            continue
        asked[way, kind] += 1
        if (word == "lamp") != kind.startswith("meant"):
            wrong[way, kind] += 1
            lines[way][f"{kind}: {line}"] += 1
            first[way] += not kind.startswith("meant") and line.split()[0].endswith(".1")
KINDS = ("a third had called", "one of them had", "meant, by the same", "meant, by another")
print("| way | taken for the lamp: a third had called | one of the two had | of these the pair's first line | lost: meant, by the same | meant, by another | no answer |\n|---|" + "---:|" * 6)
for way in WAYS:
    cell = [f"{wrong[way, kind]} of {asked[way, kind]}" for kind in KINDS]
    print(f"| {way} | {cell[0]} | {cell[1]} | {first[way]} of {4 * len(SAID.PAIRS)} | {cell[2]} | {cell[3]} | {asked[way, 'none']} |")
for way in WAYS:
    print("\n##", way, *(f"{n} x {line}" for line, n in lines[way].most_common()), sep="\n")
