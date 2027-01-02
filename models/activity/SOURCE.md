# The activity read: its encoder and its head

What the eyes read the person at the desk doing with (#10529, os/docs/eyes.md, "The activity read"): Meta's
Perception Encoder Core B16 image tower at 256 on pai-npu, and a linear head over its embedding in pai-eyes.

| | |
|---|---|
| Encoder | `pe_core_b16_image_256_b0split_int16.nb`, 161,861,088 bytes, SHA-256 `657f54a5dd2a28556de72a7eef83768f50f61e2838f899afec14ae808cb6df7d`. Not in git: it comes from the Store's `activity/` folder (`pai_npu::faces`). Its conversion and checks: `models/training/npu-yunet/pe-b16/README.md` (S16's, which it replaced: `pe/README.md`) |
| Head | `os/crates/eyes/src/doing_now/head.rs`, 7 x 768 weights and 7 biases, written by `models/training/activity/head_rs.py` from `activity-head-2026-12-25.json` here (SHA-256 `d3b802e1cfd9a31797ba3334eda844021e3b22a0ba04c8d241ff53aaea5d4c32`), which `models/training/activity/fit.py` fitted on from the head of 17 December ("The head of 25 December", below) |
| The head before it | lamp-vision-evals `data/activity-npu-20261216/activity-head-b16-256.json` (SHA-256 `41f6d54a9662e5aaa33ff35a1e421fcd1941d9549b1b2c10adbfc2fc920ab5f1`), which `tools/activity/probe_npy.py --c 32 --msr-weight 8 --text text-b16-v2.json --beta 0.5` wrote over `embed_gpu.py`'s B16 embeddings |
| Classes | working, reading, eating, drinking, on_a_call, resting, none |
| Held out | the lamp kit's 30 Charades videos, and the 712-item test fold of lamp-vision-evals `data/activity-npu-20261216/wide` (`wide/README.md`): neither is in any training set below |

## Where each part comes from, and under which licence

The product owner's word (16 Dec): use whatever data and models reach the goal, whatever their licence; each one's
licence is recorded here.

| Part | What | Licence |
|---|---|---|
| Encoder weights | `facebook/PE-Core-B16-224` (timm `vit_pe_core_base_patch16_224.fb`, made at 256) | Apache-2.0 (the model card; facebookresearch/perception_models' `LICENSE.PE`) |
| Prompts | the same model's text tower (open_clip `PE-Core-B-16`, `meta`) on lamp-vision-evals `data/activity-npu-20261216/prompts/prompts-v2.json`, folded into the head at half weight | Apache-2.0 |
| Training: MSR DailyActivity3D | 320 clips, near framing (10 subjects, 16 activities; 8 as `none`) | Microsoft Research, for research use |
| Training: Charades | 1,106 segments (270 + 635 + 201 of the wide set's dev fold) | Allen Institute for AI, non-commercial use |
| Training: Stanford 40 Actions | 845 stills (486 + 359 of the dev fold) | Stanford Vision Lab, research use; the images' copyright stays with their owners |
| Training: HAR (Human Action Recognition) | 1,440 stills (1,290 + 150 of the dev fold), 540 of nine other activities as `none` (`Bingsu/Human_Action_Recognition`) | ODbL (the dataset card) |
| Training: HMDB51 | 53 eating clips of the dev fold | Creative Commons Attribution 4.0 (the HMDB51 release) |
| Training, 25 December: COCO 2014 with V-COCO's words for each person | 1,751 people of its train and val parts, 718 of them doing none of the six | the photos: each Flickr owner's Creative Commons licence; COCO's annotations: CC BY 4.0; V-COCO's: MIT |
| Training, 25 December: HAR and Stanford 40 again, through the eyes' own cut | 2,828 and 1,415 stills, 1,605 and 1,069 of them as `none` | as above |
| Calibration (the encoder's int16) | 319 Charades frames of 40 segments | Allen Institute for AI, non-commercial use |

## Shipping to customers' lamps: the owner's position, Backend's answer pending

Backend has said it won't publish a model trained on data whose terms rule out commercial use (#8964,
c7768224324). The owner's position (17 Dec, posted on #8964, c7819003348): we ship weights we trained ourselves,
and the restricted sets were only training input. So the head and the encoder ship as they are, with no clean
retrain and no re-conversion, until Backend answers. Every source, as in the table above:
- **Apache-2.0:** the encoder's weights (`facebook/PE-Core-B16-224`, made at 256) and its text tower (the prompts).
- **CC BY 4.0:** HMDB51 (53 eating clips, the head's training).
- **ODbL by its card:** HAR (1,440 stills, the head's training). Its images were gathered from the web.
- **Research use only:** MSR DailyActivity3D (320 clips) and Stanford 40 Actions (845 stills), both the head's
  training.
- **Non-commercial use:** Charades (1,106 segments, the head's training; 319 frames, the encoder's int16
  calibration, the same as S16's, statistics for its steps rather than training).

A fallback if Backend's answer requires one: a B16 head on HAR, HMDB51 and the prompts alone. On the same 712 unseen
items in float it reads 569 to 570/712 (80%), against this head's 641 (90%): about 10 points, mostly on reading
(75 to 89/114), because no such data shows it. B16's prompts alone read 554/712 (77.8%). With S16 a clean head
reads 503 against 561. A re-conversion on HAR or HMDB51 frames would be one ACUITY run
with no expected change in the reads. (lamp-vision-evals `data/activity-npu-20261216/clean/README.md`)

## The head of 25 December (#12964)

The head of 17 December named one of the six for most people who did none of them. The missing thing was in the
training: few people who simply sit, stand, talk or laugh. The new one starts from it (`fit.py`: the difference is
held small, its strength chosen by five folds on the training photos) and learns from 5,994 photos, 3,392 of them
`none`. The encoder and the 0.35 line are as before. Both on 690 photos and clips neither learned from (V-COCO's test
part, and Kinetics-400's test clips as the mean of 4 frames), through the eyes' steps in Python and the encoder in
float on a Mac, on no lamp:

| | 17 December | 25 December |
|---|---|---|
| all | 468/690 (68%) | 563/690 (82%) |
| one of the six | 425/508 | 427/508 |
| none of them | 43/182 | 136/182 |
| names one, and is wrong | 210/635 | 81/508 |

By class: working 75 and 71 of 78, reading 38 and 37 of 51, eating 130 and 131 of 153, drinking 39 and 38 of 57,
on_a_call 80 and 82 of 87, resting 63 and 68 of 82. In the clips alone the six went from 51 to 47 of 66. Left out: 139
photos with a laptop, a meal or the like beside a person V-COCO gives no activity, as many of them are arguable. The
712 items below, the lamp kit's 30 clips and the int16 embedding were not read again with this head.

## The numbers of the head before it

On the 712 unseen items, the five activities named right at 0.35, through the NPU's int16 embedding (ACUITY's
simulation of the `.nb`): 642/712 (90.2%), named reads wrong 67/791; S16 with its head 564/712; the first head, on
S16's first conversion, 503/712. The eyes cut a far person's picture to a square 7 face heights wide around the face
(`doing_now::around`, since #10814's lamp check; the middle square, as the head was trained, for a near face or
none): in float 644/712 that way, 641/712 with every frame's middle square, the same 371/401 near the desk; the lamp
kit's 30 clips on a display as lamp-9e5f sees them 21/30 against 18/30. Per class and per set: os/docs/eyes.md, "The
activity read", and lamp-vision-evals `data/activity-npu-20261216/README.md` and `face/README.md`.
