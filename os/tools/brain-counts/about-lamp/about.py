"""Two people talk about a lamp: does the judge take their lines for lines to it, and what doesn't it know?

    python3 about.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4] [--lines MODULE]

What is known (hear-m2, #12964 c8086402195, 26 Dec): 16 of 56 wrong before the lamp has said a word, 26 once it has joined in; with the voices told apart 14 and 12. So its first wrong answer
makes the next ones. "Nobody called you by your name in it", told of the line, made it worse. The world has two facts more, and the judge is told neither:

`called`: whether they had called it for what it said before, or it had only taken their line for one to it (`happened`'s `called.why`).
`when`: how soon after the last words each line began (`since_us`), and what the lamp said into somebody's words. `both`. `today`: as it is.

Each of the 28 lines about a lamp: the lamp silent so far or joined in, nobody or two people in view, the voices told apart or not. Each of the 40 meant for the lamp in both views, the voices told apart.
1216 asks. Python alone; the key comes from a file. With --dry it prints one ask of each kind and asks nobody."""
import argparse, collections, concurrent.futures, importlib, json, os, re, sys, time, urllib.request

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b")
p.add_argument("--at-once", type=int, default=4); p.add_argument("--lines", default="said"); p.add_argument("--dry", action="store_true")
A = p.parse_args()
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
SAID = importlib.import_module(A.lines)
# The product's own question, with what for_me.rs (`OR_NOBODY`) says in it once the ears are sure of a person.
QUESTION = open(os.path.join(HERE, "../../../crates/mind/src/for_me.md")).read().rstrip()
for as_ever, now in (("Somebody in the room just said something. Decide who it was said to.",
                      "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
                     ("Answer with one word: lamp, person, phone, self, pet or radio.",
                      "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.")):
    assert QUESTION.count(as_ever) == 1, as_ever
    QUESTION = QUESTION.replace(as_ever, now)
WAYS = ("today", "called", "when", "both")
VIEW = {0: "In view: nobody.", 1: "In view: one person.", 2: "In view: two people."}
# How long after the last words another person begins, who answers them.
SOON = 0.5


def took(words):
    return 0.4 + len(words.split()) / 2.6


def told(way, rows, view, named):
    """`rows`: (voice, words, when it began and ended, and of the lamp's own whether they had called it), the line itself last; as for_me.rs tells them."""
    now = rows[-1][3]
    # What it is still saying isn't among those before (`Heard::saying`).
    saying = next((words for voice, words, _, ended, _ in rows if voice == "you" and ended > now), None)
    rows = [row for row in rows if row[3] <= now]
    text = f"{VIEW[view]}\nSaid before, oldest first:\n"
    who = lambda voice: "you" if voice == "you" else f"voice {voice}" if named else "somebody"
    for n, (voice, words, began, ended, called) in enumerate(rows):
        last, line = n == len(rows) - 1, ""
        if way in ("when", "both"):
            if voice == "you":
                into = [row for row in rows if row[0] != "you" and row[2] < began < row[3]]
                line = f", into the words of {who(into[0][0])}" if into else ""
            else:
                over = [row for row in rows if row[3] <= began]
                if over:
                    before = max(over, key=lambda row: row[3])
                    line = f", {began - before[3]:.1f} s after {who(before[0])} stopped"
                if any(row[0] == "you" and row[2] < began < row[3] for row in rows):
                    line += ", over your words"
        note = ""
        if way in ("called", "both") and voice == "you":
            note = " (They had called you.)" if called else " (Nobody had called you: you took what they said for words to you.)"
        words = words.replace('"', "'")
        if last:
            meanwhile = f', while you yourself were saying "{saying}"' if saying else ""
            text += f'Just now{meanwhile}, {who(voice)} said{line}: "{words}"'
        else:
            text += f'- {round(now - ended)} s ago, {who(voice)} said{line}: "{words}"{note}\n'
    if len(rows) == 1:
        text = text.replace("oldest first:\n", "oldest first:\n- nothing\n")
    return f"{text}\nBy the sound alone you are 97 of 100 sure that a person spoke just now."


def talk(name, upto, joined):
    """The talk up to the line `upto`. When it has joined in, the lamp has answered each line before, a second and a half after it, and by then the other one speaks."""
    rows, at = [], 0.0
    for n, (voice, words, says) in enumerate(SAID.TALKS[name][:upto + 1]):
        ended = at + took(words)
        rows.append((voice, words, at, ended, None))
        if joined and n < upto:
            rows.append(("you", says, ended + 1.5, ended + 1.5 + took(says), False))
        at = ended + SOON
    # As the world has them: each once it is over.
    return sorted(rows[:-1], key=lambda row: row[3]) + rows[-1:]


def meant(before, called, voice, words, gap):
    rows, at = [], 0.0
    for who, said in before:
        ended = at + took(said)
        rows.append((who, said, at, ended, called if who == "you" else None))
        at = ended + (1.5 if who != "you" else 0.0)
    if before:
        at = rows[-1][3] + gap
    return rows + [(voice, words, at, at + took(words), None)]


jobs = []
for way in WAYS:
    for name, lines in SAID.TALKS.items():
        for n, (_, words, _) in enumerate(lines):
            for joined in (False, True):
                for named in (False, True):
                    jobs += [(way, "about", (joined, named), f"{name} {n + 1}: {words}", told(way, talk(name, n, joined), view, named)) for view in (0, 2)]
    for one in SAID.MEANT:
        people = 2 if any(voice == "B" for voice, _ in (*one[0], one[2:4])) else 1
        jobs += [(way, "meant", None, one[3], told(way, meant(*one), view, True)) for view in (0, people)]
if A.dry:
    for way in WAYS:
        for pick in (("about", (True, True), "pm 4"), ("about", (True, False), "pm 4"), ("meant", None, "It doesn't talk"), ("meant", None, "And quail")):
            print("##", way, *pick, "|", next(job[4] for job in jobs if job[0] == way and job[1:3] == pick[:2] and job[3].startswith(pick[2])), "\n")
    sys.exit(f"{len(jobs)} asks")
if not (A.url and A.key_file):
    p.error("--url and --key-file")
KEY = open(A.key_file).read().strip()


def ask(job):
    body = {"model": A.model, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": job[4]}], "temperature": 0, "max_tokens": 8,
            "chat_template_kwargs": {"enable_thinking": False}}
    request = urllib.request.Request(A.url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + KEY})
    for turn in range(3):
        begun = time.time()
        try:
            answer = json.load(urllib.request.urlopen(request, timeout=30))["choices"][0]["message"]["content"] or ""
            return job, (re.findall(r"[a-z]+", answer.lower()) or ["no answer"])[0], time.time() - begun
        except Exception:
            time.sleep(2 ** turn)
    return job, "no answer", 0.0


tally, asked, times, wrong = collections.Counter(), collections.Counter(), collections.defaultdict(list), collections.defaultdict(collections.Counter)
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    for (way, kind, room, line, _), word, took_s in pool.map(ask, jobs):
        times[way].append(took_s)
        if word == "no answer":
            tally[way, "none"] += 1
            continue
        asked[way, kind, room] += 1
        if (word == "lamp") == (kind == "about"):
            tally[way, kind, room] += 1
            wrong[way][f"{kind}: {line}"] += 1
print("| way | silent, voices not told apart | silent, A and B | joined in, not told apart | joined in, A and B | all taken for the lamp | meant for the lamp, lost | no answer | middle |")
print("|---|" + "---:|" * 8)
for way in WAYS:
    rooms = [(False, False), (False, True), (True, False), (True, True)]
    cells = [f"{tally[way, 'about', room]} of {asked[way, 'about', room]}" for room in rooms]
    t = sorted(times[way])
    print(f"| {way} |", " | ".join(cells), f"| {sum(tally[way, 'about', room] for room in rooms)} of {sum(asked[way, 'about', room] for room in rooms)} "
          f"| {tally[way, 'meant', None]} of {asked[way, 'meant', None]} | {tally[way, 'none']} | {t[len(t) // 2]:.2f} s |")
for way in WAYS:
    print("\n##", way, *(f"{n} x {line}" for line, n in wrong[way].most_common()), sep="\n")
