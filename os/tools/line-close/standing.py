"""standing.py RUN... : how long a line stood open after its last word had come, and what ended it.

RUN: a folder with a list's bus.jsonl (.gz too). Counts and times only, no word that was said.
A line stands from the first pause after which its words stayed as they were (small sounds begin a new pause and bring no word) until
`hearing/turn` says it is over. What ended it, by the code (pai-hear's turn.rs and ear.rs, pai-mind's call.rs), from the last thing
`call/pause` said of the line's last pause:
  the judge       "yes", they have finished
  no word         the pause was read and has no word (`words` false on `hearing/turn`): the judge isn't asked, the sound decides
  nobody's        "not known" after a "no": the judge took back that it waits for them, the sound decides
  the sound       "not known" at once, or nothing was said of that pause
  still asked     it was being asked and no answer came in time
  beside a call   a voice that went on beside somebody who called: its pauses aren't told, so how long it stood isn't known
  something else  it was speaking as it ended, or the last word was "no": cut by another voice, two minutes, shut"""
import collections, json, os, re, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from closing import opened

LONG_MS = 4_000
TOPICS = ('"hearing/turn"', '"hearing/line"', '"call/pause"', '"call/verdict"')
plain = lambda text: re.sub(r"[^\w ]", "", (text or "").lower()).split()


def lines_of(run):
    lines = {}
    for text in opened(run + "/bus.jsonl"):
        topic = next((topic for topic in TOPICS if topic in text[:90]), None)
        if topic is None:
            continue
        event = json.loads(text)
        body, at = event.get("b") or {}, event["at"]
        if not body.get("line"):
            continue
        line = lines.setdefault(body["line"], {"began": None, "state": None, "since": None, "pauses": [], "read": {}, "said": collections.defaultdict(list),
                                               "ended": None, "final": None, "called": False, "wordless": set()})
        if topic == '"hearing/turn"' and line["ended"] is None:
            line["began"] = line["began"] or at
            state, since = body.get("state"), body.get("since_us")
            if state == "ended":
                line["ended"] = at
                continue
            if state == "pausing":
                if not line["pauses"] or line["pauses"][-1][1] != since:
                    line["pauses"].append((at, since))
                if body.get("words") is False:
                    line["wordless"].add(since)
            line["state"], line["since"] = state, since
        elif topic == '"hearing/line"':
            if body.get("final"):
                line["final"] = plain(body.get("words"))
            elif body.get("until_us"):
                # The room's reader and the better one may both have read it: the fuller one counts.
                line["read"][body["until_us"]] = max(line["read"].get(body["until_us"], []), plain(body.get("words")), key=len)
        elif topic == '"call/pause"' and line["ended"] is None:
            line["said"][body.get("until_us")].append(body.get("finished"))
        elif topic == '"call/verdict"' and body.get("settled"):
            line["called"] = bool((body.get("called") or {}).get("open"))
    return [line for line in lines.values() if line["began"] and line["ended"]]


def stood(line):
    """How long it stood, and how many small sounds came in it, without a word."""
    if line["state"] != "pausing" or not line["pauses"]:
        return 0, 0
    first = len(line["pauses"]) - 1
    last = line["read"].get(line["pauses"][first][1])
    while first and (last is not None or line["pauses"][first][1] in line["wordless"]):
        before = line["read"].get(line["pauses"][first - 1][1])
        if before is None or last is not None and len(last) > len(before):
            break
        first, last = first - 1, before
    return line["ended"] - line["pauses"][first][0], len(line["pauses"]) - 1 - first


def what_ended(line):
    if line["state"] == "goes_on":
        return "beside a call"
    if line["state"] != "pausing":
        return "something else"
    since = line["since"]
    said = line["said"].get(since, [])
    last = said[-1] if said else None
    if last == "yes":
        return "the judge"
    if last == "asked":
        return "still asked"
    if last == "no":
        return "something else"
    if since in line["wordless"]:
        return "no word"
    return "nobody's" if "no" in said else "the sound"


def main(runs):
    rows = []
    for run in runs:
        for line in lines_of(run):
            ms, sounds = stood(line)
            noes = sum(said.count("no") for said in line["said"].values())
            rows.append((os.path.basename(run.rstrip("/")), line["ended"] - line["began"], ms, sounds, noes, what_ended(line), line))
    if not rows:
        sys.exit("no line that began and ended in there")
    print("| what ended it | lines | called | stood, ms: middle | nine in ten | longest | over 4 s |\n|---|---:|---:|---:|---:|---:|---:|")
    for name in ("the judge", "no word", "nobody's", "the sound", "still asked", "beside a call", "something else", "all"):
        of = [row for row in rows if name in (row[5], "all")]
        if of:
            waits = sorted(row[2] for row in of)
            print(f"| {name} | {len(of)} | {sum(row[6]['called'] for row in of)} | {statistics.median(waits):.0f} | {waits[min(len(waits) - 1, int(len(waits) * 0.9))]:.0f} | {waits[-1]:.0f} | {sum(ms > LONG_MS for ms in waits)} |")
    print(f"\nOpen longer than 4 s in all, somebody talking counted in: {sum(row[1] > LONG_MS for row in rows)} of {len(rows)}.")
    late = sorted((row for row in rows if row[2] > LONG_MS), key=lambda row: -row[2])
    print("\nEach that stood over 4 s:\n\n| run | began, s | open, s | stood, s | small sounds in it | \"no\" said | ended by | called | words at its last pause | in its final reading |\n|---|---:|---:|---:|---:|---:|---|---|---:|---:|")
    for run, whole, ms, sounds, noes, ended, line in late:
        words = line["read"].get(line["since"])
        final = "?" if line["final"] is None else len(line["final"])
        print(f"| {run} | {line['began'] / 1000:.0f} | {whole / 1000:.1f} | {ms / 1000:.1f} | {sounds} | {noes} | {ended} | {'yes' if line['called'] else 'no'} | {'?' if words is None else len(words)} | {final} |")


if __name__ == "__main__":
    sys.exit(__doc__) if len(sys.argv) < 2 else main(sys.argv[1:])
