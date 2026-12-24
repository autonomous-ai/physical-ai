# The programs, one short page each

## First, watch a lamp think

From a checkout, on your own computer:

```sh
pai monitor lamp-XXXX
```

It opens Robot Monitor, one page. The last 10 minutes are a strip across the top, a cell for each step of the lamp's thought, and one moment is open below it, whole: what it had, what it made of it, and what came of it. It installs nothing on the lamp. It shows the camera and the words heard and said, so use it only on a lamp you may watch that closely. How it reaches the lamp, and how a shared lamp is taken in turns: [monitor](../../../monitor/README.md).

## The pages

What a new owner of a program reads first. How they work together is [brain-v3.md](../brain-v3.md), the messages are [brain-v3-contract.md](../brain-v3-contract.md), who owns which is [brain-v3-owners.md](../brain-v3-owners.md), and the rules for changing any of them are [design-rules.md](../design-rules.md).

The facts on each page are made by `os/tools/program-pages/pages.py`. After a change to a program's topics or tests, run it; `--check` says which page no longer fits the code. In the tables, "by the design, not seen in the code" is an end that the design names and no code was found for, "not yet" is one the design itself says is still to come, and a – under Kind means the contract has no row for the topic.

To run one program alone on the virtual lamp: `os/tools/program-pages/alone.sh pai-NAME`. Each page says what to look for. Run one at a time. A tap that says "no publisher is alive" only means that nothing was said for a few seconds.

| Program | What it does |
|---|---|
| [`pai-body`](pai-body.md) | owns the servos: moves them and reads them |
| [`pai-voice`](pai-voice.md) | hears and speaks: the microphone, the turn, the words, speech, the speaker |
| [`pai-name`](pai-name.md) | hears its name |
| [`pai-stop`](pai-stop.md) | hears "stop", "wait" and "hold on" in the sound ([stop-word.md](../stop-word.md)) |
| [`pai-call`](pai-call.md) | was the lamp called? One verdict for each line, before its words are known ([call.md](../call.md)) |
| [`pai-posture`](pai-posture.md) | where its own body is |
| [`pai-eyes`](pai-eyes.md) | reads the camera: faces, who, doing |
| [`pai-ears`](pai-ears.md) | reads microphone 1: the room's sounds |
| [`pai-controls`](pai-controls.md) | reads touch pads, button and slide |
| [`pai-air`](pai-air.md) | reads the air sensor |
| [`pai-gate`](pai-gate.md) | the hard stops |
| [`pai-world`](pai-world.md) | the world view |
| [`pai-memory`](pai-memory.md) | what is known |
| [`pai-schedule`](pai-schedule.md) | what is due |
| [`pai-learn`](pai-learn.md) | what happened next ([learn.md](../learn.md)) |
| [`pai-attention`](pai-attention.md) | one focus: where it looks |
| [`pai-expression`](pai-expression.md) | idle life, listening signs, reactions |
| [`pai-skills`](pai-skills.md) | habits: an impulse, then a run |
| [`pai-act`](pai-act.md) | the shared action layer: one turn per device by rank ([act.md](../act.md)) |
| [`pai-lamps`](pai-lamps.md) | lamps together: what other lamps on this network say, and the books of an invitation ([lamps.md](../lamps.md)) |
| [`pai-thought`](pai-thought.md) | the stream: one continuing conversation with the model, a step at a time ([thought.md](../thought.md); [brain-v3-contract.md](../brain-v3-contract.md), 0.33) |
| [`pai-mind`](pai-mind.md) | words, and acts on purpose |
| [`pai-search`](pai-search.md) | quick web lookups |
| [`pai-tasks`](pai-tasks.md) | the agents: long work |
| [`pai-light`](pai-light.md) | drives the ring of light |
| [`pai-actions`](pai-actions.md) | settings: volume, light, timers |
