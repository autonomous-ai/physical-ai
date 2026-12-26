# What `pai-seen` sees in a hundred short clips

`pai-seen` ([`docs/seen.md`](../../docs/seen.md)) sends a burst of 8 pictures a minute to the perception service. There UniFormerV2 names what the person does, and `sitting.rs` decides what counts. This counts that whole way without a lamp:

1. A clip's pictures are cut to 4:3 round the person, made 320 by 240 and encoded as `pai-seen` does it.
2. The service's own session, person detector and model answer each picture, with `pai-seen`'s labels, threshold and least size of a person.
3. `sitting.rs`' rule says what is counted: one answer at 0.5 or more, or two of the last four with it at all.

Push a branch named `NAME/seen-count-WHAT`, and `.github/workflows/lampos-seen-count.yml` counts it on eight machines. The table is in the last job's log and summary, each answer in the files beside it. Or by hand, with the service's `src` folder and its Python packages: `count.py SERVICE OUT.jsonl`, then `count.py --table OUT.jsonl`. `count-test.py` checks the numbers and labels here against `pai-seen`'s source.

**The ways of taking the pictures:**
- `lamp`: 1.2 s apart, as the lamp does. A clip of 3 s gives two or three pictures of the act. Before and after it the person stays as in the clip's first and last picture.
- `whole`: spread over the clip, as if the act went on for the whole burst. The difference between the two is what the lamp's timing costs, and not the model.

- `dense` (asked for by `--how dense`): the lamp's same ten seconds with a picture every 0.4 s, 24 of them. No lamp does that yet: it is counted to see what it would bring.

- `goes-on` (asked for by `--how goes-on`): 1.2 s apart as the lamp does, with the act going on through all eight pictures, as at a meal. The clip is played forth and back for that.

**`summed`** in the table is no lamp's: it is what the same answers would give, had each kind the sum of its labels. The model spreads one bite over "tasting food", "dining" and "eating chips", and the service tells only a label that has 0.3 by itself.

**The clips** (`clips.json`): 30 of somebody drinking, 30 eating, 20 clapping, and 20 where none of it happens (talking, smiling, smoking). They are HMDB51's (Kuehne and others, 2011; CC BY 4.0), 2 to 5 s each, one person with the upper body in view. Each was looked at, and one that didn't show its word was left out before anything was counted. Only the address and checksum are kept here: people are in them. UniFormerV2's weights were trained on Kinetics-400, which is another set.

**What it doesn't show:** a yawn, a stretch and how somebody sits have no clips here. The clips are from films, so their light and angle aren't a desk's. A lamp's own camera, the network and the service as it runs today aren't in it.
