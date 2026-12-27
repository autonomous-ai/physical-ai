"""loudness.py RUN... : how loud a played line must be over the room to be noticed, read right and taken as said to the lamp, by voice.

RUN: a folder of a list played to the lamp, with cases.jsonl (`said`: from, to, words, voice) and bus.jsonl (.gz too).
Prints counts, and with --tsv one row for each line: numbers and the voice's name, no word that was said.
Loudness is the ears' own, `over_room_db` on `hearing/line`. A line said while the lamp's own voice sounded is counted apart: there
the canceller has its part in it. Give it lists of lines meant for the lamp alone: whom a line was for isn't in these files."""
import bisect, gzip, json, os, re, sys

NUMBERS = dict(zip("one two three four five six seven eight nine ten twelve fifteen twenty thirty forty fifty".split(),
                   "1 2 3 4 5 6 7 8 9 10 12 15 20 30 40 50".split()), colour="color", favourite="favorite", okay="ok")
SAME = (("%", " percent"), ("what's", "what is"), ("it's", "it is"), ("that's", "that is"), ("i'll", "i will"), ("i'm", "i am"), ("'", ""))
BANDS = ((-99, 4), (4, 6), (6, 8), (8, 10), (10, 12), (12, 14), (14, 17), (17, 99))


def opened(path):
    return gzip.open(path + ".gz", "rt", errors="replace") if os.path.exists(path + ".gz") else open(path, errors="replace")


def words(said):
    said = re.sub("[’`]", "'", (said or "").lower())
    for one, other in SAME:
        said = said.replace(one, other)
    return [NUMBERS.get(word, word) for word in re.findall("[a-z0-9]+", said)]


def wrong(said, read):
    row = list(range(len(read) + 1))
    for i, one in enumerate(said, 1):
        before, row[0] = row[0], i
        for j, other in enumerate(read, 1):
            before, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, before + (one != other))
    return row[-1]


def lines_of(run):
    lines, taken, played = {}, {}, []
    for text in opened(run + "/bus.jsonl"):
        head = text[:90]
        if not any(topic in head for topic in ('"hearing/line"', '"call/verdict"', '"speaker/played"')):
            continue
        event = json.loads(text)
        body, at = event.get("b") or {}, event["at"]
        if '"speaker/played"' in head:
            if (body.get("to") or 0) > (body.get("from") or 0):
                played.append(at)
        elif '"call/verdict"' in head:
            if body.get("settled"):
                called = body.get("called")
                taken[body.get("line")] = bool(called.get("open") if isinstance(called, dict) else called)
        else:
            line = lines.setdefault(body["line"], {"at": at, "words": None, "db": None, "final": False})
            if body.get("final") or not line["final"]:
                line["words"] = body.get("words") or (None if body.get("final") else line["words"])
                line["final"] |= bool(body.get("final"))
                db = (body.get("sound") or {}).get("over_room_db")
                line["db"] = line["db"] if db is None else db
    played.sort()
    order, used = sorted(lines, key=lambda line: lines[line]["at"]), set()
    for case in (json.loads(text) for text in opened(run + "/cases.jsonl") if text.strip()):
        for said in case.get("said") or []:
            start, end = said["from"], said["to"]
            at = bisect.bisect_left(played, start - 300)
            over = at < len(played) and played[at] <= end
            fits = [line for line in order if line not in used and start - 500 <= lines[line]["at"] <= end + 1_500]
            line = min(fits, key=lambda line: abs(lines[line]["at"] - start)) if fits else None
            used.add(line)
            heard = lines.get(line) or {"words": None, "db": None}
            said_words = words(said["words"])
            yield {"run": os.path.basename(run.rstrip("/")), "voice": said.get("voice") or case.get("voice") or "?", "over_its_voice": int(over),
                   "noticed": int(line is not None), "db": heard["db"], "words": len(said_words),
                   "wrong": wrong(said_words, words(heard["words"])), "taken": int(taken.get(line, False))}


def row(name, some):
    n, seen = len(some), [one for one in some if one["noticed"]]
    if n:
        said = sum(one["words"] for one in some)
        print(f"| {name} | {n} | {len(seen)} | {sum(one['wrong'] == 0 for one in some)} | {100 * sum(min(one['wrong'], one['words']) for one in some) / max(1, said):.0f} % | {sum(one['taken'] for one in some)} |")


def main(args):
    rows = [one for run in args if run != "--tsv" for one in lines_of(run)]
    if "--tsv" in args:
        print("\t".join(rows[0]) if rows else "")
        for one in rows:
            print("\t".join("" if value is None else str(value) for value in one.values()))
        return
    for title, over in (("The lamp silent", 0), ("Over its own voice", 1)):
        some = [one for one in rows if one["over_its_voice"] == over]
        print(f"\n**{title}: {len(some)} lines**\n\n| over the room, dB | lines | noticed | every word right | words wrong | taken as said to it |\n|---|---:|---:|---:|---:|---:|")
        for low, high in BANDS:
            row(f"{low} to {high}", [one for one in some if one["db"] is not None and low <= one["db"] < high])
        row("noticed, no loudness told", [one for one in some if one["noticed"] and one["db"] is None])
        row("not noticed as a line of its own", [one for one in some if not one["noticed"]])
        for voice in sorted({one["voice"] for one in some}):
            for low, high in ((-99, 8), (8, 12), (12, 99)):
                row(f"{voice}, {low} to {high}", [one for one in some if one["voice"] == voice and one["db"] is not None and low <= one["db"] < high])


if __name__ == "__main__":
    sys.exit(__doc__) if len(sys.argv) < 2 else main(sys.argv[1:])
