"""unread.py RUN... : lines in which the ears heard a person and no reader found a word, and what became of them.

RUN: a folder with a list's bus.jsonl (.gz too), or the file itself. Counts and times only, no word that was said.
A line is taken once it is over, as its last `hearing/line` has it:
  taken back   the first reader wrote words, the better one read the whole line and found none (`again: none`)
  no word      no reader wrote any, and speech to text didn't fail
Whether a person spoke is what the ears said of the sound (`person_sure`, contract 0.306), as pai-mind weighs it: likelier than not.
For whom: `call/verdict`, the last settled one."""
import collections, json, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from closing import opened


def lines_of(path):
    lines, verdicts = {}, {}
    for text in opened(path):
        head = text[:90]
        if '"hearing/line"' not in head and '"call/verdict"' not in head:
            continue
        body = json.loads(text).get("b") or {}
        if not body.get("line"):
            continue
        if '"call/verdict"' in head:
            if body.get("settled"):
                verdicts[body["line"]] = body.get("called") or {}
        elif body.get("final"):
            lines[body["line"]] = {**lines.get(body["line"], {}), **body, "words": body.get("words"), "again": body.get("again")}
    return [(line, verdicts.get(name, {})) for name, line in lines.items()]


def kind(line):
    if line.get("words_unknown"):
        return "the reader failed"
    if line["again"] == "none":
        return "taken back"
    return None if line["words"] else "no word"


def person(line):
    sure = line.get("person_sure")
    return "not said" if sure is None else "a person" if sure > 50 else "a noise"


def called(verdict):
    return verdict.get("why") or "called" if verdict.get("open") else "not for it"


def near(lines):
    """Were they as near as whoever could be read? By length and loudness, held against the day's lines with words."""
    sounds = lambda of: [(sound["for_ms"], sound["over_room_db"]) for sound in of if sound.get("for_ms") is not None and sound.get("over_room_db") is not None]
    people = lambda what: [line.get("sound") or {} for line, _ in lines if kind(line) == what and person(line) == "a person"]
    read, unread = sounds(people(None)), sounds(people("no word") + people("taken back"))
    if not read or not unread:
        return
    long, loud = statistics.median(ms for ms, _ in read), statistics.median(db for _, db in read)
    print(f"\nA person by the ears, against the middle line with words ({long / 1000:.1f} s, {loud:.0f} dB over the room):\n\n| | lines | as long | as loud | both | neither |\n|---|---:|---:|---:|---:|---:|")
    for name, of in (("with words", read), ("without", unread)):
        share = lambda fits: f"{100 * sum(fits(ms, db) for ms, db in of) / len(of):.0f}%"
        print(f"| {name} | {len(of)} | {share(lambda ms, db: ms >= long)} | {share(lambda ms, db: db >= loud)} | {share(lambda ms, db: ms >= long and db >= loud)} | {share(lambda ms, db: ms < long and db < loud)} |")
    by = collections.Counter((line.get("sound") or {}).get("heard_by") or "?" for line, _ in lines if kind(line) in ("no word", "taken back") and person(line) == "a person")
    print("\nRead without a word by: " + ", ".join(f"{name} {count}" for name, count in by.most_common()))


def main(runs):
    lines = [one for run in runs for one in lines_of(run if os.path.isfile(run) else run + "/bus.jsonl")]
    if not lines:
        sys.exit("no line that was over in there")
    print(f"{len(lines)} lines were over; {sum(kind(line) is None for line, _ in lines)} of them have words.\n")
    print("| what | by the ears | lines | speech in it, s: middle | longest | how sure of a person: middle | for whom |\n|---|---|---:|---:|---:|---:|---|")
    for what in ("taken back", "no word", "the reader failed"):
        for who in ("a person", "a noise", "not said"):
            of = [(line, verdict) for line, verdict in lines if kind(line) == what and person(line) == who]
            if not of:
                continue
            spoke = [((line.get("sound") or {}).get("for_ms") or 0) / 1000 for line, _ in of]
            sure = [line["person_sure"] for line, _ in of if line.get("person_sure") is not None]
            whom = collections.Counter(called(verdict) for _, verdict in of).most_common()
            print(f"| {what} | {who} | {len(of)} | {statistics.median(spoke):.1f} | {max(spoke):.1f} | {statistics.median(sure) if sure else '-'} | {', '.join(f'{name} {count}' for name, count in whom)} |")
    near(lines)
    print("\nEach that a person spoke in by the ears, and that was for the lamp:\n\n| line | what | speech in it, s | sure | why |\n|---|---|---:|---:|---|")
    for line, verdict in lines:
        if kind(line) and person(line) == "a person" and verdict.get("open"):
            print(f"| …{line['line'][-6:]} | {kind(line)} | {((line.get('sound') or {}).get('for_ms') or 0) / 1000:.1f} | {line['person_sure']} | {verdict.get('why')} |")


if __name__ == "__main__":
    sys.exit(__doc__) if len(sys.argv) < 2 else main(sys.argv[1:])
