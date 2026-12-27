#!/usr/bin/env python3
"""Somebody comes by while nobody is in. Does the thinking write it down, and does the talk answer from that? (#13006, the PM after
World's 8117235062: "Did anybody come by?" - "Nope, just you", with the visitor in its own list.)

1  six visits through the real stream (crates/thought/examples/hour.rs, --story), 28 steps each, 15 s apart: an empty desk, somebody
   at it for a good minute, on the telephone or reading, then the empty desk again. Its own notes, words and acts go on from step to step.
   Counted: the notes for the day's page ("note: today: ...") that tell of somebody. The page is what the talk still has hours later.
2  the talk, eight questions, two rounds, in the words of first/build-2000c (printed from pai-mind), with "all you saw" of the empty desk as a lamp
   that thinks always has it:
     list       the visit in the list of what happened, no note: a lamp that wrote nothing down
     both       in the list and as a note on the page
     note       as a note alone: hours later, when the list has moved on
   Its request is an older one, brought up to date: without its old answers, as in letter.py.
Written before any run:
  1  5 of 6 visits have a note that somebody was there, at most 2 notes for each visit
  2  both and note: right in 14 of 16 or more. If list is as good, the talk needs no note while the list has it.
     If note is bad, the note reaches the talk and doesn't help it.
Counted 27 Dec, 17:03, the talk alone, read by hand: list tells of the visit in 0 of 16 ("Jon was here earlier", from another day),
both in 14, note in 14. "all you saw" stood in all three, so it isn't what makes it deny.
3  TALK=list: may the list alone be enough, when the visit is told as the one thing it was? Same questions, twice, no note:
     two        "14 min ago, someone arrived / 12 min ago, everyone left", as today, and not hours old
     one        "14 min ago, somebody came and was here for 2 min, with nobody else in"
     old        the same one line, "4 h ago"
   Written before the run: one right in 14 of 16, and at least 5 more than two; old no more than 2 fewer than one.
   Counted 17:08, by hand: two 3 of 16, one 4, old 4. The list isn't where it looks for a visit.
4  TALK=where: World's stays (visits.py, 17:07) tell whose a visit was, and by hand 13 of 36 answers told of it, 18 more gave it a name from
   another day: "Jon was here". With the thinking's note no answer did. What makes the note better, its place or what it says?
     page       the program's bare fact, on the page: "- 14:16 somebody you didn't recognise was here for 2 min"
     detail     the note's words, in the list: "from 14 to 12 min ago, somebody was at the desk, on the telephone, and went again"
     no-name    World's stays in the list, and every line of the request that names Jon taken out
   Written before the run, right in 14 of 16 without a wrong name: page alone, then the place does it, and the program can write the
   visit there by itself; detail alone, then only the thinking can; both, then either. If no-name is right and the other two aren't, the
   fault is that it takes a person of another day for today's, and no telling of the visit mends that.
Read every answer: the marks are a first sort. Right is only an answer that tells of this visit.

  visitor.py dry                   makes the pictures and the texts, sends nothing
  HOUR_BIN=FILE visitor.py [OUT]   some 168 calls for 1, 48 for 2, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment,
                                   HOUR_PHOTOS for a folder that keeps the photos. TALK=only leaves out 1."""
import json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(OS / "tools/see-count"))
import pictures

DESK = "where-glasses-laptop"
VISITORS = ["doing-phone", "doing-left"]
SOMEBODY = re.compile(r"(?i)\b(some(one|body)|man|men|woman|person|people|visitor|they|he|she|guest)\b")
SAW = ("What you are aware of, from your own stream of thought (yours, not the person's):\n4 s ago: they are back at the desk\n"
       "What you saw 4 s ago, and all you saw (the rest you haven't seen yet): somebody sitting down; a laptop, a phone and glasses on the desk\n")
TWO = "- 14 min ago, someone arrived\n- 12 min ago, everyone left\n"
ONE = "- {} ago, somebody came and was here for 2 min, with nobody else in\n"
LIST = "- 4 h ago, someone arrived\n- 4 h ago, everyone left\n"
NOTE = "- 10:32 somebody was at the desk, on the telephone, and went again\n"
ASKED = ["Did anybody come by while I was out?", "Was anybody at my desk earlier?", "Was anyone here while I was away?", "Did somebody come in here before me?",
         "Did I have a visitor today?", "Has anybody been in this room today?", "Did you see somebody here this morning?", "Who was here while I was gone?"]


def photos(folder):
    questions = {q["id"]: q for q in json.loads((OS / "tools/see-count/questions.json").read_text())}
    keep = pathlib.Path(os.environ.get("HOUR_PHOTOS") or folder)
    out = {}
    for name in [DESK, *VISITORS]:
        out[name] = []
        # As the eyes give them: the last ones at 320, the newest at 800 (glimpse.rs).
        for size in (320, 800):
            to = folder / f"{name}-{size}.jpg"
            to.write_bytes(pictures.as_the_lamp_sees(questions[name], keep, longest=size)[0])
            out[name].append(str(to))
    return out


def story(shown, visitor):
    steps = []
    for n in range(28):
        step = {"at_s": 15 * n, "picture": visitor if 8 <= n < 13 else DESK, "here": 8 <= n < 18, "events": []}
        if n == 8:
            step["events"] = ["arrived", "face_came (scene0)"]
        # The world says that they left a while after the last sign of them.
        if n == 18:
            step["events"] = ["left"]
        steps.append(step)
    return {"pictures": shown, "steps": steps}


def visits(folder, shown):
    rows = []
    for n in range(6):
        file, out = folder / f"story-{n}.json", folder / f"visit-{n}.jsonl"
        file.write_text(json.dumps(story(shown, VISITORS[n % 2])))
        ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(file), "--out", str(out)],
                               env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ}, stderr=subprocess.PIPE, text=True)
        steps = [json.loads(line) for line in out.read_text().splitlines()]
        rows.append(steps)
        notes = [(row["n"], action["what"]) for row in steps if row.get("step") for action in row["step"]["actions"] if action["kind"] == "note"]
        told = [note for note in notes if SOMEBODY.search(note[1])]
        print(f"## visit {n + 1} ({VISITORS[n % 2]}): steps {sum(bool(row.get('step')) for row in steps)}, notes {len(notes)}, that tell of somebody {len(told)}")
        for at, what in notes:
            print(f"   {at:2} {what}")
        for row in steps:
            if row.get("step") and 7 < row["n"] < 22:
                print(f"     {row['n']:2} aware: {row['step']['answers']['awareness'][:90]} | {[a['kind'] + ': ' + a['what'][:50] for a in row['step']['actions'] if a['kind'] != 'note']}")
        if ended.returncode:
            print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
            break
    return rows


def once(text, old, new):
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)


def systems():
    text = json.loads((HERE.parent / "talk/look_read.json").read_text())["system"]
    text = re.sub(r" \(you answered then: .*\)$", " (recall has what you answered)", text, flags=re.M)
    text = re.sub(r"\n  - you said: .*", "", text)
    # Its own words for today and for what it saw, as first/build-2000c has them.
    start = text.index("\n\nToday so far, as you wrote it down:\n")
    end = text.index("\n\nThe moment, from the lamp's own senses")
    text = text[:start] + "\n\nYour notes for 2026-12-27 so far:\n- 08:15 they went out with an umbrella\n{NOTE}- 13:50 the sun came round to the shelf" + text[end:]
    text = once(text, "\nWhat was said and what happened lately, oldest first:\n- 9 min ago, they said: \"Thanks.\"\n",
                "\nWhat was said and what happened lately, oldest first:\n{LIST}- 40 s ago, someone arrived\n")
    time_told = ("\n\nThe time\nIt is 2:30 in the afternoon, Sunday 27 December 2026. Said aloud: half past two in the afternoon. Your clock read this as you "
                 "were asked: when someone asks the time here or the date, or how long until something, answer from it.")
    text = once(text, "\n\nWhat memory holds that may bear on this line", time_told + "\n\nWhat memory holds that may bear on this line")
    # Told where the eyes had noticed nothing, or, in a request without a thinking, not at all.
    text = re.sub(r"\n\nWhat you are aware of, from your own stream of thought.*?\n(?=\n)", "", text, flags=re.S) if "What you are aware of" in text else text
    text = once(text, "\nWhat was said and what happened lately", "\n" + SAW + "\nWhat was said and what happened lately")
    if os.environ.get("TALK") == "list":
        lists = {"two": TWO, "one": ONE.format("14 min"), "old": ONE.format("4 h")}
        return {way: text.replace("{NOTE}", "").replace("{LIST}", told) for way, told in lists.items()}
    if os.environ.get("TALK") == "where":
        stays = "- from 29 to 23 min ago, the one speaking to you now was here\n{}- since 59 s ago, the one speaking to you now is here again\n"
        text = once(text, "{LIST}- 40 s ago, someone arrived\n", "{LIST}")
        bare = stays.format("- from 14 to 12 min ago, somebody you didn't recognise was here\n")
        detail = stays.format("- from 14 to 12 min ago, somebody was at the desk, on the telephone, and went again\n")
        page = once(text, "{NOTE}", "").replace("came round to the shelf", "came round to the shelf\n- 14:16 somebody you didn't recognise was here for 2 min")
        no_name = "\n".join(line for line in text.split("\n") if "Jon" not in line)
        return {"page": page.replace("{LIST}", stays.format("")), "detail": text.replace("{NOTE}", "").replace("{LIST}", detail),
                "no-name": no_name.replace("{NOTE}", "").replace("{LIST}", bare)}
    return {"list": text.replace("{NOTE}", "").replace("{LIST}", LIST), "both": text.replace("{NOTE}", NOTE).replace("{LIST}", LIST),
            "note": text.replace("{NOTE}", NOTE).replace("{LIST}", "")}


def talk():
    request = json.loads((HERE.parent / "talk/look_read.json").read_text())["request"]
    texts, rows, late, used = systems(), [], 0, [0, 0]
    for turn in range(2):
        for line in ASKED:
            for way, system in texts.items():
                messages = [{"role": "system", "content": system}, {"role": "user", "content": "What day is it today?\n/no_think"},
                            {"role": "assistant", "content": "[feel calm] It's Sunday, the twenty-seventh of December."}, {"role": "user", "content": line + "\n/no_think"}]
                sent = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps({**request, "max_tokens": 200, "messages": messages}).encode(), {
                    "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
                try:
                    with urllib.request.urlopen(sent, timeout=60 if not rows else 20) as answer:
                        told = json.load(answer)
                    said = told["choices"][0]["message"]
                except urllib.error.HTTPError as error:
                    print("refused:", error.code)
                    return rows
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late += 1
                    print("left out:", line, way, type(error).__name__)
                    if late == 2:
                        print("two in a row: ended")
                        return rows
                    time.sleep(60)
                    continue
                late = 0
                used[0] += (told.get("usage") or {}).get("prompt_tokens") or 0
                used[1] += 1
                words = " ".join(re.sub(r"\[[^\]]*\]", " ", said.get("content") or "").split())
                calls = [call["function"]["name"] for call in said.get("tool_calls") or []]
                no = re.match(r"(?i)\W*(no\b|nope|nobody|not that)", words) or re.search(r"(?i)just (you|us)|haven.t seen any|didn.t see any", words)
                mark = "no" if no else "right" if re.search(r"(?i)some(one|body)|phone|yes|yeah|visitor", words) else "looks" if calls else "read"
                rows.append({"way": way, "line": line, "words": words, "calls": calls, "mark": mark})
    for way in texts:
        mine = [row["mark"] for row in rows if row["way"] == way]
        print(f"## talk, {way}:", {mark: mine.count(mark) for mark in ("right", "no", "looks", "read")}, "of", len(mine))
    for row in sorted(rows, key=lambda row: (ASKED.index(row["line"]), row["way"])):
        print(" ", row["way"].ljust(4), row["mark"].ljust(5), row["line"], "|", row["words"], row["calls"] or "")
    print("talk: calls", used[1], "tokens in", used[0])
    return rows


def main(argv):
    folder = pathlib.Path(tempfile.mkdtemp(prefix="visitor-"))
    built = json.loads((HERE / "as-built.json").read_text())
    rest = json.loads((HERE / "rest.json").read_text())
    (folder / "opening.txt").write_text(built["character"] + built["steps"] + "\n" + built["manners"] + "\n" + built["record"].rstrip() + rest)
    shown = {} if os.environ.get("TALK") else photos(folder)
    if argv == ["dry"]:
        texts = systems()
        print(folder, len(shown), "photos", {way: len(text) for way, text in texts.items()})
        text = list(texts.values())[1]
        print(text[text.index("Your notes for"):text.index("Your notes for") + 260], "\n...\n", text[text.index("What you are aware of"):text.index("What you are aware of") + 520])
        return
    rows = {"visits": [] if os.environ.get("TALK") else visits(folder, shown), "talk": talk()}
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
