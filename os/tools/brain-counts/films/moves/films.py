#!/usr/bin/env python3
"""A desk's day: somebody comes, sits down, gets up, goes, and as many films in which nothing happens. Fetched and cut by `../look-up/films.py`; here is only where each lies, its checksum and the part that plays.

    python3 films.py FOLDER [NAME ...]     NAME.mp4 for each, 25 pictures a second, without sound; needs `ffmpeg`. 13 sources, 870 MB, one after the other: the university's server refuses more at once
    python3 films.py --test                needs the sheets beside it

All are of the AMI Meeting Corpus (https://groups.inf.ed.ac.uk/ami/corpus/), CC BY 4.0: volunteers who signed for being filmed, by a fixed camera low on the table and close or, in `desk-02`, `-08`, `-28`, `-34` and `-38`, one that sees the whole room.
The names tell nothing on purpose: whoever writes the second sheet mustn't know which are the quiet ones.
What none of them is: the lamp's own lens and light. 352 points wide and from 2004 and 2005, so coarser than what the lamp sees; and hardly a thing is seen being put on the table, as the table lies below the picture."""
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "look-up"))
import films  # noqa: E402

films.HERE = HERE
if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        films.test()
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit("usage: films.py FOLDER [NAME ...]")
    else:
        to = pathlib.Path(sys.argv[1])
        (to / "sources").mkdir(parents=True, exist_ok=True)
        for film in films.films():
            if len(sys.argv) == 2 or film["film"] in sys.argv[2:]:
                films.cut(film, films.fetched(film, to / "sources"), to / f"{film['film']}.mp4")
                print(film["film"], flush=True)
