#!/usr/bin/env python3
"""A desk's day: somebody comes, sits down, gets up, goes (`desk-…`), things are put on a table (`thing-…`), and films in which nothing happens. Cut by `../look-up/films.py`; here is only where each lies, its checksum and the part that plays.

    python3 films.py FOLDER [NAME ...]     NAME.mp4 for each, 25 pictures a second, without sound; needs `ffmpeg`. One source after the other, as the university's server refuses more at once: `desk` 870 MB, `thing` 0.3 GB
    python3 films.py --talks FOLDER        the films of `talks.jsonl`, NAME.mp4 and its sound beside it, NAME.wav: two people side by side who talk by turns, and others out of view; 180 MB
    python3 films.py --long FOLDER         the same for `long.jsonl`: four meetings by one close camera, up to twenty minutes each, uncut; 500 MB
    python3 films.py --arrivals FOLDER     those of `arrivals.jsonl`, `door-01` to `-15`, without sound: ninety seconds of an empty room (`door-02`: 57), then somebody comes. Two minutes each; 500 MB
    python3 films.py --test                needs the sheets beside it

`desk`: all of the AMI Meeting Corpus (https://groups.inf.ed.ac.uk/ami/corpus/), CC BY 4.0: volunteers who signed for being filmed, by a fixed camera low on the table and close or, in `desk-02`, `-08`, `-28`, `-34` and `-38`, one that sees the whole room.
`thing`: all of the Perception Test (https://github.com/google-deepmind/perception_test), CC BY 4.0: people who filmed this for it at home. Each lies in one archive of 28 GB, of which only its own bytes are fetched. Some lie on their side or upside down in the room, as they were filmed.
`IS1004d-…`: AMI again, from the side; the sound is the mix of all head microphones, and `left` and `right` are the letters that `talks_of_a_meeting.py` wants, by the corpus's own `meetings.xml`: whoever `Closeup1` shows sits left in this camera, `Closeup3` right. Their sheets, `talks/NAME.csv`, are written by that script.
`door-…`: AMI too, ten people who come in and sit down and five times somebody who doesn't. `seen_s` is the second at which the first bit of them is in the picture, `sits_s` at which they sit, `gone_s` at which they've gone, each to half a second. The empty part is that long because the lamp keeps somebody for a minute behind their last sight (`STAY_US`): shorter, and whoever sat in the film before has never gone.
The names tell nothing on purpose: whoever writes the second sheet mustn't know which are the quiet ones.
What none of them is: the lamp's own lens and light. `desk` is 352 points wide and from 2004 and 2005, so coarser than what the lamp sees; and hardly a thing is seen being put on the table, as the table lies below the picture."""
import bz2
import hashlib
import json
import pathlib
import subprocess
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "look-up"))
import films  # noqa: E402

films.HERE = HERE


def fetched(one, folder):
    """One film out of an archive by its own bytes, where the line says at which it begins; else the whole file, as the other films."""
    if "first_byte" not in one:
        return films.fetched(one, folder)
    kept = folder / one["sha256"]
    if not kept.exists():
        first = one["first_byte"]
        asked = urllib.request.Request(one["url"], headers={"User-Agent": "lamp-count/1", "Range": f"bytes={first}-{first + one['bytes'] - 1}"})
        with urllib.request.urlopen(asked, timeout=60) as answer:
            if answer.status != 206:
                raise ValueError(f"{one['film']}: the source gives the whole archive, not the part")
            film = bz2.decompress(answer.read(one["bytes"]))
        if hashlib.sha256(film).hexdigest() != one["sha256"]:
            raise ValueError(f"{one['film']}: the source gives another file")
        kept.write_bytes(film)
    return kept


def with_sound(one, folder):
    """Both begin with the meeting, so the same second of each is the same moment."""
    picture = films.fetched(one, folder / "sources")
    sound = films.fetched({**one, "url": one["sound"], "sha256": one["sound_sha256"]}, folder / "sources")
    part = ["-ss", str(one["from_s"]), "-t", str(one["to_s"] - one["from_s"])]
    subprocess.run(["ffmpeg", "-v", "error", "-y", *part, "-i", str(picture), "-an", "-vf", "fps=25,setsar=1", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", str(folder / f"{one['film']}.mp4")], check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-y", *part, "-i", str(sound), "-c:a", "pcm_s16le", str(folder / f"{one['film']}.wav")], check=True)


def arrivals():
    return [json.loads(line) for line in (HERE / "arrivals.jsonl").read_text(encoding="utf-8").splitlines()]


if __name__ == "__main__":
    if sys.argv[1:2] in (["--talks"], ["--long"]) and len(sys.argv) == 3:
        to = pathlib.Path(sys.argv[2])
        (to / "sources").mkdir(parents=True, exist_ok=True)
        for line in (HERE / f"{sys.argv[1][2:]}.jsonl").read_text(encoding="utf-8").splitlines():
            with_sound(json.loads(line), to)
            print(json.loads(line)["film"], flush=True)
    elif sys.argv[1:2] == ["--arrivals"] and len(sys.argv) == 3:
        to = pathlib.Path(sys.argv[2])
        (to / "sources").mkdir(parents=True, exist_ok=True)
        for one in arrivals():
            films.cut(one, films.fetched(one, to / "sources"), to / f"{one['film']}.mp4")
            print(one["film"], flush=True)
    elif sys.argv[1:] == ["--test"]:
        films.test()
        assert len({one["film"] for one in arrivals()}) == 15 and sum("sits_s" in one for one in arrivals()) == 10
        for one in arrivals():
            assert 0 < one["seen_s"] < one.get("sits_s", one.get("gone_s", 999)) and one.get("sits_s", one.get("gone_s", 0)) < one["to_s"] - one["from_s"], one["film"]
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit("usage: films.py FOLDER [NAME ...]")
    else:
        to = pathlib.Path(sys.argv[1])
        (to / "sources").mkdir(parents=True, exist_ok=True)
        for film in films.films():
            if len(sys.argv) == 2 or film["film"] in sys.argv[2:]:
                films.cut(film, fetched(film, to / "sources"), to / f"{film['film']}.mp4")
                print(film["film"], flush=True)
