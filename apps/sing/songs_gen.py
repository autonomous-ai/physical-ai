"""Write public-domain song scores for skills/sing/songs from a compact form.
A line is 'word:pitch:beats ...'; a word of several syllables is written
syl-la-ble, one syllable per note, and becomes the same word with continue."""
import json, sys
from pathlib import Path

SONGS = {
 "twinkle-twinkle": ("Twinkle, Twinkle, Little Star", 100, [
  "twin-kle:C4,C4:1,1 twin-kle:G4,G4:1,1 lit-tle:A4,A4:1,1 star:G4:2",
  "how:F4:1 I:F4:1 won-der:E4,E4:1,1 what:D4:1 you:D4:1 are:C4:2",
  "up:G4:1 a-bove:G4,F4:1,1 the:F4:1 world:E4:1 so:E4:1 high:D4:2",
  "like:G4:1 a:G4:1 dia-mond:F4,F4:1,1 in:E4:1 the:E4:1 sky:D4:2",
  "twin-kle:C4,C4:1,1 twin-kle:G4,G4:1,1 lit-tle:A4,A4:1,1 star:G4:2",
  "how:F4:1 I:F4:1 won-der:E4,E4:1,1 what:D4:1 you:D4:1 are:C4:2"]),
 "row-your-boat": ("Row, Row, Row Your Boat", 100, [
  "row:C4:1.5 row:C4:1.5 row:C4:1 your:D4:0.5 boat:E4:1.5",
  "gent-ly:E4,D4:1,0.5 down:E4:1 the:F4:0.5 stream:G4:3",
  "mer-ri-ly:C5,C5,C5:0.5,0.5,0.5 mer-ri-ly:G4,G4,G4:0.5,0.5,0.5 mer-ri-ly:E4,E4,E4:0.5,0.5,0.5 mer-ri-ly:C4,C4,C4:0.5,0.5,0.5",
  "life:G4:1 is:F4:0.5 but:E4:1 a:D4:0.5 dream:C4:3"]),
 "happy-birthday": ("Happy Birthday", 90, [
  "hap-py:G4,G4:0.75,0.25 birth-day:A4,G4:1,1 to:C5:1 you:B4:2",
  "hap-py:G4,G4:0.75,0.25 birth-day:A4,G4:1,1 to:D5:1 you:C5:2",
  "hap-py:G4,G4:0.75,0.25 birth-day:G5,E5:1,1 dear:C5:1 bud-dy:B4,A4:1,2",
  "hap-py:F5,F5:0.75,0.25 birth-day:E5,C5:1,1 to:D5:1 you:C5:2"]),
 "mary-had-a-little-lamb": ("Mary Had a Little Lamb", 110, [
  "ma-ry:E4,D4:1,1 had:C4:1 a:D4:1 lit-tle:E4,E4:1,1 lamb:E4:2",
  "lit-tle:D4,D4:1,1 lamb:D4:2 lit-tle:E4,G4:1,1 lamb:G4:2",
  "ma-ry:E4,D4:1,1 had:C4:1 a:D4:1 lit-tle:E4,E4:1,1 lamb:E4:1 its:E4:1",
  "fleece:D4:1 was:D4:1 white:E4:1 as:D4:1 snow:C4:4"]),
 "jingle-bells": ("Jingle Bells", 120, [
  "chorus|jin-gle:E4,E4:1,1 bells:E4:2 jin-gle:E4,E4:1,1 bells:E4:2 jin-gle:E4,G4:1,1 all:C4:1.5 the:D4:0.5 way:E4:4",
  "chorus|oh:F4:1 what:F4:1 fun:F4:1.5 it:F4:0.5 is:F4:1 to:E4:1 ride:E4:1 in:E4:0.5 a:E4:0.5 one:E4:1 horse:D4:1 o-pen:D4,E4:1,1 sleigh:D4:2 hey:G4:2",
  "chorus|jin-gle:E4,E4:1,1 bells:E4:2 jin-gle:E4,E4:1,1 bells:E4:2 jin-gle:E4,G4:1,1 all:C4:1.5 the:D4:0.5 way:E4:4",
  "chorus|oh:F4:1 what:F4:1 fun:F4:1.5 it:F4:0.5 is:F4:1 to:E4:1 ride:E4:1 in:E4:0.5 a:E4:0.5 one:G4:1 horse:G4:1 o-pen:F4,D4:1,1 sleigh:C4:4"]),
 "are-you-sleeping": ("Are You Sleeping", 100, [
  "are:C4:1 you:D4:1 sleep-ing:E4,C4:1,1 are:C4:1 you:D4:1 sleep-ing:E4,C4:1,1",
  "bro-ther:E4,F4:1,1 John:G4:2 bro-ther:E4,F4:1,1 John:G4:2",
  "morn-ing:G4,A4:0.5,0.5 bells:G4:0.5 are:F4:0.5 ring-ing:E4,C4:1,1 morn-ing:G4,A4:0.5,0.5 bells:G4:0.5 are:F4:0.5 ring-ing:E4,C4:1,1",
  "ding:C4:1 dang:G3:1 dong:C4:2 ding:C4:1 dang:G3:1 dong:C4:2"]),
}

ALSO = {
 "twinkle-twinkle": ["twinkle twinkle", "little star"],
 "row-your-boat": ["row row row", "row row row your boat"],
 "happy-birthday": ["happy birthday to you", "birthday song"],
 "mary-had-a-little-lamb": ["mary had a lamb", "little lamb"],
 "jingle-bells": ["jingle bell", "jingle all the way"],
 "are-you-sleeping": ["frere jacques", "brother john", "are you sleeping brother john"],
}

def line(spec):
    part = None
    if "|" in spec:
        part, spec = spec.split("|", 1)
    notes = []
    for tok in spec.split():
        word, pitches, beats = tok.split(":")
        pitches, beats = pitches.split(","), [float(b) for b in beats.split(",")]
        syl = word.split("-")
        assert len(syl) == len(pitches) == len(beats), tok
        whole = "".join(syl)
        for i, (p, b) in enumerate(zip(pitches, beats)):
            n = {"word": whole, "pitch": p, "beats": b}
            if i:
                n["continue"] = True
            notes.append(n)
    return {"part": part, "notes": notes} if part else {"notes": notes}

out = Path(sys.argv[1])
for name, (title, bpm, lines) in SONGS.items():
    score = {"title": title, "also": ALSO.get(name, []), "public_domain": True, "bpm": bpm, "lines": [line(l) for l in lines]}
    secs = [sum(n["beats"] for n in l["notes"]) * 60 / bpm for l in score["lines"]]
    assert all(0.5 <= s <= 30 for s in secs), (name, secs)
    (out / f"{name}.json").write_text(json.dumps(score, indent=1) + "\n")
    print(name, len(lines), "lines", round(sum(secs), 1), "s")
