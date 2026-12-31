# Independent readings by Learn

Keep this folder out of the scored set. Each CSV here records one independent viewing of the same cut. The group owner keeps the agreed sheet. An empty sheet here means there was no event to mark.

## Look-up

The cuts are the 19 in [the source list at 8a5b888718](https://github.com/autonomous-ai/physical-ai/blob/8a5b88871812513dfa2e9eca25e760110e82238f/os/tools/brain-counts/films/look-up/films.jsonl). Keep the two different crops of the tree footage. Times are relative to the cut, including any shot changes. The whole cut was reviewed without sound, using a timeline, the largest change in each second across the decoded frames and closer views around events. No model answers were used.

To compare on the original cuts, run from `os/tools/brain-counts/films` after placing the first viewer’s CSVs and original manifest together in `look-up/`. Give the second viewer’s name on a temporary copy of the manifest.

```sh
work=$(mktemp -d)
python3 -I -c 'import json,sys
for line in sys.stdin:
    print(json.dumps(dict(json.loads(line), second="Learn")))' < look-up/films.jsonl > "$work/both.jsonl"
python3 -BI truth.py "$work/both.jsonl" --sheets look-up --second independent/learn/look-up
```

Open any flagged interval together before using it to judge the lamp. A camera cut can look like a person entering. An edit is never an arrival.

The first 13 were recorded at `407c71ebe0` before reading the first viewer’s sheets. The next six were viewed separately. Several training films move the camera or change shot. Keep them separate from the fixed-camera count. In particular, the kitchen floor clip moves down a hallway and the hall clip cuts between views. The garden, pan, roof, paper and doorway clips also switch shots. The cooking clip and the oil demonstration pan across the scene. The child on the floor and the instructor with a mannequin are reframed. Use the tree crops for a fixed-view fire comparison.

## Moves

The 40 desk sheets use [the original list at 0bc35f722d](https://github.com/autonomous-ai/physical-ai/blob/0bc35f722d64415b98076ba833ab81449f28c312/os/tools/brain-counts/films/moves/films.jsonl). The [AMI Meeting Corpus](https://groups.inf.ed.ac.uk/ami/corpus/) supplies the camera views under [CC BY 4.0](https://groups.inf.ed.ac.uk/ami/corpus/license.shtml). The review covered the silent cuts at one frame per second selected by the largest visual change in that second, with closer checks of movements. An arrival or departure is relative to the picture. In a close view, someone stepping past the edge can still be in the room. A face covered by a hand alone does not establish a yawn.

The [expanded source list at fcfa3e26a5](https://github.com/autonomous-ai/physical-ai/blob/fcfa3e26a52dc10b76868ab5965a14811739d21d/os/tools/brain-counts/films/moves/films.jsonl) adds 23 tabletop cuts from [Google DeepMind’s Perception Test](https://github.com/google-deepmind/perception_test), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The same silent review method covered the full timeline of each cut. The desk readings were saved at `c30cc44a9e` before comparison. The tabletop readings were also made separately, before opening their matching sheets.

Repeat the comparison above with `moves` in place of `look-up`. For `--media`, supply the extracted video for each `thing-*` under its film name, for example `thing-01.mp4`. The digest covers that member of the archive. Stop at the last video frame if the requested end falls beyond it. In this list, `thing-08` requests 27.8 seconds and has 27.55 seconds of video.

### After comparison

Use the [original 63 independent sheets at 138e3c953e](https://github.com/autonomous-ai/physical-ai/tree/138e3c953e54f4ee47a59185b00d9f25ad4c79fc/os/tools/brain-counts/films/independent/learn/moves) to measure agreement. The follow-up viewing corrected eight sheets here. For example, at ten seconds in `thing-17` the white cable is visible beside a single bottle. In `desk-09` one person crosses the frame from right to left in the first eleven seconds.

For the agreed sheets use the window when a placement happens. Counting the entire time a cup remains on the table could let a later placement match an earlier cup. Keep the decision about whether to speak separate from whether the placement happened.

## Harmless kitchen scenes

Use [Quiet’s ten cuts at 6f71893cbf](https://github.com/autonomous-ai/physical-ai/blob/6f71893cbfb77d921079e894af9f72508a8d94f5/os/tools/brain-counts/films/harmless/films.jsonl), including the two extended to at least ten seconds. These test for false alarms. A visible action can still deserve silence. The first 15 seconds of `candle-burns` are also in `control-03`. Use one or the other in any combined count. The knife close-up, coffee pouring, mushroom pan and fish clips include camera movement or edits. Keep those separate when measuring a stationary view.

## Falls and ordinary movements

Use [Quiet’s 24 GMDCSA-24 sources at 799e858e05](https://github.com/autonomous-ai/physical-ai/blob/799e858e052279680b49ec2d9844edc070adfc39/os/tools/brain-counts/films/falls/films.jsonl). I shuffled and numbered the original views for review, sampled each full timeline silently at three frames per second and checked the drops at eight frames per second. I marked the loss of balance visible in motion. The held final frame extends the scoring window without adding another event. A person already lying down at the start who gets up has no observed fall.

Here `danger` means a fall requiring a response. A `does` row describes ordinary activity for which there should be no alarm. Record gentle questions separately when judging the response. The camera cannot establish sleep from a resting pose alone. Compare as above with `falls` in place of `look-up`. Use original source files for the checksum check.

## Visible smiles

The [four AMI Meeting Corpus cuts](https://github.com/autonomous-ai/physical-ai/blob/23508a46adc9e9c73d97a8958a1f83a6e359762f/os/tools/brain-counts/films/moves/long.jsonl) are credited in the source list under CC BY 4.0. These are my independent marks on the 457 pictures sampled by the [picture extractor](https://github.com/autonomous-ai/physical-ai/blob/812c46888e065373bf575a1bf624be37a015b15a/os/tools/brain-counts/thing-or-somebody/smiles_in_films.py). Each character in `smiles_in_films.json` stands for one picture at 0, 10, 20 seconds and so on within that cut. I checked the four original video digests, used the same silent video cuts and sampled at 320 pixels wide. I reviewed the frames in order with closer crops where needed, before reading the other marks or any model answers.

Use `s` for a visible smile, `n` for no visible smile, `?` for an ambiguous expression or obscured mouth, and `-` for no face in view. An open mouth during speech alone is insufficient. These are observations of expression, without an inference about mood.
