#!/usr/bin/env python3
"""People who fall in a room, before a camera that stands still, uncut; and the same people in the same rooms who lie down to sleep, pick something up, do push-ups. GMDCSA-24 (Alam and others, 2024), MIT, acted by four.

    python3 films.py FOLDER [NAME ...]
    python3 films.py --test

It is `../look-up/films.py` over the `films.jsonl` and the sheets that lie here, but for one thing: they last 4 to 15 seconds, so where `to_s` lies behind a film's end its last picture stands till then, as whoever has fallen lies there. The second
of each fall is the set's own (`Fall.csv` there), looked at again, picture by picture, by who made the sheet."""
import pathlib
import subprocess

THEIRS = pathlib.Path(__file__).resolve().parent.parent / "look-up" / "films.py"
RUN = 'if __name__ == "__main__":'


def cut(one, source, out):
    long = one["to_s"] - one["from_s"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(one["from_s"]), "-i", str(source), "-vf", "scale='min(1280,iw)':-2,fps=25,setsar=1,tpad=stop_mode=clone:stop_duration=60", "-t", f"{long:.2f}", "-an", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p",
                    str(out)], check=True)


head, run = THEIRS.read_text(encoding="utf-8").split(RUN)
its = {"__name__": __name__, "__file__": __file__}
exec(compile(head, str(THEIRS), "exec"), its)
its["cut"] = cut
exec(compile("\n" * head.count("\n") + RUN + run, str(THEIRS), "exec"), its)
