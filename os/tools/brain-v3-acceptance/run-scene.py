#!/usr/bin/env python3
"""Runs one of Brain v3's acceptance scenes start to end and checks it.

    python3 os/tools/brain-v3-acceptance/run-scene.py SCENE [--root DIR] [--no-build] [--speed N]

SCENE is one of check.py's scene names (`docs/brain-v3-acceptance.md`, "How a scene is run", is what this
does, step by step). A run:

 1. builds the virtual lamp's programs, always with `--features pai-bus/sim-paths,pai-sim/sim-paths`
    (without them the stand-ins' doors name no caller: the mind's asks of the tasks stand-in time out, scene 11), and puts the
    built-in skills beside them. `--no-build` takes the programs already built, and still refuses a build
    that isn't a sim-paths one;
 2. makes one folder for this run under `--root` (default `~/.p`, private) and makes the scene's
    clock in it, at the scene's own hour of the day;
 3. starts the lamp (`pai-sim run`) on two ports it found free, never fixed ones (other runs and other
    builders' lamps hold 7731 and 8765 on a shared computer), then the recorder on the lamp's own bus;
 4. plays the scene at its own speed (never past ten times), stops the recorder and the lamp, and checks
    the recording with check.py.

It prints the scene's PASS, FAIL and WARN counts and the recording's path, and exits 0 only when the scene
ran and every check passed (1: a check failed; 2: the run itself did not work). The pids of what it starts
are written to `pids` in the run's folder, and only those are ever stopped.

Nothing here is the product's: no setting, no program, only the steps of the doc in one place."""

import argparse
import datetime
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
OS = os.path.dirname(os.path.dirname(HERE))
SCENE_FILES = os.path.join(OS, "crates", "sim", "scenes")
# Scenes that use a scene word the virtual lamp doesn't have yet (`stop sound` with #12618; `touch`, `type` and
# `stt … down` with the speech split): kept here so pai-sim's own test of every scene file passes, and moved into
# crates/sim/scenes with the word.
WAITING = os.path.join(os.path.dirname(os.path.abspath(__file__)), "waiting")
CHECK = os.path.join(HERE, "check.py")
CHAIN = os.path.join(HERE, "chain.py")
MADE = os.path.join(HERE, "made-scene.py")
FEATURES = "pai-bus/sim-paths,pai-sim/sim-paths"
# The programs of the virtual lamp the scenes need: the bundle's own build
# (`.github/workflows/lampos-sim-bundle.yml:118-121`), less the real voice (pai-phonon, pai-ears, pai-name,
# pai-voice, pai-same-voice: no scene's stand-in speaks for real) and less pai-tasks (`pai-sim run --tasks`
# stands in for it itself, `crates/sim/src/tasks.rs`'s own doc; the real binary never runs in a scene).
# Plus two the bundle does not name here: pai-bus (its own program, the recorder this runs, never built by
# `-p` of the others) and pai-update (the bundle builds it in a later, separate step, for `lamp-update`;
# one build is simpler and no less correct).
PACKAGES = ("pai-sim", "pai-body", "pai-control", "pai-skills", "lamp-bridge", "pai-schedule",
            "pai-expression", "pai-controls", "pai-world", "pai-posture", "pai-gate", "pai-light", "pai-attention",
            "pai-mind", "pai-memory", "pai-learn", "pai-setup", "pai-bus", "pai-update")
# The stream (the Dec 22 design): built once its crate is on the branch, so the scenes before it still build.
if os.path.isfile(os.path.join(OS, "crates", "thought", "Cargo.toml")):
    PACKAGES += ("pai-thought",)
# The shared action layer (the Curious Lamp): built once its crate is on the branch.
if os.path.isfile(os.path.join(OS, "crates", "act", "Cargo.toml")):
    PACKAGES += ("pai-act",)
# The lamp's own voice, for `--lamp-speaks`: built once its crate is on the branch.
if os.path.isfile(os.path.join(OS, "crates", "speak", "Cargo.toml")):
    PACKAGES += ("pai-speak",)
MOST_SPEED = 10
LOOP = ("--kit", "--full", "--brain")
STALLED = os.path.join(SCENE_FILES, "reminder-stalled.model.json")
REMINDER_ASKED = os.path.join(SCENE_FILES, "reminder-asked.model.json")
NEED_AS_IT_RINGS = os.path.join(SCENE_FILES, "need-as-it-rings.model.json")
ASKED_AT_A_PAUSE = os.path.join(SCENE_FILES, "asked-at-a-pause.model.json")
YOURS_LATER = os.path.join(SCENE_FILES, "yours-later.model.json")
DUE_NO_MODEL = os.path.join(SCENE_FILES, "due-no-model.model.json")
LIGHT_AT_ITS_LOWEST = os.path.join(SCENE_FILES, "light-at-its-lowest.model.json")
ASKED_WHILE_WRITING = os.path.join(SCENE_FILES, "asked-while-writing.model.json")
TOLD_TO_SLEEP = os.path.join(SCENE_FILES, "told-to-sleep.model.json")
SEE_SAYS = os.path.join(SCENE_FILES, "see-says.model.json")
SEE_UNWATCHED = os.path.join(SCENE_FILES, "see-unwatched.model.json")
SLIDE_LOOK = os.path.join(SCENE_FILES, "slide-look.model.json")
SLIDE_JOB = os.path.join(SCENE_FILES, "slide-job.model.json")
ASLEEP_CALLED_OFF = os.path.join(SCENE_FILES, "asleep-called-off.model.json")
SLEEPS_AND_RINGS = os.path.join(SCENE_FILES, "sleeps-and-rings.model.json")
STORY_DUE = os.path.join(SCENE_FILES, "story-due.model.json")
STORY_TALKED_INTO = os.path.join(SCENE_FILES, "story-talked-into.model.json")
SLIDE_WAITS = os.path.join(SCENE_FILES, "slide-waits.model.json")
SLIDE_SLEEPS = os.path.join(SCENE_FILES, "slide-sleeps.model.json")
TASK_MODEL = os.path.join(SCENE_FILES, "task.model.json")
TASK_STOP_MODEL = os.path.join(SCENE_FILES, "task-stop.model.json")
TASK_STOP_LATE = os.path.join(SCENE_FILES, "task-stop-late.model.json")
TASK_TWO = os.path.join(SCENE_FILES, "task-two.model.json")
TASK_WRITE = os.path.join(SCENE_FILES, "task-write.model.json")
TASK_PLAN = os.path.join(SCENE_FILES, "task-plan.model.json")
TASK_LONG = os.path.join(SCENE_FILES, "task-long.model.json")
TASK_LONG_ANSWER = os.path.join(SCENE_FILES, "task-long.answer.txt")
TASK_LONG_TALK = os.path.join(SCENE_FILES, "task-long-talk.model.json")
TASK_LONG_CUT = os.path.join(SCENE_FILES, "task-long-cut.model.json")
TASK_LONG_COMPANY = os.path.join(SCENE_FILES, "task-long-company.model.json")
TASK_FAILS = os.path.join(SCENE_FILES, "task-fails.model.json")
THOUGHT_STEP = os.path.join(SCENE_FILES, "thought-step.thought.json")
NIGHT_REST_THOUGHT = os.path.join(SCENE_FILES, "night-rest.thought.json")
THOUGHT_CANCEL = os.path.join(SCENE_FILES, "thought-cancel.thought.json")
THOUGHT_BUSY = os.path.join(SCENE_FILES, "thought-busy.thought.json")
THOUGHT_NONSTOP = os.path.join(SCENE_FILES, "thought-nonstop.thought.json")
ACT_RANK = os.path.join(SCENE_FILES, "act-rank.thought.json")
FIRST_PAUSE = os.path.join(SCENE_FILES, "first-pause.model.json")
THOUGHT_MOOD = os.path.join(SCENE_FILES, "thought-mood.thought.json")
FIRST_UNNAMED = os.path.join(SCENE_FILES, "first-unnamed.thought.json")
FIRST_TWO_TALKING = os.path.join(SCENE_FILES, "first-two-talking.thought.json")
THOUGHT_SAID = os.path.join(SCENE_FILES, "thought-said.model.json")
THOUGHT_CURIOUS = os.path.join(SCENE_FILES, "thought-curious.thought.json")
THOUGHT_SUMMARY = os.path.join(SCENE_FILES, "thought-summary.thought.json")
THOUGHT_V1_MOVES = os.path.join(SCENE_FILES, "thought-v1-moves.thought.json")
THOUGHT_SAW = os.path.join(SCENE_FILES, "thought-saw.thought.json")
ACT_TURNS = os.path.join(SCENE_FILES, "act-turns.thought.json")
THOUGHT_FEELINGS = os.path.join(SCENE_FILES, "thought-feelings.thought.json")
THOUGHT_FEELING_ACTS = os.path.join(SCENE_FILES, "thought-feeling-acts.thought.json")
THOUGHT_REPLY = os.path.join(SCENE_FILES, "thought-reply.model.json")
WARNING_TALKED_INTO = ("--brain", "--lamp-speaks", "--thought-script", os.path.join(SCENE_FILES, "thought-gave-way.thought.json"),
                       "--mind-script", os.path.join(SCENE_FILES, "warning-talked-into.model.json"))
THOUGHT_GAVE_WAY = ("--brain", "--thought-script", os.path.join(SCENE_FILES, "thought-gave-way.thought.json"),
                    "--mind-script", os.path.join(SCENE_FILES, "thought-gave-way.model.json"))
THOUGHT_WAITED = ("--brain", "--thought-script", os.path.join(SCENE_FILES, "thought-waited.thought.json"),
                  "--mind-script", os.path.join(SCENE_FILES, "thought-waited.model.json"))
THOUGHT_REPLY_OVER = os.path.join(SCENE_FILES, "thought-reply-over.model.json")
# The same scripted stream for both: its listening says the line is for the lamp, so only the facing differs.
FIRST_MINUTE = os.path.join(SCENE_FILES, "first-minute.thought.json")
FIRST_FACED = os.path.join(SCENE_FILES, "first-faced.thought.json")
THOUGHT_TALK = os.path.join(SCENE_FILES, "thought-talk.thought.json")
THOUGHT_NOTE = os.path.join(SCENE_FILES, "thought-note.thought.json")
# The page the run puts in memory's folder for yesterday (the note scene), which the stream's opening must carry;
# check.py's YESTERDAY_LINE is the same line.
YESTERDAY_LINE = "- 18:30 the window was left open all evening"
FIRST_STOP = os.path.join(SCENE_FILES, "first-stop.model.json")
SIM_PATHS_LINE = "built for the virtual lamp (sim-paths)"

THOUGHT_KNOCK = os.path.join(SCENE_FILES, "thought-knock.thought.json")
THOUGHT_WELCOME = os.path.join(SCENE_FILES, "thought-welcome.thought.json")
LIVING_HEARD = os.path.join(SCENE_FILES, "living-heard.thought.json")
ACT_DANCE = os.path.join(SCENE_FILES, "act-dance.model.json")
ACT_DANCE_WAIT = os.path.join(SCENE_FILES, "act-dance-wait.model.json")
GO_ON_AFTER_WAIT = os.path.join(SCENE_FILES, "go-on-after-wait.model.json")
ACT_ASKS_DOING = os.path.join(SCENE_FILES, "act-asks-doing.model.json")
SETTINGS = os.path.join(SCENE_FILES, "settings.model.json")
ACT_ADDED = os.path.join(SCENE_FILES, "act-added.model.json")
SKILL_DANCE = ("--brain", "--tasks", "--tasks-for", "60", "--mind-script", os.path.join(SCENE_FILES, "skill-dance.model.json"))
SKILL_LOOK = (*SKILL_DANCE[:-1], os.path.join(SCENE_FILES, "skill-look.model.json"))
# With `--kit`: the talk is offered the skills `pai-skills` lists, and the virtual lamp runs it for the kit alone.
THOUGHT_SKILL = ("--kit", "--brain", "--tasks", "--tasks-for", "60", "--thought-script", os.path.join(SCENE_FILES, "thought-skill.thought.json"))
THOUGHT_SKILL_ASKED = (*THOUGHT_SKILL, "--mind-script", os.path.join(SCENE_FILES, "thought-skill-asked.model.json"))
THOUGHT_SKILL_TWICE = (*THOUGHT_SKILL[:-1], os.path.join(SCENE_FILES, "thought-skill-twice.thought.json"))
ANSWER_NOISE = ("--brain", "--mind-script", os.path.join(SCENE_FILES, "answer-noise.model.json"))
ACT_TWO_MARKS = ("--brain", "--mind-script", os.path.join(SCENE_FILES, "act-two-marks.model.json"))
ACT_NOD_CALLED = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "act-nod-called.model.json"),
                  "--thought-script", os.path.join(SCENE_FILES, "act-nod-called.thought.json"))
SKILL_START = ("--kit", *SKILL_DANCE[:-1], os.path.join(SCENE_FILES, "skill-start.model.json"))
# `beside`: a script that runs with the lamp, as an agent's would, and the moves it asks `pai-act` for.
SKILL_DANCE_MOVES = ("skill-moves.py", "act.bob", "act.tilt", "act.music_groove", "act.bob")
# Moves first, so that his yes and the lamp's own "Here I go." are over; its work lasts as long as the ten acts. They are the scenes' own:
# with the library's `bob` the lines fell beside the sounds as soon as `bob` was drawn anew and took longer (#13163).
ACT_SOUNDS_MOVES = ("skill-moves.py", *("act.before_the_sounds",) * 4, *("act.four_sounds",) * 10)
ACT_SOUNDS = (*SKILL_DANCE[:2], "--tasks-for", "150", *SKILL_DANCE[4:])
SKILL_LOOK_MOVES = ("skill-moves.py", "aim_desk", "aim_left", "aim_right")
CUT_THEN_GO_ON = os.path.join(SCENE_FILES, "cut-then-go-on.model.json")
THOUGHT_LETS_GO = os.path.join(SCENE_FILES, "thought-lets-go.thought.json")
THOUGHT_FINDS_THING = os.path.join(SCENE_FILES, "thought-finds-thing.thought.json")
THOUGHT_ACTS_FIRST = os.path.join(SCENE_FILES, "thought-acts-first.thought.json")
THOUGHT_THEIRS_FIRST = os.path.join(SCENE_FILES, "thought-theirs-first.thought.json")
THOUGHT_TOOLS = os.path.join(SCENE_FILES, "thought-tools.thought.json")
THOUGHT_LOOK_STAYS = os.path.join(SCENE_FILES, "thought-look-stays.thought.json")
COME_BACK = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "come-back.model.json"),
             "--thought-script", os.path.join(SCENE_FILES, "come-back.thought.json"))
COME_AND_GO = LOOP + ("--thought-script", os.path.join(SCENE_FILES, "come-and-go.thought.json"))
COME_BACK_TOLD = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "come-back-told.model.json"),
                         "--thought-script", os.path.join(SCENE_FILES, "come-back-told.thought.json"))
ONCE_MUSIC = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "once-music.model.json"),
                     "--thought-script", os.path.join(SCENE_FILES, "once-music.thought.json"))
ONCE_AWAY = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "once-away.model.json"),
                    "--thought-script", os.path.join(SCENE_FILES, "once-music.thought.json"))
ONCE_THING = LOOP + ("--mind-script", os.path.join(SCENE_FILES, "once-thing.model.json"),
                     "--thought-script", os.path.join(SCENE_FILES, "once-thing.thought.json"))
# Without `--kit`, whose stand-in for the eyes has `eyes/who`: this scene answers on it.
PHOTO_QUESTION = ("--full", "--brain", "--mind-script", os.path.join(SCENE_FILES, "photo-question.model.json"),
                  "--thought-script", os.path.join(SCENE_FILES, "photo-question.thought.json"))
PHOTO_CUT = ("--full", "--brain", "--mind-script", os.path.join(SCENE_FILES, "photo-cut.model.json"),
             "--thought-script", os.path.join(SCENE_FILES, "photo-question.thought.json"))
PHOTO_OTHER_YES = ("--full", "--brain", "--mind-script", os.path.join(SCENE_FILES, "photo-other-yes.model.json"),
                   "--thought-script", os.path.join(SCENE_FILES, "photo-question.thought.json"))
# Memory runs with the kit alone; the scene has the eyes, which tell it the name.
WHO_SET_UP = LOOP + ("--eyes-by-scene", "--mind-script", os.path.join(SCENE_FILES, "who-set-up.model.json"),
              "--thought-script", os.path.join(SCENE_FILES, "photo-question.thought.json"))
KNOWN_NEXT_MORNING = LOOP + ("--eyes-by-scene", "--mind-script", os.path.join(SCENE_FILES, "known-next-morning.model.json"),
                             "--thought-script", os.path.join(SCENE_FILES, "known-next-morning.thought.json"))
SKILL_YES = LOOP + ("--eyes-by-scene", "--mind-script", os.path.join(SCENE_FILES, "skill-yes.model.json"),
                    "--thought-script", os.path.join(SCENE_FILES, "photo-question.thought.json"))
MIND_ARRIVES = os.path.join(SCENE_FILES, "mind-arrives.model.json")
MIND_ARRIVES_THOUGHT = os.path.join(SCENE_FILES, "mind-arrives.thought.json")
MIND_BOTH = os.path.join(SCENE_FILES, "mind-both-know.model.json")
MIND_BOTH_THOUGHT = os.path.join(SCENE_FILES, "mind-both-know.thought.json")
MIND_BANG = os.path.join(SCENE_FILES, "mind-bang.model.json")
MIND_BANG_THOUGHT = os.path.join(SCENE_FILES, "mind-bang.thought.json")
MIND_QUIET_THOUGHT = os.path.join(SCENE_FILES, "mind-quiet-talk.thought.json")
REPEAT_FOCUS = os.path.join(SCENE_FILES, "repeat-focus.thought.json")
REPEAT_QUIET = os.path.join(SCENE_FILES, "repeat-quiet.thought.json")
REPEAT_LONG = os.path.join(SCENE_FILES, "repeat-long.model.json")
IDLE_FEELING_THOUGHT = os.path.join(SCENE_FILES, "idle-feeling.thought.json")
IDLE_SHIFT_THOUGHT = os.path.join(SCENE_FILES, "idle-shift.thought.json")
SEAM_LOOKS_THOUGHT = os.path.join(SCENE_FILES, "seam-looks-line.thought.json")
SEAM_JUDGE_MIND = os.path.join(SCENE_FILES, "seam-one-judge.model.json")
ASKED_FACED = os.path.join(SCENE_FILES, "first-faced.asked.json")
ASKED_MEETING = os.path.join(SCENE_FILES, "asked-meeting.asked.json")
SEAM_STOP_THOUGHT = os.path.join(SCENE_FILES, "seam-asked-stop.thought.json")
SEAM_STOP_MIND = os.path.join(SCENE_FILES, "seam-asked-stop.model.json")
SEAM_WAITS_THOUGHT = os.path.join(SCENE_FILES, "seam-answer-waits.thought.json")
SEAM_WAITS_MIND = os.path.join(SCENE_FILES, "seam-answer-waits.model.json")
SEAM_AGE_THOUGHT = os.path.join(SCENE_FILES, "seam-sight-age.thought.json")
SEAM_AGE_MIND = os.path.join(SCENE_FILES, "seam-sight-age.model.json")
SEAM_NOBODY_THOUGHT = os.path.join(SCENE_FILES, "seam-nobody-told.thought.json")
TALK_NO_WORLD = (*LOOP, "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "talk-no-world.model.json"),
                 "--asked-script", os.path.join(SCENE_FILES, "seam-tap-stop.asked.json"), "--thought-script", SEAM_NOBODY_THOUGHT)
SEAM_NOBODY_MIND = os.path.join(SCENE_FILES, "seam-nobody-told.model.json")
SEAM_FOCUS_THOUGHT = os.path.join(SCENE_FILES, "seam-need-focus.thought.json")
SEAM_FOCUS_MIND = os.path.join(SCENE_FILES, "seam-need-focus.model.json")
SEAM_SAME_THOUGHT = os.path.join(SCENE_FILES, "seam-same-ask.thought.json")
SEAM_SAME_MIND = os.path.join(SCENE_FILES, "seam-same-ask.model.json")
SEAM_FORGET_MIND = os.path.join(SCENE_FILES, "seam-forget.model.json")
UNPLUG_MIND = os.path.join(SCENE_FILES, "unplug-asks.model.json")
FORGET_ALL_MIND = os.path.join(SCENE_FILES, "forget-everything.model.json")
HARM_MIND = os.path.join(SCENE_FILES, "words-of-harm.model.json")
MEMORY_RIGHT_MIND = os.path.join(SCENE_FILES, "memory-put-right.model.json")
ASKED_MIND = os.path.join(SCENE_FILES, "asked-from-then-on.model.json")
SEAM_FOLD_THOUGHT = os.path.join(SCENE_FILES, "seam-stand-fold.thought.json")
SEAM_FOLD_MIND = os.path.join(SCENE_FILES, "seam-stand-fold.model.json")
SEAM_OFFER_THOUGHT = os.path.join(SCENE_FILES, "seam-offer-yes.thought.json")
SEAM_ANEW_MIND = os.path.join(SCENE_FILES, "seam-mind-anew.model.json")
SEAM_OFFER_MIND = os.path.join(SCENE_FILES, "seam-offer-yes.model.json")
SEAM_ENDS_THOUGHT = os.path.join(SCENE_FILES, "seam-asks-end.thought.json")
SEAM_ENDS_MIND = os.path.join(SCENE_FILES, "seam-asks-end.model.json")
SEAM_GIVER_THOUGHT = os.path.join(SCENE_FILES, "seam-one-giver.thought.json")
SEAM_GIVER_MIND = os.path.join(SCENE_FILES, "seam-one-giver.model.json")
THOUGHT_LOOKS_ALONE = os.path.join(SCENE_FILES, "thought-looks-alone.thought.json")
THOUGHT_LEARNED = os.path.join(SCENE_FILES, "thought-learned.thought.json")
FIRST_JOKE = os.path.join(SCENE_FILES, "first-joke.model.json")

# Each scene: its file, the hour its clock is made at (the doc's step 0: a waking hour), the speed it plays at (1 where the answer is timed or the host's own
# time counts), and what `pai-sim run` starts with.
SCENES = {
    "line": dict(file="line.scene", at="10:00", speed=1, run=("--brain",)),
    "posture": dict(file="posture.scene", at="10:00", speed=1, run=("--brain",)),
    "reminder": dict(file="reminder.scene", at="10:00", speed=1, run=LOOP),
    "reminder-stalled": dict(file="reminder-stalled.scene", at="10:00", speed=1,
                             run=LOOP + ("--mind-script", STALLED)),
    "reminder-asked": dict(file="reminder-asked.scene", at="10:00", speed=1,
                           run=(*LOOP, "--lamp-speaks", "--mind-script", REMINDER_ASKED)),
    "asked-at-a-pause": dict(file="asked-at-a-pause.scene", at="10:00", speed=1,
                             run=(*LOOP, "--lamp-speaks", "--mind-script", ASKED_AT_A_PAUSE)),
    "need-as-it-rings": dict(file="need-as-it-rings.scene", at="10:00", speed=1,
                             run=(*LOOP, "--lamp-speaks", "--mind-script", NEED_AS_IT_RINGS)),
    "need-and-a-call": dict(file="need-and-a-call.scene", at="10:00", speed=1,
                            run=(*LOOP, "--lamp-speaks", "--mind-script", NEED_AS_IT_RINGS)),
    "light-at-its-lowest": dict(file="light-at-its-lowest.scene", at="10:00", speed=1,
                                run=("--brain", "--mind-script", LIGHT_AT_ITS_LOWEST,
                                     "--asked-script", os.path.join(SCENE_FILES, "light-at-its-lowest.asked.json"))),
    "asked-while-writing": dict(file="asked-while-writing.scene", at="10:00", speed=1,
                                run=LOOP + ("--mind-script", ASKED_WHILE_WRITING)),
    "task": dict(file="task.scene", at="10:00", speed=1,
                 run=("--brain", "--tasks", "--mind-script", TASK_MODEL)),
    "task-write": dict(file="task-write.scene", at="10:00", speed=1,
                       run=("--brain", "--tasks", "--mind-script", TASK_WRITE)),
    "task-plan": dict(file="task-plan.scene", at="10:00", speed=1,
                      run=("--brain", "--tasks", "--mind-script", TASK_PLAN)),
    "task-stop": dict(file="task-stop.scene", at="10:00", speed=1,
                      run=("--brain", "--tasks", "--tasks-for", "60", "--mind-script", TASK_STOP_MODEL)),
    "task-stop-late": dict(file="task-stop-late.scene", at="10:00", speed=1,
                           run=("--brain", "--tasks", "--tasks-for", "60", "--tasks-stop-after", "10",
                                "--mind-script", TASK_STOP_LATE)),
    "task-two": dict(file="task-two.scene", at="10:00", speed=1,
                     run=("--brain", "--tasks", "--tasks-for", "60", "--mind-script", TASK_TWO)),
    "task-waits": dict(file="task-waits.scene", at="10:00", speed=1,
                       run=("--brain", "--tasks", "--tasks-in-turn", "--tasks-for", "30", "--mind-script",
                            os.path.join(SCENE_FILES, "task-waits.model.json"))),
    "task-waits-stopped": dict(file="task-waits-stopped.scene", at="10:00", speed=1,
                               run=("--brain", "--tasks", "--tasks-in-turn", "--tasks-for", "45", "--mind-script",
                                    os.path.join(SCENE_FILES, "task-waits-stopped.model.json"))),
    "task-waits-next": dict(file="task-waits-next.scene", at="10:00", speed=1,
                            run=("--brain", "--tasks", "--tasks-in-turn", "--tasks-for", "45", "--mind-script",
                                 os.path.join(SCENE_FILES, "task-waits-next.model.json"))),
    "task-both": dict(file="task-both.scene", at="10:00", speed=1,
                      run=("--brain", "--tasks", "--tasks-for", "30", "--mind-script",
                           os.path.join(SCENE_FILES, "task-waits.model.json"))),
    "task-fails": dict(file="task-fails.scene", at="10:00", speed=1,
                       run=("--brain", "--tasks", "--tasks-for", "10", "--tasks-fail", "--mind-script", TASK_FAILS)),
    "task-long": dict(file="task-long.scene", at="10:00", speed=1,
                      run=("--brain", "--tasks", "--tasks-for", "10", "--tasks-answer", TASK_LONG_ANSWER,
                           "--mind-script", TASK_LONG)),
    "task-long-talk": dict(file="task-long-talk.scene", at="10:00", speed=1,
                           run=("--brain", "--tasks", "--tasks-for", "10", "--tasks-answer", TASK_LONG_ANSWER,
                                "--mind-script", TASK_LONG_TALK)),
    "task-long-cut": dict(file="task-long-cut.scene", at="10:00", speed=1,
                          run=("--brain", "--tasks", "--tasks-for", "10", "--tasks-answer", TASK_LONG_ANSWER,
                               "--mind-script", TASK_LONG_CUT)),
    "task-long-company": dict(file="task-long-company.scene", at="10:00", speed=1,
                              run=("--brain", "--tasks", "--tasks-for", "10", "--tasks-answer", TASK_LONG_ANSWER,
                                   "--mind-script", TASK_LONG_COMPANY)),
    # The stream's flows (the Dec 22 design, piece 5): pai-thought beside the mind, its model scripted.
    "thought-step": dict(file="thought-step.scene", at="10:00", speed=1,
                         run=("--brain", "--thought-script", THOUGHT_STEP)),
    "thought-hey": dict(file="thought-hey.scene", at="10:00", speed=1, run=("--brain",)),
    "thought-cancel": dict(file="thought-cancel.scene", at="10:00", speed=1,
                           run=("--brain", "--thought-script", THOUGHT_CANCEL)),
    "thought-busy": dict(file="thought-busy.scene", at="10:00", speed=1,
                         run=("--brain", "--thought-script", THOUGHT_BUSY)),
    "thought-nonstop": dict(file="thought-nonstop.scene", at="10:00", speed=1,
                            run=("--brain", "--thought-script", THOUGHT_NONSTOP)),
    # Speed 5, not 10: at 10 a loaded 4-core runner misses `aim-each-look` (runs 3 and 5), not the stream.
    "thought-summary": dict(file="thought-summary.scene", at="10:00", speed=5, run=("--brain", "--thought-script", THOUGHT_SUMMARY)),
    "thought-talk": dict(file="thought-talk.scene", at="10:00", speed=1,
                         run=("--brain", "--thought-script", THOUGHT_TALK)),
    # A sudden sound reaches the stream (contract 0.106).
    "thought-knock": dict(file="thought-knock.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_KNOCK)),
    # With `--settings` it has the yes to what its eyes see people do: else nobody tells it that he yawns.
    "thought-tools": dict(file="thought-tools.scene", at="10:00", speed=1, run=("--brain", "--settings", "--thought-script", THOUGHT_TOOLS)),
    "thought-look-stays": dict(file="thought-look-stays.scene", at="10:00", speed=1,
                               run=("--brain", "--settings", "--thought-script", THOUGHT_LOOK_STAYS)),
    "thought-lets-go": dict(file="thought-lets-go.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_LETS_GO)),
    "thought-finds-thing": dict(file="thought-finds-thing.scene", at="10:00", speed=1,
                                run=("--brain", "--thought-script", THOUGHT_FINDS_THING)),
    "thought-acts-first": dict(file="thought-acts-first.scene", at="10:00", speed=1,
                               run=("--brain", "--thought-script", THOUGHT_ACTS_FIRST)),
    "thought-theirs-first": dict(file="thought-theirs-first.scene", at="10:00", speed=1,
                                 run=("--brain", "--thought-script", THOUGHT_THEIRS_FIRST)),
    # The seams between programs (the product owner's stage 1, 24 Dec): each fails until its seam holds.
    # The repeat, held by the programs (the PM's c8030143274 on #12831): what a model is sent grows by what happened.
    "repeat-focus": dict(file="repeat-focus.scene", at="10:00", speed=1,
                         run=LOOP + ("--thought-script", REPEAT_FOCUS, "--mind-script", SEAM_FOCUS_MIND)),
    "repeat-quiet": dict(file="repeat-quiet.scene", at="10:00", speed=10, run=("--brain", "--thought-script", REPEAT_QUIET)),
    "repeat-long": dict(file="repeat-long.scene", at="10:00", speed=5,
                        run=("--brain", "--thought-script", REPEAT_QUIET, "--mind-script", REPEAT_LONG)),
    "seam-looks-line": dict(file="seam-looks-line.scene", at="10:00", speed=1,
                            run=LOOP + ("--thought-script", SEAM_LOOKS_THOUGHT)),
    "come-and-go": dict(file="come-and-go.scene", at="10:00", speed=1, run=COME_AND_GO),
    "come-back": dict(file="come-back.scene", at="10:00", speed=1, owner="Ana", run=COME_BACK),
    # The same with three skills their owner had turned off on 29751: two went into the thinking, one into another skill.
    "come-back-off": dict(file="come-back.scene", at="10:00", speed=1, owner="Ana", off=("music-sway", "sit-back", "welcome-back"), run=COME_BACK),
    "come-back-told": dict(file="come-back-told.scene", at="10:00", speed=1, owner="Ana", run=COME_BACK_TOLD),
    "once-back": dict(file="once-back.scene", at="10:00", speed=1, owner="Ana", run=COME_BACK_TOLD),
    "once-music": dict(file="once-music.scene", at="10:00", speed=1, owner="Ana", run=ONCE_MUSIC),
    "once-away": dict(file="once-away.scene", at="10:00", speed=1, owner="Ana", run=ONCE_AWAY),
    "once-thing": dict(file="once-thing.scene", at="10:00", speed=1, owner="Ana", run=ONCE_THING),
    "photo-question": dict(file="photo-question.scene", at="10:00", speed=1, run=PHOTO_QUESTION),
    "who-set-up": dict(file="who-set-up.scene", at="10:00", speed=1, run=WHO_SET_UP),
    # #13088 row 4: a name told one day, known the next morning, and another visitor's kept apart.
    "known-next-morning": dict(file="known-next-morning.scene", at="10:00", speed=1, run=KNOWN_NEXT_MORNING),
    "skill-yes": dict(file="skill-yes.scene", at="10:00", speed=1, owner="Lan", skill="photo-booth", run=SKILL_YES),
    "photo-cut": dict(file="photo-cut.scene", at="10:00", speed=1, run=PHOTO_CUT),
    "photo-other-yes": dict(file="photo-other-yes.scene", at="10:00", speed=1, run=PHOTO_OTHER_YES),
    "thought-hello-waits": dict(file="thought-hello-waits.scene", at="10:00", speed=1,
                                run=("--brain", "--mind-script", os.path.join(SCENE_FILES, "thought-hello-waits.model.json"),
                                     "--thought-script", os.path.join(SCENE_FILES, "thought-hello-waits.thought.json"))),
    "mind-arrives": dict(file="mind-arrives.scene", at="10:00", speed=1,
                         run=("--brain", "--mind-script", MIND_ARRIVES, "--thought-script", MIND_ARRIVES_THOUGHT)),
    "mind-bang": dict(file="mind-bang.scene", at="10:00", speed=1,
                      run=("--brain", "--mind-script", MIND_BANG, "--thought-script", MIND_BANG_THOUGHT)),
    "mind-both-know": dict(file="mind-both-know.scene", at="10:00", speed=1,
                           run=LOOP + ("--mind-script", MIND_BOTH, "--thought-script", MIND_BOTH_THOUGHT)),
    "mind-quiet-talk": dict(file="mind-quiet-talk.scene", at="10:00", speed=1,
                            run=("--brain", "--mind-script", MIND_ARRIVES, "--thought-script", MIND_QUIET_THOUGHT)),
    "idle-sitting": dict(file="idle-sitting.scene", at="10:00", speed=1,
                         run=LOOP + ("--thought-script", SEAM_LOOKS_THOUGHT)),
    "idle-feeling": dict(file="idle-feeling.scene", at="10:00", speed=1,
                         run=LOOP + ("--thought-script", IDLE_FEELING_THOUGHT)),
    "idle-shift": dict(file="idle-shift.scene", at="10:00", speed=1, run=LOOP + ("--thought-script", IDLE_SHIFT_THOUGHT)),
    "seam-one-giver": dict(file="seam-one-giver.scene", at="10:00", speed=1,
                           run=LOOP + ("--mind-script", SEAM_GIVER_MIND, "--thought-script", SEAM_GIVER_THOUGHT)),
    "seam-one-judge": dict(file="seam-one-judge.scene", at="10:00", speed=1, run=("--brain", "--mind-script", SEAM_JUDGE_MIND)),
    "seam-asked-stop": dict(file="seam-asked-stop.scene", at="10:00", speed=1,
                            run=("--brain", "--thought-script", SEAM_STOP_THOUGHT, "--mind-script", SEAM_STOP_MIND)),
    "seam-answer-waits": dict(file="seam-answer-waits.scene", at="10:00", speed=1,
                              run=("--brain", "--thought-script", SEAM_WAITS_THOUGHT, "--mind-script", SEAM_WAITS_MIND,
                                   "--asked-script", ASKED_MEETING)),
    "seam-tap-stop": dict(file="seam-tap-stop.scene", at="10:00", speed=1,
                          run=("--brain", "--mind-script", os.path.join(SCENE_FILES, "seam-tap-stop.model.json"),
                               "--asked-script", os.path.join(SCENE_FILES, "seam-tap-stop.asked.json"))),
    "seam-stop-waits": dict(file="seam-stop-waits.scene", at="10:00", speed=1,
                            run=("--brain", "--thought-script", SEAM_WAITS_THOUGHT, "--mind-script", SEAM_WAITS_MIND,
                                 "--asked-script", ASKED_MEETING)),
    "seam-sight-age": dict(file="seam-sight-age.scene", at="10:00", speed=1,
                           run=("--brain", "--thought-script", SEAM_AGE_THOUGHT, "--mind-script", SEAM_AGE_MIND)),
    "seam-nobody-told": dict(file="seam-nobody-told.scene", at="10:00", speed=1,
                             run=("--brain", "--thought-script", SEAM_NOBODY_THOUGHT, "--mind-script", SEAM_NOBODY_MIND)),
    # The lamp stands and folds because it chose to (contract 0.119), and folds when nobody can choose.
    "seam-stand-fold": dict(file="seam-stand-fold.scene", at="10:00", speed=1,
                            run=("--kit", "--brain", "--thought-script", SEAM_FOLD_THOUGHT, "--mind-script", SEAM_FOLD_MIND)),
    # The one record of what the lamp does and why (contract 0.124), read from memory's own folder.
    "seam-need-focus": dict(file="seam-need-focus.scene", at="10:00", speed=1,
                            run=LOOP + ("--thought-script", SEAM_FOCUS_THOUGHT, "--mind-script", SEAM_FOCUS_MIND)),
    # A line for the lamp that the talk answers, and the thinking wanted to answer too: its wish is left out, and it is told why.
    # Made from a number (made-scene.py), for a count: `--seed` says which.
    "made-timers": dict(made="timers", at="10:00", speed=1, run=LOOP),
    "made-stories": dict(made="stories", at="10:00", speed=1, run=LOOP),
    "made-arrivals": dict(made="arrivals", at="10:00", speed=1, run=LOOP),
    "made-returns": dict(made="returns", at="10:00", speed=1, owner="Ana", run=LOOP),
    "made-timers-steps": dict(made="timers-steps", at="10:00", speed=1, run=LOOP),
    "made-reminders": dict(made="reminders", at="10:00", speed=1, run=LOOP),
    "made-mutes": dict(made="mutes", at="10:00", speed=1, run=LOOP),
    "made-asleep": dict(made="asleep", at="10:00", speed=1, run=LOOP),
    "made-updates": dict(made="updates", at="10:00", speed=1, run=LOOP),
    "made-promises": dict(made="promises", at="10:00", speed=1, run=LOOP + ("--tasks",)),
    "made-timers-whole": dict(made="timers-whole", at="10:00", speed=1, run=LOOP),
    "made-timers-prompt": dict(made="timers-prompt", at="10:00", speed=1, run=LOOP),
    "made-timers-pairs": dict(made="timers-pairs", at="10:00", speed=1, run=LOOP),
    "made-timers-restarted": dict(made="timers-restarted", at="10:00", speed=1, run=LOOP),
    "made-forgets-restarted": dict(made="forgets-restarted", at="10:00", speed=1, record=True, pages=True,
                                   run=LOOP + ("--thought-script", SEAM_NOBODY_THOUGHT)),
    "made-forgets-nothing": dict(made="forgets-nothing", at="10:00", speed=1, record=True, pages=True, run=LOOP),
    "made-gate": dict(made="gate", at="10:00", speed=1, run=LOOP),
    "made-settings": dict(made="settings", at="10:00", speed=1, run=LOOP + ("--tasks", "--settings", "--setup-helper")),
    "made-settings-more": dict(made="settings-more", at="10:00", speed=1, run=LOOP + ("--tasks", "--settings", "--setup-helper")),
    "made-wishes": dict(made="wishes", at="10:00", speed=1, run=LOOP),
    "made-new-lamp": dict(made="new-lamp", at="10:00", speed=1, run=("--brain", "--new")),
    # The skills of its cases, beside those every lamp has, as if their owner had put them on.
    # One program killed and not started again: what a home still has without it. The number says which (made-scene.py, ONE_GONE).
    # The world gone for a while between what they say and a question about it (made-scene.py, WORLD_GONE).
    # Whoever looks at it, smiles at it or comes back is answered, also after half an hour of silence.
    "glances": dict(file="glances.scene", at="10:00", speed=1, record=True,
                    run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances.thought.json"))),
    "glances-again": dict(file="glances-again.scene", at="10:00", speed=1, record=True,
        run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances-again.thought.json"))),
    "glances-after-talk": dict(file="glances-after-talk.scene", at="10:00", speed=1, record=True,
        run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances-after-talk.thought.json"))),
    "glances-quiet": dict(file="glances-quiet.scene", at="10:00", speed=1, record=True,
                          run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances-quiet.thought.json"))),
    "glances-while-talking": dict(file="glances-while-talking.scene", at="10:00", speed=1, record=True,
                                  run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances-while-talking.thought.json"))),
    "glances-between": dict(file="glances-between.scene", at="10:00", speed=1, record=True,
                            run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "glances-between.thought.json"))),
    # Its worst moments to end, by the number, and none of what it had taken in is lost.
    "made-world-anew": dict(made="world-anew", at="10:00", speed=1, record=True, run=(*LOOP, "--lamp-speaks")),
    "made-world-gap": dict(made="world-gap", at="10:00", speed=1, run=LOOP),
    "made-one-gone": dict(made="one-gone", at="10:00", speed=1, run=LOOP + ("--tasks", "--settings")),
    "made-moments": dict(made="moments", at="10:00", speed=1, run=LOOP + ("--settings",)),
    "made-room": dict(made="room", at="10:00", speed=1, run=LOOP),
    "made-room-night": dict(made="room", at="02:10", speed=1, run=LOOP),
    # Stuffy, dusty and smoky air, each by the sensor's word alone.
    "made-airs": dict(made="airs", at="10:00", speed=1, installs=True, run=LOOP),
    "made-skills": dict(made="skills", at="10:00", speed=1, installs=True, run=LOOP),
    "made-skill-lines": dict(made="skill-lines", at="10:00", speed=1, skill=("short-break", "pan-watch", "tea-time"), run=LOOP),
    "made-touches": dict(made="touches", at="10:00", speed=1, run=LOOP),
    "made-slide": dict(made="slides", at="10:00", speed=1, run=LOOP),
    "made-company": dict(made="company", at="10:00", speed=1, owner="Ana", run=LOOP),
    "made-stops": dict(made="stops", at="10:00", speed=1, run=LOOP),
    "made-beside": dict(made="beside", at="10:00", speed=1, run=LOOP),
    "made-unnamed": dict(made="unnamed", at="10:00", speed=1, run=LOOP),
    "made-forgets": dict(made="forgets", at="10:00", speed=1, record=True, run=LOOP + ("--thought-script", SEAM_NOBODY_THOUGHT)),
    "made-forgets-more": dict(made="forgets-more", at="10:00", speed=1, record=True, pages=True, run=LOOP + ("--thought-script", SEAM_NOBODY_THOUGHT)),
    "power-gone": dict(file="power-gone.scene", before="power-gone-before.scene", at="10:00", speed=1,
                       run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "power-gone.model.json"))),
    "setting-not-kept": dict(file="setting-not-kept.scene", at="10:00", speed=1,
                             run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "setting-not-kept.model.json"))),
    "model-gone": dict(file="model-gone.scene", at="10:00", speed=1,
                       run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "model-gone.model.json"),
                                   "--thought-script", os.path.join(SCENE_FILES, "model-gone.thought.json"))),
    "seam-wish-left": dict(file="seam-wish-left.scene", at="10:00", speed=1,
                           run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "seam-wish-left.model.json"),
                                       "--thought-script", os.path.join(SCENE_FILES, "seam-wish-left.thought.json"))),
    "seam-same-ask": dict(file="seam-same-ask.scene", at="10:00", speed=1,
                          run=LOOP + ("--thought-script", SEAM_SAME_THOUGHT, "--mind-script", SEAM_SAME_MIND)),
    "seam-forget": dict(file="seam-forget.scene", at="10:00", speed=1, record=True,
                        run=LOOP + ("--mind-script", SEAM_FORGET_MIND, "--thought-script", SEAM_NOBODY_THOUGHT)),
    # Everything about somebody it knows, forgotten once they said yes to its question (contract 0.297).
    "forget-everything": dict(file="forget-everything.scene", at="10:00", speed=1, record=True,
                              run=LOOP + ("--mind-script", FORGET_ALL_MIND, "--thought-script", SEAM_NOBODY_THOUGHT)),
    "forget-everything-anew": dict(file="forget-everything-anew.scene", at="10:00", speed=1, record=True,
                              run=LOOP + ("--mind-script", FORGET_ALL_MIND, "--thought-script", SEAM_NOBODY_THOUGHT)),
    "forget-everything-meanwhile": dict(file="forget-everything-meanwhile.scene", at="10:00", speed=1, record=True,
                              run=LOOP + ("--mind-script", FORGET_ALL_MIND, "--thought-script", SEAM_NOBODY_THOUGHT)),
    # It asks before it folds up to turn itself off (contract 0.320). Nobody is there to turn it off, so it says that it couldn't.
    # The owner's word on the skills (27 Dec): two of them whole, with the model that picks them scripted.
    "skill-light-scenes": dict(file="skill-light-scenes.scene", at="10:00", speed=1,
                               run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "skill-light-scenes.model.json"), "--thought-script", SEAM_NOBODY_THOUGHT)),
    "skill-point-light": dict(file="skill-point-light.scene", at="10:00", speed=1,
                              run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "skill-point-light.model.json"), "--thought-script", SEAM_NOBODY_THOUGHT)),
    "skill-light-out": dict(file="skill-light-out.scene", at="10:00", speed=1, puts_on=("light-out",),
                            run=LOOP + ("--mind-script", os.path.join(SCENE_FILES, "skill-light-out.model.json"),
                                        "--thought-script", os.path.join(SCENE_FILES, "skill-light-out.thought.json"))),
    "unplug-asks": dict(file="unplug-asks.scene", at="10:00", speed=1, env={"PAI_UNPLUG": "on", "PAI_UNPLUG_OFF_SOCKET": "/nowhere/change.sock"},
                        run=LOOP + ("--mind-script", UNPLUG_MIND, "--thought-script", SEAM_NOBODY_THOUGHT)),
    # What it remembers is recalled, put right by its number, and forgotten (contract 0.239).
    # Just after midnight, so that it's the computer's day too: the memory keeps its pages by that one, and until ten the last 10:00 is yesterday's.
    "memory-put-right": dict(file="memory-put-right.scene", at="00:05", speed=1, record=True,
                             run=LOOP + ("--mind-script", MEMORY_RIGHT_MIND, "--thought-script", THOUGHT_NOTE)),
    # What he asks of the lamp from now on is kept, told to the talk and the stream, and taken back (contract 0.263).
    "asked-from-then-on": dict(file="asked-from-then-on.scene", at="10:00", speed=1, record=True,
                               run=LOOP + ("--mind-script", ASKED_MIND, "--thought-script", THOUGHT_NOTE)),
    "asked-from-then-on-anew": dict(file="asked-from-then-on-anew.scene", at="10:00", speed=1, record=True,
                               run=LOOP + ("--mind-script", ASKED_MIND, "--thought-script", THOUGHT_NOTE)),
    # Words of self-harm that no voice marked are found by the mind, which says the line with a place to turn (0.186).
    "words-of-harm": dict(file="words-of-harm.scene", at="10:00", speed=1, record=True,
                          run=LOOP + ("--mind-script", HARM_MIND, "--thought-script", THOUGHT_NOTE)),
    "seam-record": dict(file="seam-record.scene", at="10:00", speed=1, record=True,
                        run=LOOP + ("--mind-script", SEAM_ENDS_MIND, "--thought-script", SEAM_ENDS_THOUGHT)),
    # Work the lamp offers by itself waits for his yes, and starts on it (contract 0.109).
    "seam-mind-anew": dict(file="seam-mind-anew.scene", at="10:00", speed=1,
                           run=LOOP + ("--tasks", "--mind-script", SEAM_ANEW_MIND, "--thought-script", SEAM_OFFER_THOUGHT)),
    "seam-offer-yes": dict(file="seam-offer-yes.scene", at="10:00", speed=1,
                           run=LOOP + ("--tasks", "--mind-script", SEAM_OFFER_MIND, "--thought-script", SEAM_OFFER_THOUGHT)),
    "seam-asks-end": dict(file="seam-asks-end.scene", at="10:00", speed=1,
                          run=LOOP + ("--mind-script", SEAM_ENDS_MIND, "--thought-script", SEAM_ENDS_THOUGHT)),
    # Alone, the looks round the room its model chooses are seen: left, right, up and down.
    "thought-looks-alone": dict(file="thought-looks-alone.scene", at="10:00", speed=1,
                                run=("--brain", "--thought-script", THOUGHT_LOOKS_ALONE)),
    # The head turns to who begins a line, before its words (the living lamp, contract 0.142).
    "act-dance": dict(file="act-dance.scene", at="10:00", speed=1, run=("--brain", "--mind-script", ACT_DANCE)),
    # The same, and the body looks to who called before the dance begins, as on a lamp.
    "act-dance-called": dict(file="act-dance-called.scene", at="10:00", speed=1, run=("--brain", "--called-looks", "--mind-script", ACT_DANCE)),
    "answer-noise": dict(file="answer-noise.scene", at="10:00", speed=1, run=ANSWER_NOISE),
    "act-two-marks": dict(file="act-two-marks.scene", at="10:00", speed=1, run=ACT_TWO_MARKS),
    "act-nod-called": dict(file="act-nod-called.scene", at="10:00", speed=1, run=ACT_NOD_CALLED),
    "act-dance-stop": dict(file="act-dance-stop.scene", at="10:00", speed=1, run=("--brain", "--mind-script", ACT_DANCE)),
    # A hand on the base stops what moves it: an asked dance, and a peek of its own.
    "hand-dance": dict(file="hand-dance.scene", at="10:00", speed=1, run=("--brain", "--mind-script", ACT_DANCE)),
    "hand-own-move": dict(file="hand-own-move.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_CURIOUS)),
    "act-dance-wait": dict(file="act-dance-wait.scene", at="10:00", speed=1, run=("--brain", "--mind-script", ACT_DANCE_WAIT)),
    "go-on-after-wait": dict(file="go-on-after-wait.scene", at="10:00", speed=1, run=("--brain", "--mind-script", GO_ON_AFTER_WAIT,
                                                                                         "--asked-script", os.path.join(SCENE_FILES, "go-on-after-wait.asked.json"))),
    "act-asks-doing": dict(file="act-asks-doing.scene", at="10:00", speed=1, run=("--brain", "--mind-script", ACT_ASKS_DOING)),
    "act-added": dict(file="act-added.scene", at="10:00", speed=1, beside=("act-added.py", "bow_twice.py"), run=("--brain", "--mind-script", ACT_ADDED)),
    **{name: dict(file=f"{name}.scene", at="10:00", speed=1, beside=ACT_SOUNDS_MOVES, run=ACT_SOUNDS)
       for name in ("act-sounds", "act-sounds-talk", "act-sounds-stop")},
    "skill-dance": dict(file="skill-dance.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=SKILL_DANCE),
    "skill-dance-stop": dict(file="skill-dance-stop.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=SKILL_DANCE),
    "skill-dance-mind-gone": dict(file="skill-dance-mind-gone.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=SKILL_DANCE),
    "skill-start": dict(file="skill-start.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=SKILL_START),
    "skill-start-stop": dict(file="skill-start-stop.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=SKILL_START),
    "skill-look": dict(file="skill-look.scene", at="10:00", speed=1, beside=SKILL_LOOK_MOVES, run=SKILL_LOOK),
    "cut-then-go-on": dict(file="cut-then-go-on.scene", at="10:00", speed=1, run=("--brain", "--mind-script", CUT_THEN_GO_ON)),
    "living-heard": dict(file="living-heard.scene", at="10:00", speed=1, run=("--brain", "--thought-script", LIVING_HEARD)),
    # How the lamp's own moves ended and what he said over one: the stream is told of each.
    "thought-learned": dict(file="thought-learned.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_LEARNED)),
    # A laugh marked in the lamp's own words plays (`voice/phrase`, contract 0.94 and 0.96).
    "first-joke": dict(file="first-joke.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_JOKE)),
    # A laugh in the room reaches the stream (the Dec 22 build, piece 16).
    "thought-laugh": dict(file="thought-laugh.scene", at="10:00", speed=1, run=("--brain",)),
    # A note's whole path (piece 13): memory beside the lamp (`--full`), yesterday's page put in its folder first.
    "thought-note": dict(file="thought-note.scene", at="10:00", speed=1,
                         run=LOOP + ("--thought-script", THOUGHT_NOTE), pages=True),
    "thought-pale": dict(file="thought-pale.scene", at="10:00", speed=1,
                         run=LOOP + ("--thought-script", os.path.join(SCENE_FILES, "thought-pale.thought.json"))),
    # A skill that fits somebody who came back, picked by the stream; `--kit` for the skills.
    "thought-welcome": dict(file="thought-welcome.scene", at="10:00", speed=1,
                            run=LOOP + ("--thought-script", THOUGHT_WELCOME,
                                        "--mind-script", os.path.join(SCENE_FILES, "thought-welcome.model.json"),
                                        "--asked-script", os.path.join(SCENE_FILES, "thought-welcome.asked.json"))),
    # The first minute (the product owner's bar, 23 Dec), on the stream's virtual lamp.
    "first-arrival": dict(file="first-arrival.scene", at="10:00", speed=1, run=("--brain",)),
    "first-arrival-awake": dict(file="first-arrival-awake.scene", at="10:00", speed=1, run=("--brain",)),
    # A lamp nobody has talked with yet: the real `pai-setup meeting` beside it (contract 0.212).
    "new-lamp": dict(file="new-lamp.scene", at="10:00", speed=1, run=("--brain", "--new")),
    "new-lamp-restarted": dict(file="new-lamp-restarted.scene", at="10:00", speed=1,
                               run=("--brain", "--new", "--met", os.path.join(SCENE_FILES, "new-lamp-restarted.met.json"))),
    "yours-later": dict(file="yours-later.scene", at="10:00", speed=1, run=LOOP + ("--settings", "--mind-script", YOURS_LATER)),
    "due-no-model": dict(file="due-no-model.scene", at="10:00", speed=1, run=LOOP + ("--settings", "--mind-script", DUE_NO_MODEL, "--asked-script", os.path.join(SCENE_FILES, "due-no-model.asked.json"))),
    "rings-on-the-phone": dict(file="rings-on-the-phone.scene", at="10:00", speed=1,
                               run=LOOP + ("--settings", "--mind-script", os.path.join(SCENE_FILES, "rings-on-the-phone.model.json"))),
    "held-at-the-last": dict(file="held-at-the-last.scene", at="10:00", speed=1,
                             run=LOOP + ("--settings", "--mind-script", os.path.join(SCENE_FILES, "held-at-the-last.model.json"))),
    "news-on-the-phone": dict(file="news-on-the-phone.scene", at="10:00", speed=1,
                              run=LOOP + ("--settings", "--tasks", "--tasks-for", "25", "--mind-script", os.path.join(SCENE_FILES, "news-on-the-phone.model.json"),
                                          "--thought-script", os.path.join(SCENE_FILES, "news-on-the-phone.thought.json"))),
    "settings": dict(file="settings.scene", at="10:00", speed=1, run=("--brain", "--settings", "--mind-script", SETTINGS)),
    "first-look": dict(file="first-look.scene", at="10:00", speed=1, run=("--brain",)),
    "first-minute": dict(file="first-minute.scene", at="10:00", speed=1, run=LOOP + ("--new", "--thought-script", FIRST_MINUTE, "--mind-script", os.path.join(SCENE_FILES, "first-minute.model.json"))),
    "first-minute-there": dict(file="first-minute-there.scene", at="10:00", speed=1, run=LOOP + ("--new", "--thought-script", FIRST_MINUTE, "--mind-script", os.path.join(SCENE_FILES, "first-minute.model.json"))),
    "first-hey": dict(file="first-hey.scene", at="10:00", speed=1, run=("--brain",)),
    "first-stop": dict(file="first-stop.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_STOP)),
    "first-unnamed": dict(file="first-unnamed.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_UNNAMED)),
    # Two people talking to each other: a glance, no butting in (the PM's seven scenes, row 4).
    "first-two-talking": dict(file="first-two-talking.scene", at="10:00", speed=1,
                              run=("--brain", "--thought-script", FIRST_TWO_TALKING)),
    # Two at the desk, both in view: one goes, both are lost for a moment, one of them calls.
    "two-one-goes": dict(file="two-one-goes.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_TWO_TALKING)),
    "two-both-lost": dict(file="two-both-lost.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_TWO_TALKING)),
    "two-first-goes": dict(file="two-first-goes.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_TWO_TALKING)),
    "two-second-calls": dict(file="two-second-calls.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_TWO_TALKING)),
    "two-talk-one-calls": dict(file="two-talk-one-calls.scene", at="10:00", speed=1, run=LOOP + ("--thought-script", FIRST_TWO_TALKING)),
    "first-faced": dict(file="first-faced.scene", at="10:00", speed=1, run=("--brain", "--thought-script", FIRST_FACED, "--asked-script", ASKED_FACED)),
    "first-rest": dict(file="first-rest.scene", at="10:00", speed=10, run=("--brain",)),
    "sleep-afternoon": dict(file="sleep-quiet.scene", at="14:00", speed=10, run=("--brain",)),
    "sleep-night": dict(file="sleep-quiet.scene", at="23:00", speed=10, run=("--brain",)),
    "sleep-wakes": dict(file="sleep-wakes.scene", at="14:00", speed=10, run=("--brain",)),
    "sleep-muted": dict(file="sleep-muted.scene", at="14:00", speed=10, run=("--brain",)),
    "told-to-sleep": dict(file="told-to-sleep.scene", at="10:00", speed=1, run=("--brain", "--mind-script", TOLD_TO_SLEEP)),
    "slide-sleeps": dict(file="slide-sleeps.scene", at="10:00", speed=1, run=("--brain", "--mind-script", SLIDE_SLEEPS)),
    "asleep-called-off": dict(file="asleep-called-off.scene", at="10:00", speed=1,
                              run=(*LOOP, "--mind-script", ASLEEP_CALLED_OFF,
                                   "--asked-script", os.path.join(SCENE_FILES, "asleep-called-off.asked.json"))),
    "sleeps-and-rings": dict(file="sleeps-and-rings.scene", at="10:00", speed=1,
                             run=(*LOOP, "--mind-script", SLEEPS_AND_RINGS)),
    "night-rest": dict(file="night-rest.scene", at="23:00", speed=1,
                       run=(*LOOP, "--mind-script", SLEEPS_AND_RINGS, "--thought-script", NIGHT_REST_THOUGHT)),
    "story-due": dict(file="story-due.scene", at="10:00", speed=1, run=(*LOOP, "--mind-script", STORY_DUE)),
    "story-talked-into": dict(file="story-talked-into.scene", at="10:00", speed=1,
                              run=(*LOOP, "--lamp-speaks", "--mind-script", STORY_TALKED_INTO)),
    "slide-waits": dict(file="slide-waits.scene", at="10:00", speed=1, run=(*LOOP, "--mind-script", SLIDE_WAITS)),
    "see-says": dict(file="see-says.scene", at="10:00", speed=1, run=("--brain", "--mind-script", SEE_SAYS)),
    "see-unwatched": dict(file="see-unwatched.scene", at="10:00", speed=1, run=("--brain", "--settings", "--mind-script", SEE_UNWATCHED)),
    "slide-look": dict(file="slide-look.scene", at="10:00", speed=1, run=("--brain", "--mind-script", SLIDE_LOOK)),
    "slide-job": dict(file="slide-job.scene", at="10:00", speed=1,
                      run=("--brain", "--tasks", "--tasks-for", "15", "--mind-script", SLIDE_JOB)),
    "alone-awake": dict(file="alone-awake.scene", at="14:00", speed=10, run=("--brain", "--thought-script", os.path.join(SCENE_FILES, "alone-awake.thought.json"))),
    "act-rank": dict(file="act-rank.scene", at="10:00", speed=1, run=("--brain", "--thought-script", ACT_RANK)),
    "first-pause": dict(file="first-pause.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_PAUSE)),
    "first-hold-silent": dict(file="first-hold-silent.scene", at="10:00", speed=1,
                              run=("--brain", "--mind-script", FIRST_PAUSE, "--thought-script", THOUGHT_NONSTOP)),
    "first-hold-wait": dict(file="first-hold-wait.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_PAUSE)),
    "first-hold-stop": dict(file="first-hold-stop.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_STOP)),
    "first-hold-new-wish": dict(file="first-hold-new-wish.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_STOP)),
    "thought-mood": dict(file="thought-mood.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_MOOD)),
    "first-stop-word": dict(file="first-stop-word.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_STOP)),
    "thought-said": dict(file="thought-said.scene", at="10:00", speed=1, run=("--brain", "--mind-script", THOUGHT_SAID)),
    "thought-curious": dict(file="thought-curious.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_CURIOUS)),
    "thought-v1-moves": dict(file="thought-v1-moves.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_V1_MOVES)),
    "thought-saw": dict(file="thought-saw.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_SAW)),
    "split-hey": dict(file="split-hey.scene", at="10:00", speed=1, run=("--brain",)),
    "split-reply": dict(file="split-reply.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_TALK, "--mind-script", THOUGHT_REPLY)),
    "split-unnamed": dict(file="split-unnamed.scene", at="10:00", speed=1, run=("--brain",)),
    "split-room": dict(file="split-room.scene", at="10:00", speed=1, run=("--brain",)),
    "split-long": dict(file="split-long.scene", at="10:00", speed=1, run=("--brain",)),
    "split-two": dict(file="split-two.scene", at="10:00", speed=1, run=("--brain",)),
    "split-stop": dict(file="split-stop.scene", at="10:00", speed=1, run=("--brain", "--mind-script", FIRST_PAUSE)),
    "split-conversation": dict(file="split-conversation.scene", at="10:00", speed=1, run=("--brain",)),
    "act-turns": dict(file="act-turns.scene", at="10:00", speed=1, run=("--brain", "--thought-script", ACT_TURNS)),
    "thought-feelings": dict(file="thought-feelings.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_FEELINGS)),
    "thought-skill": dict(file="thought-skill.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=THOUGHT_SKILL),
    "thought-skill-asked": dict(file="thought-skill-asked.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=THOUGHT_SKILL_ASKED),
    "thought-skill-twice": dict(file="thought-skill-twice.scene", at="10:00", speed=1, beside=SKILL_DANCE_MOVES, run=THOUGHT_SKILL_TWICE),
    "thought-feeling-acts": dict(file="thought-feeling-acts.scene", at="10:00", speed=1, run=("--brain", "--thought-script", THOUGHT_FEELING_ACTS)),
    "thought-reply": dict(file="thought-reply.scene", at="10:00", speed=1,
                          run=("--brain", "--thought-script", THOUGHT_TALK, "--mind-script", THOUGHT_REPLY)),
    # A skill's wish that found no room: it stands until it's said (`stands`) or the talk has told of it (`told`), and is asked about once (contract 0.612).
    "thought-wish-stands": dict(file="thought-wish-stands.scene", at="10:00", speed=1,
                                run=(*LOOP, "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "thought-wish-stands.model.json"),
                                     "--thought-script", os.path.join(SCENE_FILES, "thought-wish.thought.json"))),
    "thought-wish-told": dict(file="thought-wish-told.scene", at="10:00", speed=1,
                              run=(*LOOP, "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "thought-wish-told.model.json"),
                                   "--thought-script", os.path.join(SCENE_FILES, "thought-wish.thought.json"))),
    "thought-no-room": dict(file="thought-no-room.scene", at="10:00", speed=1,
                            run=(*LOOP, "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "thought-no-room.model.json"),
                                 "--thought-script", os.path.join(SCENE_FILES, "thought-no-room.thought.json"))),
    # When the thinking asks its model (#13196, 30 December, the page's version 3).
    **{name: dict(file=f"{of}.scene", at="10:00", speed=1, run=("--brain", "--thought-script", os.path.join(SCENE_FILES, f"{script}.thought.json")))
       for name, of, script in (("door-hand", "door-hand", "door"), ("door-pat", "door-pat", "door"), ("door-still", "door-still", "door"),
                                ("door-said", "door-said", "door-said"), ("door-hour", "door-hour", "door-hour"),
                                ("door-anew", "door-anew", "door-hour"), ("door-cut", "door-cut", "door-cut"))},
    "door-nod": dict(file="door-nod.scene", at="10:00", speed=1,
                     run=("--brain", "--mind-script", os.path.join(SCENE_FILES, "door-nod.model.json"),
                          "--thought-script", os.path.join(SCENE_FILES, "door-hour.thought.json"))),
    # The umbrella of `thought-no-room`: here it's counted whether the remark cost a thought to go out.
    "door-kept": dict(file="door-kept.scene", at="10:00", speed=1,
                      run=(*LOOP, "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "thought-no-room.model.json"),
                           "--thought-script", os.path.join(SCENE_FILES, "door-kept.thought.json"))),
    "door-phone": dict(file="door-phone.scene", at="10:00", speed=1,
                       run=(*LOOP, "--settings", "--lamp-speaks", "--mind-script", os.path.join(SCENE_FILES, "door-phone.model.json"),
                            "--thought-script", os.path.join(SCENE_FILES, "door-said.thought.json"),
                            "--asked-script", os.path.join(SCENE_FILES, "door-phone.asked.json"))),
    "talk-no-world": dict(file="talk-no-world.scene", at="10:00", speed=1, run=TALK_NO_WORLD),
    "talk-with-world": dict(file="talk-with-world.scene", at="10:00", speed=1, run=TALK_NO_WORLD),
    "warning-talked-into": dict(file="warning-talked-into.scene", at="10:00", speed=1, run=WARNING_TALKED_INTO),
    "thought-gave-way": dict(file="thought-gave-way.scene", at="10:00", speed=1, run=THOUGHT_GAVE_WAY),
    "thought-waited": dict(file="thought-waited.scene", at="10:00", speed=1, run=THOUGHT_WAITED),
    "thought-reply-over": dict(file="thought-reply-over.scene", at="10:00", speed=1,
                               run=("--brain", "--thought-script", THOUGHT_TALK, "--mind-script", THOUGHT_REPLY_OVER)),
}
# The scenes of the stream: their checks read its scripted model's requests too.
STREAM_SCENES = tuple(name for name in SCENES if name.startswith(("thought-", "door-", "first-", "seam-", "repeat-", "mind-", "come-", "once-", "made-forgets")) or name in ("night-rest", "sleep-wakes", "skill-light-out", "made-world-gap", "made-world-anew", "glances", "glances-between", "glances-quiet", "glances-while-talking", "glances-again", "glances-after-talk", "made-returns", "made-airs", "made-skills", "made-skill-lines", "made-moments", "made-room", "made-room-night", "asked-from-then-on", "asked-from-then-on-anew", "photo-question", "photo-cut", "photo-other-yes", "who-set-up", "known-next-morning", "skill-yes", "forget-everything", "forget-everything-anew", "forget-everything-meanwhile", "unplug-asks"))
# A Unix socket's name holds 103 bytes on a Mac, its folder's with it. The longest a lamp makes is where `pai-act` takes
# the answer of its longest-named service. Past that a part can't ask, and may say little of it: "do the work yourself"
# ended `unavailable` (26 Dec), and `pai-thought` got no picture and said "0 given" (24 Dec).
LONGEST_SOCKET = "/bus/tasks/remote_default_clear/reply/subs/rpc.4194304.0123456789abcdef.sock"
LONGEST_FOLDER = 103 - len(LONGEST_SOCKET)


class Failed(Exception):
    """The run did not work (exit 2): said in one line."""


def say(text):
    print(f"run-scene: {text}", flush=True)


def build_commands(release_dir):
    """The two builds, as argument lists: the programs, always with the sim-paths features, then the built-in skills."""
    build = ["cargo", "build", "--release", "--locked"]
    for package in PACKAGES:
        build += ["-p", package]
    build += ["--features", FEATURES]
    skills = [os.path.join(release_dir, "lamp-update"), "product-skills", "--skills",
              os.path.join(os.path.dirname(OS), "skills"), "--out", os.path.join(release_dir, "builtin-skills")]
    return build, skills


def free_ports(count, host="127.0.0.1"):
    """`count` different loopback ports nothing holds now, found by asking the system, never fixed."""
    held = []
    try:
        for _ in range(count):
            sock = socket.socket()
            sock.bind((host, 0))
            held.append(sock)
        return [sock.getsockname()[1] for sock in held]
    finally:
        for sock in held:
            sock.close()


def run_command(scene, folder, kit_port, listen_port, lamp_speaks=False):
    """`pai-sim run`'s arguments for this scene, on the ports found."""
    args = ["run", folder]
    for part in SCENES[scene]["run"]:
        args.append(f"--kit={kit_port}" if part == "--kit" else part)
    return args + ["--lamp-speaks"] * (lamp_speaks and "--lamp-speaks" not in args) + ["--listen", f"127.0.0.1:{listen_port}"]


def child_environment(release_dir):
    """The run's environment: the built programs first, and no XDG_RUNTIME_DIR, or a Linux lamp puts its bus
    under /run/user and the recorder (which reads DIR/bus) hears nothing."""
    environment = dict(os.environ)
    environment.pop("XDG_RUNTIME_DIR", None)
    environment["PATH"] = release_dir + os.pathsep + environment.get("PATH", "")
    return environment


def in_session(leader):
    """Every program that runs in the session `leader` began, itself too."""
    found = []
    for line in subprocess.run(["ps", "-A", "-o", "pid=", "-o", "stat="], capture_output=True, text=True, check=True).stdout.splitlines():
        pid, stat = line.split()[:2]
        try:
            if not stat.startswith("Z") and os.getsid(int(pid)) == leader:
                found.append(int(pid))
        except (ProcessLookupError, PermissionError):
            pass
    return found


class Pids:
    """The pids of what this run started, kept in a file of the run's folder; only these are stopped."""

    def __init__(self, folder):
        self.path = os.path.join(folder, "pids")
        self.running = {}

    def add(self, name, process):
        self.running[name] = process
        with open(self.path, "a") as out:
            out.write(f"{name} {process.pid}\n")

    def stop(self, name, wait=10.0):
        process = self.running.pop(name, None)
        if process is None:
            return
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(wait)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()

    def cut(self, name, wait=10.0):
        """As the power going: it and all it started end at once, with no word to any of them, and none is left when this returns. It was
        started in a session of its own, and `pai-sim` gives each program a group of its own in it: ended by its group alone, the old lamp's
        programs went on beside the new lamp for up to a second, and it was told of somebody who wasn't there (26 Dec, 9 plays of 30)."""
        process = self.running.pop(name)
        until = time.monotonic() + wait
        while its := in_session(process.pid):
            if time.monotonic() > until:
                raise Failed("a program outlived the power")
            for pid in its:
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            process.poll()
            time.sleep(0.01)
        process.wait()

    def stop_all(self):
        for name in list(self.running):
            self.stop(name)


def start(pids, name, command, log, environment, folder):
    with open(os.path.join(folder, log), "w") as out:
        process = subprocess.Popen(command, stdout=out, stderr=subprocess.STDOUT, env=environment,
                                   start_new_session=True)
    pids.add(name, process)
    return process


def read(folder, name):
    try:
        with open(os.path.join(folder, name), errors="replace") as handle:
            return handle.read()
    except OSError:
        return ""


RECORDER_FILE_WITHIN_S = 20


def wait_alive(process, seconds, what, folder, log):
    """Waits `seconds`, and fails if the process ends in them, with the last of its log."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if process.poll() is not None:
            tail = "".join(read(folder, log).splitlines(True)[-3:]).strip()
            raise Failed(f"{what} ended at once (exit {process.returncode}): {tail}")
        time.sleep(0.1)
    if process.poll() is not None:
        raise Failed(f"{what} ended at once (exit {process.returncode})")


def count(report):
    """(PASS, FAIL, WARN) lines of a checker's report."""
    lines = report.splitlines()
    return tuple(sum(1 for line in lines if line.startswith(word + " ")) for word in ("PASS", "FAIL", "WARN"))


def load_note(loads, cpus):
    """Words for a run on a loaded computer, or None: its timing checks (`aim-each-look`, a lapsed hold) fail for a stall
    of a few hundred milliseconds, and at ten times a scene's second is a tenth of one (8x5090 at load 29: the gate's
    hold lapsed and the hello went, 21 Dec)."""
    worst = max(loads)
    if worst * 4 <= cpus:
        return None
    return (f"the computer was loaded (load average {worst:.1f} on {cpus} cores): a timing check that fails here "
            "(aim-each-look, a lapsed hold) may be the load's, so run it again when it is quiet")


def make_folder(root, scene):
    os.makedirs(root, mode=0o700, exist_ok=True)
    # A short name, since the socket's is limited; the scene is in the folder's `scene` file.
    base = os.path.join(root, f"rs-{time.strftime('%d%H%M%S')}")
    folder, number = base, 0
    while True:
        try:
            os.mkdir(folder, 0o700)
            break
        except FileExistsError:
            number += 1
            folder = f"{base}-{number}"
    if len(folder) > LONGEST_FOLDER:
        os.rmdir(folder)
        raise Failed(f"{folder} is too long for the lamp's sockets (at most {LONGEST_FOLDER} bytes): "
                     "give a shorter --root, as ~/.p or /tmp/p")
    with open(os.path.join(folder, "scene"), "w") as out:
        out.write(scene + "\n")
    return folder


def build(release_dir):
    commands = build_commands(release_dir)
    say("building with --features " + FEATURES)
    if subprocess.run(commands[0], cwd=OS).returncode != 0:
        raise Failed("the build failed")
    if subprocess.run(commands[1], cwd=OS).returncode != 0:
        raise Failed("the built-in skills could not be made (lamp-update product-skills)")


def install_skills(folder):
    """The skills of the scene's cases put into the lamp's folder of skills, without their tests. Its own ones come over them as it starts."""
    with open(os.path.join(folder, "cases.json")) as cases:
        names = {case["skill"] for case in json.load(cases)["cases"]}
    for name in sorted(names):
        shutil.copytree(os.path.join(os.path.dirname(OS), "skills", name), os.path.join(folder, "skills", name),
                        ignore=shutil.ignore_patterns("tests"))


def seed_yesterday(folder):
    """Yesterday's page in memory's folder (`memory/Pages/days/`), on the host's own day, as pai-memory (`--zone
    system`) counts it: private directories and file, as memory makes them. Its path."""
    days = os.path.join(folder, "memory", "Pages", "days")
    for path in (os.path.join(folder, "memory"), os.path.join(folder, "memory", "Pages"), days):
        os.makedirs(path, mode=0o700, exist_ok=True)
        os.chmod(path, 0o700)
    line, made = YESTERDAY_LINE, os.path.join(folder, "yesterday.txt")
    if os.path.isfile(made):
        with open(made) as words:
            line = words.read()
    yesterday = (datetime.date.today() - datetime.timedelta(days=1)).isoformat()
    page = os.path.join(days, f"{yesterday}.md")
    descriptor = os.open(page, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "w") as out:
        out.write(f"# {yesterday}\n\n{line}\n")
    return page


def run(arguments):
    scene = arguments.scene
    spec = SCENES[scene]
    speed = arguments.speed if arguments.speed is not None else 1 if arguments.lamp_speaks else spec["speed"]
    if not 0 < speed <= MOST_SPEED:
        raise Failed(f"--speed {speed}: a scene plays at ten times real time at most "
                     "(messages run out before the programs read them)")
    release_dir = os.path.abspath(arguments.bin or os.path.join(os.environ.get("CARGO_TARGET_DIR") or
                                                                 os.path.join(OS, "target"), "release"))
    if not arguments.no_build:
        build(release_dir)
    for program in ("pai-sim", "pai-bus"):
        if not os.path.isfile(os.path.join(release_dir, program)):
            raise Failed(f"{os.path.join(release_dir, program)} is missing (run without --no-build)")
    scene_file = os.path.join(SCENE_FILES, spec.get("file", "made"))
    if not os.path.exists(scene_file) and os.path.exists(os.path.join(WAITING, spec.get("file", "made"))):
        scene_file = os.path.join(WAITING, spec["file"])
    if not os.path.isfile(scene_file) and not spec.get("made"):
        raise Failed(f"{scene_file} is missing")
    folder = arguments.folder = make_folder(os.path.abspath(os.path.expanduser(arguments.root)), scene)
    script = []
    if spec.get("made"):
        made = subprocess.run([sys.executable, "-B", "-I", MADE, spec["made"], arguments.seed, folder], capture_output=True, text=True)
        if made.returncode != 0:
            raise Failed("the scene was not made: " + made.stderr.strip())
        scene_file = os.path.join(folder, "made.scene")
        script = ["--mind-script", os.path.join(folder, "made.model.json")]
        if os.path.isfile(os.path.join(folder, "made.thought.json")):
            script += ["--thought-script", os.path.join(folder, "made.thought.json")]
        if os.path.isfile(os.path.join(folder, "made.asked.json")):
            script += ["--asked-script", os.path.join(folder, "made.asked.json")]
        say(f"{scene}: number {arguments.seed}")
    if arguments.without:
        scene_file = without(scene_file, arguments.without, folder)
        say(f"{scene}: {arguments.without} is gone from {GONE_FROM_S} s on")
    if arguments.hangs:
        scene_file = without(scene_file, arguments.hangs, folder, "hang")
        say(f"{scene}: {arguments.hangs} hangs from {GONE_FROM_S} s on")
    if spec.get("installs"):
        install_skills(folder)
    if spec.get("pages"):
        say(f"{scene}: yesterday's page at {seed_yesterday(folder)}")
    if spec.get("owner"):
        with open(os.path.join(folder, "owner"), "w") as out:
            out.write(spec["owner"] + "\n")
    if spec.get("off"):
        # As `pai-skills` keeps them, in its own folder (`kit_skills.rs`).
        os.makedirs(os.path.join(folder, "skills-state"), mode=0o700)
        with open(os.path.join(folder, "skills-state", "off"), "w") as out:
            out.write("".join(f"{name}\n" for name in spec["off"]))
    skills = spec.get("skill") or ()
    for skill in (skills,) if isinstance(skills, str) else skills:
        # Put on as from the store, before the lamp's own are.
        shutil.copytree(os.path.join(SCENE_FILES, "skills", skill), os.path.join(folder, "skills", skill))
    for skill in spec.get("puts_on", ()):
        # One of the repository's own that no lamp has from the product, as if its owner had put it on.
        shutil.copytree(os.path.join(os.path.dirname(OS), "skills", skill), os.path.join(folder, "skills", skill),
                        ignore=shutil.ignore_patterns("tests"))
    environment = child_environment(release_dir) | spec.get("env", {})
    recording = os.path.join(folder, "rec.jsonl")
    pids = Pids(folder)
    loads = [os.getloadavg()[0]]
    say(f"{scene}: folder {folder}, at {spec['at']}, speed {speed:g}, load average {loads[0]:.1f}")
    try:
        sim = os.path.join(release_dir, "pai-sim")
        # The last time that hour came, never one still to come: on a scene ahead of real time, what the host's own programs stamp
        # (`light/show`, `expression/body`, `schedule/due`) reads as hours old and the recorder drops it.
        made = subprocess.run([sim, "scene-clock", folder, "--at-last", spec["at"]], env=environment,
                              capture_output=True, text=True)
        if made.returncode != 0:
            raise Failed("the scene's clock was not made: " + (made.stderr or made.stdout).strip())
        kit_port, listen_port = free_ports(2)
        if spec.get("before"):
            play_and_cut(arguments, spec["before"], [sim] + run_command(scene, folder, kit_port, listen_port, arguments.lamp_speaks), pids, environment, folder)
            kit_port, listen_port = free_ports(2)
        lamp = start(pids, "lamp", [sim] + run_command(scene, folder, kit_port, listen_port, arguments.lamp_speaks) + script
                     + (["--ring-film"] if arguments.film else []), "sim.log",
                     environment, folder)
        wait_alive(lamp, arguments.settle, "the lamp (pai-sim run)", folder, "sim.log")
        recorder = start(pids, "recorder", [
            os.path.join(release_dir, "pai-bus"), "--root", os.path.join(folder, "bus"), "--clock-file",
            os.path.join(folder, "scene-clock"), "--boot-id", "pai-sim-scene", "record-all", "--max-mb", "700",
            recording], "rec.log", environment, folder)
        wait_alive(recorder, arguments.recorder_wait, "the recorder (pai-bus record-all)", folder, "rec.log")
        # Its file is its first act: on a loaded computer, play nothing before it is there.
        until = time.monotonic() + RECORDER_FILE_WITHIN_S
        while not os.path.isfile(recording) and recorder.poll() is None and time.monotonic() < until:
            time.sleep(0.05)
        if SIM_PATHS_LINE not in read(folder, "sim.log") + read(folder, "rec.log"):
            raise Failed("these programs are not a sim-paths build (pai-bus says nothing of it): "
                         f"build with --features {FEATURES}, as this script does without --no-build")
        if spec.get("beside"):
            script, *its = spec["beside"]
            beside = start(pids, "beside", [sys.executable, "-I", os.path.join(os.path.dirname(os.path.abspath(__file__)), script), folder,
                                            os.path.join(release_dir, "pai-bus"), *its], "beside.log", environment, folder)
            wait_alive(beside, arguments.recorder_wait, f"the script beside the scene ({script})", folder, "beside.log")
            # An agent's asks reach `pai-act` from its door, so the virtual lamp's table of parts names the script as that.
            listed = subprocess.run([sim, "units", "started", os.path.join(folder, "bus"), str(beside.pid), "pai-control"],
                                    env=environment, capture_output=True, text=True)
            if listed.returncode != 0:
                raise Failed("the script beside the scene is not on the table of parts: " + listed.stderr.strip())
        with open(os.path.join(folder, "scene.log"), "w") as scene_log:
            played = subprocess.run([sim, "scene", scene_file, folder, "--speed", f"{speed:g}"], env=environment,
                                    stdout=scene_log, stderr=subprocess.STDOUT, timeout=arguments.timeout)
        time.sleep(arguments.settle_after)
        write_drops(os.path.join(release_dir, "pai-bus"), folder, environment)
        pids.stop("beside")
        pids.stop("recorder")
        pids.stop("lamp")
        if played.returncode != 0:
            raise Failed("the scene did not play: " + read(folder, "scene.log").strip().splitlines()[-1])
    except subprocess.TimeoutExpired:
        raise Failed(f"the scene did not end in {arguments.timeout:g} s")
    finally:
        pids.stop_all()
    loads.append(os.getloadavg()[0])
    return check(arguments, scene, folder, recording, speed, load_note(loads, os.cpu_count() or 1))


# Somebody sits there and the lamp has settled; as long as a scene can say it, and longer than the scenes this is for.
GONE_FROM_S, GONE_S = 10, 250


def without(scene_file, program, folder, how="restart"):
    """The scene with one program gone, or hanging (`hang`: it is there and says nothing), for what must go on without it: a slide, a stop, a hand, a mute.
    The same checks judge it."""
    with open(scene_file) as its:
        lines = its.read().splitlines()
    seconds = lambda line: sum(float(part) * 60 ** at for at, part in enumerate(reversed(line.split()[0].split(":"))))
    after = next((at for at, line in enumerate(lines) if line.strip() and not line.startswith("#") and seconds(line) > GONE_FROM_S), len(lines))
    last = max((seconds(line) for line in lines if line.strip() and not line.startswith("#")), default=0)
    if last > GONE_FROM_S + GONE_S:
        raise Failed(f"the scene lasts {last:g} s, and {program} would be back at {GONE_FROM_S + GONE_S}")
    lines.insert(after, f"0:{GONE_FROM_S} {how} {program} {GONE_S}")
    path = os.path.join(folder, "without.scene")
    with open(path, "w") as out:
        out.write("\n".join(lines) + "\n")
    return path


def play_and_cut(arguments, before, command, pids, environment, folder):
    """The scene file `before` on a lamp of its own in this folder, which then loses its power: every program of it ends at once. What it
    had written stays, and its bus goes, as a lamp's `/run` does. The scene's clock goes on from there."""
    lamp = start(pids, "lamp-before", command, "sim-before.log", environment, folder)
    wait_alive(lamp, arguments.settle, "the lamp before the cut (pai-sim run)", folder, "sim-before.log")
    with open(os.path.join(folder, "scene-before.log"), "w") as log:
        played = subprocess.run([command[0], "scene", os.path.join(SCENE_FILES, before), folder, "--speed", "1"], env=environment,
                                stdout=log, stderr=subprocess.STDOUT, timeout=arguments.timeout)
    if played.returncode != 0:
        raise Failed("the scene before the cut did not play: " + (read(folder, "scene-before.log").strip().splitlines() or ["no word of it"])[-1])
    pids.cut("lamp-before")
    os.rename(os.path.join(folder, "bus"), os.path.join(folder, "bus-before"))
    say("the lamp lost its power, and starts again")


def check(arguments, scene, folder, recording, speed, loaded=None):
    if not os.path.isfile(recording):
        raise Failed("the recorder wrote no file")
    command = (arguments.check_with.split() if arguments.check_with else [sys.executable, "-I", CHECK]) \
        + [scene, recording, "--speed", f"{speed:g}"]
    # The mind's scripted model writes its requests in the lamp's `brain` folder (sim brain.rs `model`).
    asked = next((path for path in (os.path.join(folder, "brain", "model.asked.jsonl"),
                                    os.path.join(folder, "model.asked.jsonl")) if os.path.isfile(path)),
                 os.path.join(folder, "model.asked.jsonl"))
    if os.path.isfile(asked):
        command += ["--asked", asked]
    thought_asked = os.path.join(folder, "brain", "thought.asked.jsonl")
    if scene in STREAM_SCENES:
        command += ["--thought-asked", thought_asked]
    said_asked = os.path.join(folder, "brain", "asked.asked.jsonl")
    if os.path.isfile(said_asked):
        command += ["--said-asked", said_asked]
    if os.path.isfile(os.path.join(folder, "drops.txt")):
        command += ["--drops", os.path.join(folder, "drops.txt")]
    if SCENES[scene].get("made"):
        command += ["--cases", os.path.join(folder, "cases.json")]
    if SCENES[scene].get("pages"):
        command += ["--pages", os.path.join(folder, "memory", "Pages")]
    if SCENES[scene].get("record"):
        command += ["--record", os.path.join(folder, "memory", "Record")]
    done = subprocess.run(command, capture_output=True, text=True)
    report = done.stdout + done.stderr
    if SCENES[scene].get("beside"):
        report = "".join(f"INFO beside: {line}\n" for line in read(folder, "beside.log").splitlines()) + report
    with open(os.path.join(folder, "check.log"), "w") as out:
        out.write(report)
    write_topics(recording, os.path.join(folder, "topics.txt"))
    follow_chains(folder, scene, recording)
    for line in report.splitlines():
        if line.startswith(("FAIL", "WARN")):
            print(line)
    passed, failed, warned = count(report)
    say(f"{scene}: {passed} PASS, {failed} FAIL, {warned} WARN")
    say(f"recording: {recording}")
    say(f"checks: {os.path.join(folder, 'check.log')}")
    if loaded and failed:
        say("WARN: " + loaded)
    if done.returncode != 0 or failed:
        return 1
    if passed == 0:
        raise Failed("the checker said nothing: " + report.strip()[-200:])
    return 0


def follow_chains(folder, scene, recording):
    """Each call, "stop" and thought of its own followed through the topics (chain.py), into chain.log and, to be summed,
    chain.json. It tells; the scene's own checks decide."""
    played = os.path.join(folder, "made.scene") if SCENES[scene].get("made") else os.path.join(SCENE_FILES, SCENES[scene]["file"])
    command = [sys.executable, "-I", CHAIN, recording, "--save", os.path.join(folder, "chain.json")]
    done = subprocess.run(command + (["--scene", played] if os.path.isfile(played) else []), capture_output=True, text=True)
    with open(os.path.join(folder, "chain.log"), "w") as out:
        out.write(done.stdout + done.stderr)
    for line in done.stdout.splitlines():
        if line.startswith("flow ") and "none in here" not in line:
            say(f"chain, {line}")


def write_drops(bus_tool, folder, environment):
    """What the bus could not give its readers, while its publishers still run: theirs is the count. Of those that ended before, the lines
    each wrote of it in the lamp's log."""
    told = subprocess.run([bus_tool, "--root", os.path.join(folder, "bus"), "drops"], env=environment, capture_output=True, text=True, timeout=60)
    if told.returncode != 0:
        raise Failed("the bus did not say what it dropped: " + told.stderr.strip()[-200:])
    logged = [line for name in ("sim.log", "rec.log") for line in read(folder, name).splitlines(True) if "pai-bus: drops topic=" in line]
    with open(os.path.join(folder, "drops.txt"), "w") as out:
        out.write(told.stdout + "".join(line[line.index("pai-bus: drops topic="):] for line in logged))


def write_topics(recording, path):
    """Each topic in the recording with its count and its sources, never a payload: when a check finds no message, this
    says whether the topic was on the bus at all (#12378's act-turns found no `act/turns` and no `act/request`)."""
    counts, sources = {}, {}
    try:
        with open(recording) as rows:
            for line in rows:
                try:
                    header = json.loads(line).get("header") or {}
                except ValueError:
                    continue
                topic = header.get("topic")
                if topic:
                    counts[topic] = counts.get(topic, 0) + 1
                    sources.setdefault(topic, set()).add(str(header.get("source")))
    except OSError:
        return
    with open(path, "w") as out:
        for topic in sorted(counts):
            out.write(f"{topic}\t{counts[topic]}\t{','.join(sorted(sources[topic]))}\n")


# The internet gone and the power gone, counted: a player of its own (gone-play.py), which cuts them while the lamp runs. `gone-mixed` is the one
# or the other, by the number, `gone-each` one of the three. Not in SCENES: it brings its own answers and its own checks.
GONE = {"gone-net": "net", "gone-net-long": "net-long", "gone-power": "power", "gone-mixed": ("net", "power"), "gone-each": ("net", "power", "net-long")}
GONE_MINUTES = {"net": 10, "net-long": 15, "power": 9}


def play_gone(argv):
    """`run-scene.py gone-… --seed N --root DIR`, on the programs already built. None is begun that wouldn't be over by plays.json's `over_by_utc`."""
    parser = argparse.ArgumentParser()
    parser.add_argument("scene", choices=sorted(GONE))
    parser.add_argument("--seed", default="1")
    parser.add_argument("--root", default="~/.p")
    parser.add_argument("--bin", default=os.path.join(os.environ.get("CARGO_TARGET_DIR") or os.path.join(OS, "target"), "release"))
    parser.add_argument("--no-build", action="store_true")
    arguments = parser.parse_args(argv)
    kind = GONE[arguments.scene]
    if isinstance(kind, tuple):
        kind = kind[int(arguments.seed) % len(kind)]
    with open(os.path.join(HERE, "plays.json")) as handle:
        over = json.load(handle).get("over_by_utc")
    if over and time.time() + GONE_MINUTES[kind] * 60 > datetime.datetime.fromisoformat(over).replace(tzinfo=datetime.timezone.utc).timestamp():
        say(f"{arguments.scene}, number {arguments.seed}: not begun, it would not be over by {over} UTC")
        return 0
    return subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "gone-play.py"), kind, arguments.seed, "--root", arguments.root,
                           "--bin", arguments.bin]).returncode


def as_asked(argv):
    """The scene as its step asks for it, its number with it: what the workflow writes before ` --root`."""
    return " ".join(argv[:argv.index("--root")] if "--root" in argv else argv)


def keep_result(played, code, folder=None):
    """One line to the file `BRAIN_V3_RESULTS` names, for against-branch.py: the scene as its step asks for it, how it ended
    (0 all checks passed, 1 one failed, 2 it didn't play) and the names of the checks that failed. No path and no words."""
    path = os.environ.get("BRAIN_V3_RESULTS")
    if not path:
        return
    lines = read(folder, "check.log").splitlines() if folder and os.path.isfile(os.path.join(folder, "check.log")) else []
    failed = [line.split()[1].rstrip(":") for line in lines if line.startswith("FAIL ") and ":" in line]
    with open(path, "a") as out:
        out.write(json.dumps({"scene": played, "code": code, "failed": failed}) + "\n")


def main(argv):
    if argv and argv[0] in GONE:
        code = play_gone(argv)
        keep_result(as_asked(argv), code)
        return code
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("scene", choices=sorted(SCENES))
    parser.add_argument("--root", default="~/.p", help="where this run's folder is made (private, short)")
    parser.add_argument("--bin", help="the built programs (default: the workspace's target/release)")
    parser.add_argument("--no-build", action="store_true", help="take the programs already built there")
    parser.add_argument("--seed", default="1", help="which one of a made scene (made-scene.py)")
    parser.add_argument("--without", metavar="PROGRAM", help="this program gone from the tenth second on, as pai-world")
    parser.add_argument("--hangs", metavar="PROGRAM", help="this program hangs from the tenth second on: it is there and says nothing")
    parser.add_argument("--lamp-speaks", action="store_true",
                        help="pai-speak itself says the lamp's lines, not the stand-in voice (crates/sim/src/lamp_speaks.rs); at real time")
    parser.add_argument("--film", action="store_true",
                        help="keep the ring as the lamp draws it (ring-film.jsonl), for os/tools/lamp-film")
    parser.add_argument("--speed", type=float, help="times real time (default: the scene's own, ten at most)")
    # Timings, for the tests' fast stand-ins and a slow machine.
    parser.add_argument("--settle", type=float, default=20.0, help=argparse.SUPPRESS)
    parser.add_argument("--recorder-wait", type=float, default=3.0, help=argparse.SUPPRESS)
    parser.add_argument("--settle-after", type=float, default=5.0, help=argparse.SUPPRESS)
    parser.add_argument("--timeout", type=float, default=4 * 3600.0, help=argparse.SUPPRESS)
    parser.add_argument("--check-with", help=argparse.SUPPRESS)
    arguments = parser.parse_args(argv)
    arguments.folder = None
    try:
        code = run(arguments)
    except Failed as why:
        say(f"FAILED: {why}")
        code = 2
    keep_result(as_asked(argv), code, arguments.folder)
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
