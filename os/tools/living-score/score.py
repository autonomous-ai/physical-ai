#!/usr/bin/env python3
"""The living lamp's score: can someone who was not told name the feeling, with the sound off? (#12872)

  plan   DIR                    the clips to film, in a random order; what each shows goes to DIR/key.json
  film   DIR --film C --ask C   films each clip, and asks the lamp for its feeling a moment into it
  held   DIR --bus FILE         throws out each clip whose feeling another one replaced; film again after it
  sheet  DIR                    one picture a clip, 12 frames in time order, and one page of them all to look at
  judge  DIR --model M          a model names each clip three times, from its picture alone
  table  DIR --build SHA        the build's table

DIR stays on the bench computer. Nobody in a picture leaves it: `judge` sends only the clips named in
DIR/cleared.txt, which whoever looked at DIR/all.jpg writes. The judge never sees DIR/key.json.
Standard library, ffmpeg and curl.
"""
import argparse
import base64
import collections
import json
import os
import pathlib
import random
import re
import shlex
import shutil
import subprocess
import sys
import time

FEELINGS = ("curious", "happy", "excited", "amused", "proud", "surprised", "scared", "shy", "worried", "sad",
            "bored", "sleepy", "confused")
STRENGTHS = ("small", "medium", "big")
NOTHING = "nothing"  # Filmed with nothing asked: a judge that names a feeling here is guessing.
CANT_TELL = "can't tell"
TRIES = 3
FRAMES = 12


def plan(seed, feelings=FEELINGS, strengths=STRENGTHS, blanks=3):
    """[(clip, feeling, strength)] in an order nobody can guess from the names."""
    clips = [(f, s) for f in feelings for s in strengths] + [(NOTHING, "none")] * blanks
    random.Random(seed).shuffle(clips)
    return [{"clip": f"c{n:02}", "feeling": f, "strength": s} for n, (f, s) in enumerate(clips, 1)]


def read(folder, name, otherwise=None):
    path = folder / name
    return json.loads(path.read_text()) if path.exists() else otherwise


def write(folder, name, data):
    part = folder / (name + ".part")
    part.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n")
    os.replace(part, folder / name)


def command(text, **values):
    """A command with {out}, {feeling}, {strength} filled in: split first, so a value is never a word of the shell's."""
    return [re.sub(r"\{(\w+)\}", lambda m: str(values[m[1]]), word) for word in shlex.split(text)]


def film(folder, film_with, ask_with, lead_s, rest_s, only=None, settle_with=None):
    """Films each clip not filmed yet. `lead_s` is how long the camera takes to begin, and a moment of rest.
    A clip gets its name once the camera and the ask both worked: one that failed or was cut short shows a lamp at
    rest, and would be scored as if it had been asked."""
    for row in read(folder, "key.json"):
        out = folder / "clips" / row["clip"]
        if (only and row["clip"] not in only) or out.exists():
            continue
        part = out.with_name(out.name + ".part")
        shutil.rmtree(part, ignore_errors=True)
        part.mkdir(parents=True)
        if settle_with and subprocess.run(command(settle_with), stdout=subprocess.DEVNULL).returncode:
            raise SystemExit(f"{row['clip']}: the lamp was not settled; nothing filmed")
        time.sleep(rest_s)
        camera = subprocess.Popen(command(film_with, out=part), stdout=subprocess.DEVNULL)
        time.sleep(lead_s)
        asked, began = 0, time.time_ns() // 1_000_000
        if row["feeling"] != NOTHING:
            asked = subprocess.run(command(ask_with, feeling=row["feeling"], strength=row["strength"]),
                                   stdout=subprocess.DEVNULL).returncode
        if camera.wait() or asked or not list(part.glob("frame-*.jpg")):
            raise SystemExit(f"{row['clip']}: not kept, and filmed again next time. The camera ended with "
                             f"{camera.returncode}, the ask with {asked}")
        write(folder, "times.json", {**read(folder, "times.json", {}), row["clip"]: [began, time.time_ns() // 1_000_000]})
        part.rename(out)


def felt_rows(recording):
    """[(unix ms, felt or None)] from `expression/state` in a bus recording, in time order."""
    rows = []
    with recording.open(errors="replace") as lines:
        for line in lines:
            if '"expression/state"' not in line:
                continue
            entry = json.loads(line)
            if entry.get("payload_b64") and entry["header"]["topic"] == "expression/state":
                rows.append((entry["header"]["at_unix_ms"], (json.loads(base64.b64decode(entry["payload_b64"])).get("mood") or {}).get("felt")))
    return sorted(rows, key=lambda row: row[0])


def spoiled(rows, feeling, began, ended):
    """Why a clip can't be scored, or None. The lamp goes on thinking while it is filmed, and may feel something of
    its own, or end this one. A feeling is held far longer than a clip, so one that is gone was ended."""
    before = [felt for at, felt in rows if at <= began]
    if not before or rows[-1][0] < ended:
        return "the recording doesn't cover it"
    during = [felt for at, felt in rows if began < at <= ended]
    if feeling == NOTHING:
        return "it felt something" if before[-1] or any(during) else None
    # What was still felt when the ask went out may be told once more before the ask is taken.
    left = before[-1] and (before[-1]["kind"], before[-1].get("step"))
    names = [felt and (felt["kind"], felt.get("step")) for felt in during]
    while names and names[0] in (None, left):
        names.pop(0)
    if not names or names[0][0] != feeling:
        return "another feeling came first" if feeling in [name[0] for name in names if name] else "it never felt it"
    if None in names:
        return "it ended before the clip did"
    return "another feeling replaced it" if len(set(names)) > 1 else None


def held(folder, recording, offset_ms):
    """{clip: why} for the clips it throws out. `offset_ms` is the lamp's clock less this computer's."""
    rows, times, out = felt_rows(recording), read(folder, "times.json", {}), {}
    for row in read(folder, "key.json"):
        clip = folder / "clips" / row["clip"]
        if not clip.exists():
            continue
        began, ended = times[row["clip"]]
        why = spoiled(rows, row["feeling"], began + offset_ms, ended + offset_ms)
        if why:
            out[row["clip"]] = why
            shutil.rmtree(clip)
    return out


def chosen(frames, count=FRAMES):
    """`count` frames spread evenly over the clip, the first and the last among them."""
    if len(frames) <= count:
        return list(frames)
    return [frames[round(n * (len(frames) - 1) / (count - 1))] for n in range(count)]


def tiled(pictures, out, columns, rows, width):
    listed = out.with_suffix(".txt")
    listed.write_text("".join(f"file '{p.resolve()}'\nduration 1\n" for p in pictures))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(listed), "-vf",
                    f"scale={width}:-2,tile={columns}x{rows}:padding=4", "-frames:v", "1", str(out)], check=True)
    listed.unlink()


def sheets(folder):
    made = []
    for clip in sorted((folder / "clips").iterdir()):
        if clip.suffix == ".part":
            continue
        frames = sorted(clip.glob("frame-*.jpg"))
        if frames:
            tiled(chosen(frames), clip / "strip.jpg", 4, 3, 300)
            made.append(clip / "strip.jpg")
    if made:
        tiled(made, folder / "all.jpg", 6, (len(made) + 5) // 6, 400)
    return made


def question(names, seconds):
    """What the judge is asked. It is told nothing of what was asked of the lamp."""
    return ("These 12 pictures show one desk lamp, in time order: left to right, then the next row, "
            f"about {seconds / (FRAMES - 1):.1f} seconds apart. The lamp has a base, a jointed arm and a head with a "
            "ring of light. It can show a feeling the way an animal would, with how it moves and with its light. "
            "Which one feeling does it show? It may be showing none.\n"
            f"Answer with exactly one of: {', '.join(names)}, {CANT_TELL}.\n"
            'Reply as JSON alone: {"feeling": "...", "why": "at most 15 words, what you saw"}')


def answer(text):
    """The feeling a reply names, or None when it names none of ours."""
    found = re.search(r"\{.*\}", text or "", re.S)
    try:
        said = str(json.loads(found[0])["feeling"]).strip().lower() if found else ""
    except (ValueError, KeyError, TypeError):
        return None
    return said if said in FEELINGS or said == CANT_TELL else None


def ask_model(url, key, body):
    """One call, by curl: the proxy's front door takes it and not Python's client. The key goes in by curl's
    standard input, never on its command line, where `ps` would show it."""
    config = f'url = "{url}"\nheader = "Authorization: Bearer {key}"\nheader = "Content-Type: application/json"\n'
    folder = pathlib.Path(os.environ.get("TMPDIR", "/tmp"))
    sent = folder / f"living-score-{os.getpid()}.json"
    sent.write_text(json.dumps(body))
    try:
        done = subprocess.run(["curl", "-sS", "-m", "90", "-K", "-", "--data-binary", f"@{sent}"],
                              input=config, capture_output=True, text=True)
    finally:
        sent.unlink()
    try:
        return json.loads(done.stdout)["choices"][0]["message"]["content"]
    except (ValueError, KeyError, IndexError, TypeError):
        raise RuntimeError(f"the model gave no answer: {(done.stdout or done.stderr)[:200]}") from None


def judge(folder, call, model, seconds, seed=0):
    """Names every cleared clip `TRIES` times. The names are in another order each time, so no place in the list wins."""
    cleared = set((folder / "cleared.txt").read_text().split()) if (folder / "cleared.txt").exists() else set()
    said = read(folder, "answers.json", {})
    for clip in sorted(cleared):
        picture = base64.b64encode((folder / "clips" / clip / "strip.jpg").read_bytes()).decode()
        while len(said.setdefault(clip, [])) < TRIES:
            names = list(FEELINGS)
            random.Random(f"{seed}-{clip}-{len(said[clip])}").shuffle(names)
            reply = call({"model": model, "messages": [{"role": "user", "content": [
                {"type": "text", "text": question(names, seconds)},
                {"type": "image_url", "image_url": {"url": f"data:image/jpeg;base64,{picture}"}}]}]})
            said[clip].append({"feeling": answer(reply), "reply": reply})
            write(folder, "answers.json", said)
    return said


def verdict(tries):
    """What at least two of the three tries named, or None."""
    name, count = collections.Counter(t["feeling"] for t in tries).most_common(1)[0] if tries else (None, 0)
    return name if count >= 2 else None


def table(key, said, build, model):
    judged = [(row, verdict(said[row["clip"]])) for row in key if len(said.get(row["clip"], [])) == TRIES]
    asked = [(row, name) for row, name in judged if row["feeling"] != NOTHING]
    right = {s: [row["feeling"] == name for row, name in asked if row["strength"] == s] for s in STRENGTHS}
    main = right["medium"] + right["big"]
    lines = [f"**Build `{build}`: {sum(main)} of {len(main)} named right at medium and big "
             f"({10 * sum(main) / len(main):.1f} of 10; the target is 8, luck is {10 / len(FEELINGS):.1f}).**"
             if main else f"**Build `{build}`: no clip at medium or big was judged.**", "",
             "| Feeling | Small | Medium | Big |", "|---|---|---|---|"]
    seen = {(row["feeling"], row["strength"]): name for row, name in asked}

    def cell(feeling, strength):
        if (feeling, strength) not in seen:
            return "not judged"
        name = seen[feeling, strength]
        return "**right**" if name == feeling else name or "no two tries agreed"
    for feeling in FEELINGS:
        lines.append(f"| {feeling} | " + " | ".join(cell(feeling, s) for s in STRENGTHS) + " |")
    lines.append("| **Right** | " + " | ".join(f"{sum(right[s])} of {len(right[s])}" for s in STRENGTHS) + " |")
    blank = [name for row, name in judged if row["feeling"] == NOTHING]
    lines += ["", f"- **With nothing asked** ({len(blank)} clips) the judge named a feeling in "
              f"{sum(name in FEELINGS for name in blank)}. More than none means it guesses.",
              f"- **Not judged:** {len(key) - len(judged)} of {len(key)} clips.",
              f"- **The judge:** `{model}`, {TRIES} tries a clip, right when two agree. It saw 12 pictures and the "
              "names, nothing else."]
    return "\n".join(lines)


def main(argv=None):
    top = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    does = top.add_subparsers(dest="does", required=True)
    for name in ("plan", "film", "held", "sheet", "judge", "table"):
        sub = does.add_parser(name)
        sub.add_argument("dir", type=pathlib.Path)
        if name == "plan":
            sub.add_argument("--seed", default=None, help="for a test; a run draws its own")
            sub.add_argument("--strengths", nargs="+", default=STRENGTHS, choices=STRENGTHS)
        if name == "film":
            sub.add_argument("--film", required=True, help="writes {out}/frame-NNN.jpg and ends")
            sub.add_argument("--ask", required=True, help="asks the lamp for {feeling} at {strength}")
            sub.add_argument("--lead", type=float, default=5, help="seconds from the camera's start to the ask")
            sub.add_argument("--rest", type=float, default=4, help="seconds before each clip, to settle")
            sub.add_argument("--settle", help="puts the lamp back to feeling nothing, before each clip")
            sub.add_argument("--only", nargs="*", help="these clips alone")
        if name == "held":
            sub.add_argument("--bus", type=pathlib.Path, required=True, help="the bus recorded meanwhile, with expression/state")
            sub.add_argument("--offset-ms", type=int, required=True, help="the lamp's clock less this computer's")
        if name == "judge":
            sub.add_argument("--model", required=True)
            sub.add_argument("--url", required=True, help="an OpenAI-style chat/completions address")
            sub.add_argument("--key-env", default="LIVING_SCORE_KEY", help="the variable that holds the key")
        if name in ("judge", "table"):
            sub.add_argument("--seconds", type=float, default=10, help="how long a clip is")
        if name == "table":
            sub.add_argument("--build", required=True)
            sub.add_argument("--model", required=True)
    args = top.parse_args(argv)
    if args.does == "plan":
        args.dir.mkdir(parents=True, exist_ok=True, mode=0o700)
        if (args.dir / "key.json").exists():
            raise SystemExit(f"{args.dir} has a plan already")
        write(args.dir, "key.json", plan(args.seed or os.urandom(8).hex(), strengths=args.strengths))
    elif args.does == "film":
        film(args.dir, args.film, args.ask, args.lead, args.rest, args.only, args.settle)
    elif args.does == "held":
        out = held(args.dir, args.bus, args.offset_ms)
        for clip, why in out.items():
            print(f"{clip}: {why}")
        print(f"{len(out)} clips thrown out; `film` again films them" if out else "every clip held its feeling")
    elif args.does == "sheet":
        made = len(sheets(args.dir))
        if not made:
            raise SystemExit(f"no film in {args.dir / 'clips'}")
        print(f"{made} clips; look at {args.dir / 'all.jpg'}, then name those with nobody in them "
              f"in {args.dir / 'cleared.txt'}")
    elif args.does == "judge":
        if not os.environ.get(args.key_env):
            raise SystemExit(f"{args.key_env} is not set")
        said = judge(args.dir, lambda body: ask_model(args.url, os.environ[args.key_env], body), args.model, args.seconds)
        print(f"{sum(len(t) == TRIES for t in said.values())} clips judged")
    else:
        print(table(read(args.dir, "key.json"), read(args.dir, "answers.json", {}), args.build, args.model))
    return 0


if __name__ == "__main__":
    sys.exit(main())
