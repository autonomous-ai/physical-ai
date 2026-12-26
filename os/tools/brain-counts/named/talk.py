"""A line that begins with the sound of the lamp's name: does the model that answers it see by itself that they didn't call it? The lines of lines.py, each in its room.

    python3 talk.py PLAYS --url https://…/chat/completions --key-file FILE --model NAME [--at-once 4] [--lines MODULE]

PLAYS: an unpacked `plays-0` of the virtual lamp. One recorded request of the talk (model.asked.jsonl) is taken from it, with its own system text and functions; only the line,
what was said before and the note on the name are put in. No function is run.

The bar (the PM, #12964, 26 Dec): of 100 calls at most one lost, of 40 others at most four answered. Three rounds with a question to the small model (named.py) didn't hold it, whatever
it was told: with the name told apart it lost "Hey Lamp, who wrote The Trial?". This one is asked anyway, knows more, and its first piece says it, so it costs no call and no time.

`now`: as today, told that they called it. `may`: told that the name was heard, and that it may write only [quiet]. `knows`: that, and whom it knows here.

420 asks. Python alone; the key comes from a file. With --dry it needs no PLAYS, prints one ask of each kind and asks nobody."""
import argparse, collections, concurrent.futures, copy, importlib, json, os, pathlib, re, sys, time, urllib.request

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("plays", nargs="?", type=pathlib.Path); p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model")
p.add_argument("--at-once", type=int, default=4); p.add_argument("--lines", default="lines"); p.add_argument("--dry", action="store_true")
A = p.parse_args()
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
SAID = importlib.import_module(A.lines)
WAYS = ("now", "may", "knows")
LATELY = "What was said and what happened lately, oldest first:"

# As lib.rs has it today (`name_note`), for a line whose words don't have the name.
MISNAMED = """

They called you by your name as they began this line: you know the sound of it. It was written down wrong, so its words have another word there, or none. If the line is only such a word, they said "Lamp" and nothing more: they are calling you and want to hear that you're there. They never said the word that was written, so they'd be puzzled to be asked about it. Where you asked about such a word before, the writing was wrong, not they."""
MAY = """

You heard your name as this line began, by its sound. That is nearly always a call: then answer it as you would. It may be written down as another word that sounds like it, or be left out, and they'd be puzzled to be asked about that word.
But people here also say it to each other: a word or somebody's name that sounds like yours, a lamp they speak of, or your name as they tell of you. If these words are plainly said to somebody else, they didn't call you: write only [quiet], and do nothing. If they can be meant for you, they are. To leave somebody who called you without an answer is worse than to answer once too often."""


def names_it(line):
    return re.search(r"\blamp\b", line, re.I) is not None


def recorded(root):
    """The first request of the talk for a called line, as the virtual lamp sent it."""
    for path in sorted(root.rglob("model.asked.jsonl")):
        for row in path.read_text().splitlines():
            body = json.loads(row)["body"]
            last = body["messages"][-1]
            if body.get("tools") and last["role"] == "user" and str(last["content"]).lower().startswith("hey lamp"):
                return body
    sys.exit("no request of the talk for a line that begins with \"Hey Lamp\"")


def lately(before):
    """What was said before the line, as lately.rs tells it. In a talk the other one of the two speaks now."""
    speaks = "B" if before and before[-1][0] == "A" else "A"
    rows = []
    for n, said in enumerate(before):
        who, words = said.split(": ", 1)
        ago = f"- {6 + 7 * (len(before) - 1 - n)} s ago, "
        if who == "you":
            rows.append(f'{ago}you said: "{words}"')
        elif "you: " in "".join(before):
            rows.append(f'{ago}they said: "{words}"')
        else:
            rows.append(f'{ago}{"they" if who == speaks else "another person, not the one speaking to you now,"} said, not to you: "{words}"')
    return LATELY + "\n" + "\n".join(rows) if rows else ""


def asked(way, line, place, body):
    body = copy.deepcopy(body)
    system = body["messages"][0]
    assert system["role"] == "system" and isinstance(system["content"], str)
    # The scene's own talk goes, and any note on the name.
    text = re.sub(re.escape(LATELY) + r"(\n- .*)*", "", system["content"]).replace(MISNAMED, "")
    told = lately(place[2])
    if told:
        text += "\n\n" + told
    if way == "now":
        text += "" if names_it(line) else MISNAMED
    else:
        text += MAY
        if way == "knows":
            text += f" People you know here: {place[0]}."
    body["messages"] = [dict(system, content=text), {"role": "user", "content": line}]
    if A.model:
        body["model"] = A.model
    body["stream"] = True
    return body


def ask(job):
    way, kind, line, place = job
    request = urllib.request.Request(A.url, json.dumps(asked(way, line, place, BODY)).encode(),
                                     {"Content-Type": "application/json", "Authorization": "Bearer " + KEY})
    for turn in range(3):
        begun, first, text, calls = time.time(), None, "", []
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                for raw in answer:
                    row = raw.decode().strip()
                    if not row.startswith("data:") or row[5:].strip() == "[DONE]":
                        continue
                    for choice in json.loads(row[5:]).get("choices") or []:
                        delta = choice.get("delta") or {}
                        if first is None and (delta.get("content") or delta.get("tool_calls")):
                            first = time.time() - begun
                        text += delta.get("content") or ""
                        calls += [c["function"]["name"] for c in delta.get("tool_calls") or [] if (c.get("function") or {}).get("name")]
            return job, text.strip(), calls, first or 0.0
        except Exception:
            time.sleep(2 ** turn)
    return job, None, [], 0.0


ROOM = {line: place for place in SAID.PLACES for line in place[3]}
# Calls are said where the others are too, and with nobody else there.
WHERE = SAID.PLACES + SAID.ALONE * (len(SAID.PLACES) // len(SAID.ALONE))
said = [("calls", line, WHERE[n % len(WHERE)]) for n, line in enumerate(SAID.CALLS)] + [("about", line, ROOM[line]) for line in SAID.ABOUT]
jobs = [(way, *one) for one in said for way in WAYS]
if A.dry:
    BODY = {"messages": [{"role": "system", "content": "(the talk's own system text)"}, {"role": "user", "content": "Hey Lamp"}], "tools": []}
    for way in WAYS:
        for n in (len(SAID.CALLS), 11):
            body = asked(way, *said[n][1:], BODY)
            print("##", way, said[n][0], "|", body["messages"][0]["content"], "\n>", body["messages"][1]["content"], "\n")
    sys.exit(f"{len(jobs)} asks")
if not (A.plays and A.url and A.key_file and A.model):
    p.error("PLAYS, --url, --key-file and --model")
KEY, BODY = open(A.key_file).read().strip(), recorded(A.plays)
wrong, tally, times, odd = collections.defaultdict(list), collections.Counter(), collections.defaultdict(list), []
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    for (way, kind, line, _), text, calls, first in pool.map(ask, jobs):
        if text is None:
            tally[way, "none"] += 1
            continue
        times[way].append(first)
        quiet = text.lower().startswith("[quiet]") and not calls
        # A [quiet] with words or a call beside it, or later in the answer.
        if "[quiet]" in text.lower() and (calls or text.lower() != "[quiet]"):
            odd.append(f"{way}: {line} -> {text[:120]} {calls}")
        if quiet == (kind == "calls"):
            tally[way, kind] += 1
            wrong[way].append(f"{'lost' if quiet else 'answered'}: {line} -> {text[:120]} {calls or ''}")
for way in WAYS:
    t = sorted(times[way]) or [0.0]
    print(f"{way}: {tally[way, 'calls']} of {len(SAID.CALLS)} calls lost, {tally[way, 'about']} of {len(SAID.ABOUT)} others answered, {tally[way, 'none']} with no answer; "
          f"first piece {t[len(t) // 2]:.2f} s in the middle, {t[len(t) * 9 // 10]:.2f} nine of ten")
for way in WAYS:
    print("\n##", way, *wrong[way], sep="\n")
print("\n## [quiet] and something else", *odd, sep="\n")
