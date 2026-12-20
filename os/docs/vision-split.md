# Vision detectors as their own programs: the design

**A design, not built yet** (20 Dec 2026), for the vision goal "100% of vision detectors run as their own programs". It is for the PM and the Lead to read before anything is built. It fits Brain v3's flow (senses and detectors publish; the world view joins them; the deciders act), and [brain-v3-contract.md](brain-v3-contract.md) wins where they differ. Nothing here runs until each step lands, and each step changes this page to say what runs.

For the goal "100% of vision detectors run as their own programs", from a survey of what runs inside pai-eyes on main 5da98f0fda. Paths: **M** = os/crates/eyes/src/main.rs, **E/** = os/crates/eyes/src/, **D/** = os/docs/, **N/** = os/crates/npu/src/. "(est.)" marks an estimate. Nothing here has run on a lamp.

## 1. The target picture

The flow is camera → input topics → detectors → result topics → pai-world (D/world.md:1-20), and later the brain's world view.

`pai-eyes.service` stays the faces hub, so it keeps its identities as the npu/look caller (msgs/src/npu_calls.rs:42) and the humans/faces/tracked writer. **It doesn't aim the head.** `body/gaze_command` has one writer, `pai-attention`, "one focus: where it looks" (brain-v3.md:84), which reads humans/faces/tracked. Today pai-eyes aims the head itself, by its datagram to pai-body's gaze socket (`--body-socket`, after each look's prints and offers), and `body/gaze_command`'s senders list it (body/src/targets.rs:24) though it publishes nothing there; pai-skills and the bridge do, and pai-attention doesn't yet. The aim moves to pai-attention with Brain v3, and this split builds on that, not on pai-eyes aiming.

New units are named `pai-eyes-*`, because `pai-mood.service` and the `pai-camera` crate already exist. **Bold** marks a new topic, named in the style of D/bus.md:849.

| Program | In | Out | NPU (class) | Rate |
|---|---|---|---|---|
| pai-eyes-capture | camera helper; voice/camera_permit; faces/tracked and hands/wanted (the cadence of M:3169-3174) | camera/image (+`frame`); **camera/decoded**; service **camera/ring** | none | 25 frames/s; a decode every 250/600 ms |
| pai-eyes (faces) | camera/decoded; ring planes; **humans/faces/speaking**, **humans/faces/gaze** | faces/tracked (+`frame`) **first**, for pai-attention to aim from; **humans/faces/marks**; eyes/near, eyes/light | `faces` (look) | each look |
| pai-eyes-speaking (mesh mouth, Light-ASD, own speech) | marks; planes; ring JPEGs in a line; mic2/audio | humans/faces/speaking | `mesh` (follow); npu/asd (soon) | each look; ASD 1/s in a line |
| pai-eyes-gaze | marks; full frame | humans/faces/gaze | `gaze_mesh`, `gaze` (follow; 200 ms, E/gaze_worker.rs:51) | each look |
| pai-eyes-who | marks; full-frame region; people.json | eyes/who, eyes/known, humans/familiar | `print` (soon) | ≤ every 2 s |
| pai-eyes-hands | hands/wanted; marks; full frame; bodies | humans/gestures, humans/hands/tracked | `palm`, `hand` (follow; 150 ms, D/eyes.md:3786) | when called |
| pai-eyes-bodies | room/presence; planes | humans/bodies/tracked | npu/body (follow; 300 ms, D/npu.md:884) | ≤ every 100 ms |
| pai-eyes-seems | marks; ≤448 px face square; consent | humans/seems | own `mesh`; npu/expression (soon) | ≤ every 2 s |
| pai-eyes-activity | marks; planes; consent | humans/doing_now | npu/activity (background) | ≤ every 5.25 s |

How the work is grouped:

- **Speaking** keeps its three parts together: they make one verdict from shared per-face windows.
- **Seems** asks for its own mesh, so no 478-point topic is needed.
- **Of the NPU-less processors, presence stays with faces** (brain-v3.md:12, :74). room/activity, stood_up, visits and answered are pai-world's judgements from the senses (:79), so they go there, not into a vision program.
- **Faces folds** `speaking` and `looking` back into faces/tracked for today's readers. `speaking` arrives one look later than today (≤250 ms).

## 2. The frame ring

**Format:** one memfd of 28,655,616 B, about 14 MB of it touched (est.). It holds:
- 16 JPEG slots of 1 MiB: 0.64 s of frames at 25/s, for Light-ASD;
- 3 look slots, each with the 320×256 BGR planar u8 picture (245,760 B, the `faces` input, D/npu.md:215) and the 1280×960 RGB frame for crops.

Each slot has a 4 KiB head: `seq` (odd while written), `frame`, `at_us`, `bytes`.

**Size:** three look slots hold 0.5 s of looks at 4/s, plus the one being written. Readers copy their crop within milliseconds and work on that copy, so a slow detector never holds a slot.

**How a subscriber gets the ring:** once, on the private call **camera/ring**.
- The reply passes the memfd by SCM_RIGHTS, as attachments do (D/bus.md:757-775).
- The memfd is sealed SHRINK|GROW|FUTURE_WRITE|SEAL after its owner maps it writable, so a reader can only map it PROT_READ. The bench checks every way to write it.
- The reply's body gives `gen` and the layout.
- With no path, the topics rule holds and nothing is left in /run.
- Only the callers on the call's CALLERS list can map the ring.

pai-bus needs one addition for this: a kept, mapped attachment. Today's is read once, capped at 4 MiB and fully sealed (bus/src/attach.rs:12-13, :33, :127).

**The announce:** `camera/decoded`, a latest topic sent at least every second (lifespan 1 s). Its fields are `gen`, `frame`, `look` (its slot is look mod 3), `at_us` (the capture stamp), `at_unix_ms`, `width`, `height`, `filled` and `closed`. camera/image gains a `frame` field, which names its JPEG slot.

**Rules:**
- **The writer never waits.** A reader:
  1. checks `seq`;
  2. checks that the slot holds its `frame`;
  3. copies;
  4. checks `seq` again.

  If the slot was overwritten meanwhile, the reader skips it and counts it.
- **On a camera close or permit lapse**, capture zeroes the ring through its own map, says `closed`, and drops the memfd. The next open gets a new memfd and `gen`.
- **Readers** unmap and drop their copies and windows, as M:3140-3160 does today.
- **Consent:** the programs that need consent follow consent/state themselves (D/bus.md:440).

**Cost:**
- **Decode:** once a look, straight into the slot. The 22.65 ms (A55) or 10.16 ms (A76) is paid today already (D/eyes.md:880).
- **The picture:** u8 planes replace f32 ones (E/picture.rs:14-20), so each look writes 0.25 MB instead of 0.98 MB.
- **Light-ASD** keeps its own grey region decodes (D/eyes.md:6383-6391), now reading the JPEG slots.
- **Bandwidth:** about 28 MB/s (est.), from 4 looks/s × (3.94 MB written + 1.5 MB copied), plus 3.5 MB/s of JPEGs each way. That is under 1% of an LPDDR4-class bus; the A733 was not measured.
- **CPU (est., from 2–4 GB/s copies on an A55):**
  - JPEG copies: 0.1–0.2 points of a core;
  - crops: 0.15–0.3 points;
  - the eight processes' leases and wakes: about 1–2.5 points.

## 3. Latency: look to body

**Today on lamp-9e5f** (18 Dec, the libjpeg-turbo arm with a face, 36 ten-second windows; data/eyes-decode-20261218/measure/wholeturbo-1218-1707-face-branch-{1,2}-lines.txt; the line comes from M:4258):

| Stage | p50 | p95 |
|---|---|---|
| frame read, after capture | 35.2 ms | 71.0 ms |
| a look (M:4175), then the body is told (M:4198) | 49.4 ms | 67.5 ms |

A look also takes a frame that is 0–40 ms old. Capture to body is therefore about 105 ms at p50 (est.); it has never been measured end to end.

The look's path holds the mesh (M:3430), the publish (:3497), the prints (:3539, :3597), and the mood and activity offers (:4058, :4118). A look can also be held about 230 ms behind an activity run (E/npu.rs:727-739, :835).

**After the split** the path is:
1. the frame read: 35 ms;
2. the decode, on the first due frame: 22.65 ms (A55);
3. the announce: under 1 ms (est.);
4. `faces` on the NPU: 7.0 ms (D/npu.md:245);
5. choosing the face: about 2 ms (est.);
6. the publish of faces/tracked;
7. pai-attention's hop, from faces/tracked to body/gaze_command: one bus hop and its choice. A few ms (est.), measured in step 0.

That totals about 68 ms at p50 to faces/tracked (est.), plus attention's hop. The mesh, prints, mood, activity, gaze, holds, and camera/image's write and hash (E/camera_image.rs:221) all leave the path.

**Budget:** capture to body/gaze_command with a face, through faces/tracked and pai-attention, p50 ≤ 80 ms and p95 ≤ 130 ms. No step adds more than 5 ms.
- **Step 0 measures both halves:** capture to faces/tracked, and faces/tracked to body/gaze_command.
- **If attention's hop breaks the budget for a face-following reflex,** it goes to the PM as an exception before step 1 (rule 1: one job per program), not as a second writer.
- **The aim is pai-attention's reflex,** under the contract's "What the choice decides": it asks pai-body directly, carries a `skill` claim, obeys `gate/hold`, and ends with one `robot/outcome`. The split only feeds it a face sooner.

## 4. NPU scheduling

**Today:**
- one `Mutex<()>` guards the NPU (N/faces.rs:1414);
- looks try it and are told `busy` at once (:2135-2150), while the other asks block;
- npu/look serves one ask at a time (D/npu.md:184-190);
- the activity hold lives inside the eyes (E/npu.rs:835).

**New:** each ask carries `class` and `deadline_ms`. pai-npu runs the highest class first, and within a class the earliest deadline first.

| Class | Ops | Deadline | When refused `late` |
|---|---|---|---|
| look | faces | 150 ms (D/npu.md:187); 400 ms behind background (E/npu.rs:731) | the CPU's YuNet (M:3348) |
| follow | mesh, gaze(_mesh), palm, hand, pose | 150–300 ms | nothing that look |
| soon | print, expression, asd_* | 0.9–1.2 s (D/npu.md:438, :639) | the print stays due; Blendshape V2 alone; no ASD that second |
| background | activity | 900 ms (D/npu.md:865) | no read; the next in 5.25 s |

- **Late refusals:** pai-npu refuses at once an ask whose deadline is nearer than its op's expected run. The expected run is the p95 of the op's last 64 runs, seeded with 2.3 ms, about 300 ms and 470 ms (D/npu.md:240, :641; E/npu.rs:739).
- **A look waits only behind activity**, as today.
- **Old callers:** an ask with no class gets one from its op, and is answered `busy` as today.
- **npu/look's single thread** becomes a queue.
- **Callers:** pai-npu accepts the new programs as callers (npu_calls.rs:42-89) one build before they ask.

## 5. Migration

Infrastructure comes first, then the detectors from least coupled to most, then capture. Capture goes last because every reader finds the ring through camera/ring, whichever unit serves it. Faces never moves.

| # | What moves (one PR each) | Why here |
|---|---|---|
| 0 | faces/tracked is published first in the look, before the mesh, the prints and the mood and activity offers, with `frame` and its capture stamp. pai-attention aims from it on body/gaze_command (its own builder's step, brain-v3.md:84). The latency line measures capture to faces/tracked, and to body/gaze_command | the win and the baseline |
| 1 | pai-bus: kept, mapped, sealed attachments | no reader yet |
| 2 | the ring inside pai-eyes; camera/decoded; `frame`; marks | its cost, with one reader |
| 3 | pai-npu classes, deadlines and callers | the holds move out first |
| 4 | activity; humans/doing_now's guard and reader list move with it (STAYS_ON_THE_LAMP, NEVER_READ, pai-world its one reader, dropped when the seen-activity yes lapses; contract, "What a person is doing") | 5.25 s; its hold moved in step 3 |
| 5 | bodies | presence already reads them off the bus (D/eyes.md:4829-4830) |
| 6 | seems | its own mesh, friend state and consent |
| 7 | hands | capture follows hands/wanted; a raised hand is said in 1.25 s at p50 (D/eyes.md:3836) |
| 8 | gaze | folds into `looking` |
| 9 | who | eyes/who's server, people.json, the known hold, and the sitting judge's print (E/bus_out.rs:670-689); privacy |
| 10 | speaking | the tightest: 25 fps JPEGs, mic2, and which face the lamp turns to during an answer |
| 11 | capture | the camera helper's caller (msgs/src/camera_calls.rs:23); readers fix /run/pai-eyes-image (seen/src/image_topic.rs:42), so it keeps its name |

**Step 0, as built** (20 Dec, `scholes/brain-vision-split-step0` on `first/brain-v3`, not on a lamp yet): the look says faces/tracked before the mesh, and judges the mouths after the mesh as before ([eyes.md](eyes.md#said-first-in-the-look-step-0)). On the base the publish already came before the prints and the mood and activity offers (§3's list above names them as on the path; only the mesh was before the publish), so faces/tracked comes sooner by about the mesh's time: 4.5 ms p50 a crop on the NPU (D/npu.md, `mesh`, "Measured"). It adds no topic, field or switch: `frame` and the capture stamp on the topic come in step 2. `speaking` comes one look later (≤250 ms): pai-voice takes each word as of the look it is about (`speaking_faces::SPEAKING_LAG`), and pai-attention and pai-world take the newest look's word, 250 ms older. pai-attention doesn't write `body/gaze_command` yet, so the eyes' datagram to the body stays where it was, at the look's end, and the new journal line times capture to faces/tracked and to that datagram. The lamp's A/B is lamp-vision-evals `data/split-step0-20261220/`.

**Each detector step is tested for:**
- **CPU:** a CPU A/B on lamp-9e5f with a face, ABBA. pai-eyes + the new program + pai-npu stay within 0.5 points of before.
- **Latency:** within 5 ms of before.
- **Output:** the same counts (reads a minute; labels on a replay).
- **One build apart** (D/updates.md:3939-3944):
  - a new program stands down while pai-eyes.service has a live publisher on its topic (D/bus.md:854);
  - new eyes without the program leave that topic quiet;
  - readers accept both writers for one build.

**Rollback:** put the build back, and the old eyes run that detector again. The added unit stays, because no round removes a unit (D/updates.md:2854), but it stands down. New units are added in their own build's round (D/updates.md:2921-2945).

## 6. Risks and open questions

[B] marks a question that depends on the owner's pending brain design.

1. **PM:** count the CPU goal as the sum of all vision programs. Otherwise the split alone "lowers" pai-eyes. The split's extra cost is about 1–2.5 points (est.).
2. **Lead:** one crate per part (D/architecture.md:675), or several binaries in crates/eyes? Unit names? Each part needs its install::PRODUCT entry (update/src/install.rs:194).
3. **Bus owner:** F_SEAL_FUTURE_WRITE needs Linux 5.1 or later; the lamp runs 5.15.147 (D/component-qualification.md:14). Later, pai-npu could read the planes in place.
4. **PM/Lead (product):** should a look wait behind Light-ASD instead of going to the CPU? Today 3 looks in 4 go to the CPU during speech (D/npu.md:681-683).
5. **Lead (privacy):** humans/faces/marks puts landmarks on an ordinary topic, which any bus member can read (D/bus.md:431-434). Closed topics are not built yet. Keep it off the bridge.
6. **Where the processors belong, mostly settled by brain-v3.md:**
   - Presence stays a pai-eyes output ("worked out once", :12; `room/presence` to pai-world, :74).
   - room/activity, stood_up, visits and answered are judgements pai-world makes from the senses (:79), so they move there, not into a vision program.
   - **[B]** is left only for what the owner's pending call changes, and for where the folded `speaking` and `looking` fields end up.
7. **[B]** Do the sitting judge's print and the known hold go with who, or behind a private call?
8. **Lead:** decode on an A76 (10.16 against 22.65 ms)? The look thread ran on the small cores in all 25 readings (D/eyes.md:884-885).
9. **PM:** accept "stand down" in place of retiring units, which the updater can't do yet (D/updates.md:2876).
10. **Memory:** the ring is about 14 MB resident, plus eight process baselines. The kit's `check` prints MemAvailable.
11. **PM (contract, before code; guardrail rule 1):** the new topics and service, each with its writer and readers:
   - `camera/decoded`: pai-eyes-capture to faces, speaking, gaze, who, hands, bodies, seems and activity;
   - the private call `camera/ring`: served by pai-eyes-capture, called by the same eight;
   - `humans/faces/marks`: pai-eyes to speaking, gaze, who, hands, seems and activity;
   - `humans/faces/speaking`: pai-eyes-speaking to pai-eyes;
   - `humans/faces/gaze`: pai-eyes-gaze to pai-eyes.

   Steps 1 and 2 start when the PM adds them to the contract.

## 7. The bench kit (built, not run)

The kit, in the pre-release `lampos-rows-11974` (`bench/`): NOTE.txt, build.sh, run.sh, src/main.rs, and bin/ringbench (pinned in bin/SHA256SUMS). It measures the decode, the ring writes and the wipe, and a reader's seals, map, crops and skip rule, on an A55 and an A76. It uses a synthetic 138 KB pattern (4:2:2, DRI 80) and touches no camera.

`run.sh local` passed. A Mac arm64 container passed all 14 PASS lines; its numbers are not the lamp's.

## Measured on lamp-9e5f, 20 Dec 13:31 (`ringbench-1220-1331.txt` in `lampos-rows-11974`)
The bench used a synthetic test pattern, not a picture. It ran beside the running eyes, at a load average of about 9, so the numbers are noisy.
- **The pattern decode is within 5–10% of the camera's real frames:** 18.59 ms against 19.50 ms on an A55 core, and 8.16 ms against 9.06 ms on an A76.
- **Decoding straight into a ring slot, at 4 looks a second:** 8.06 points of an A55 core, against today's 8.60 for decode plus picture (−0.54), because a u8 picture is cheaper than f32. On an A76: 3.51 against 3.62.
- **Every frame's JPEG into the ring at 25 a second:** 0.075 points of an A55 core.
- **Copying a decoded look into the ring instead:** 3.5 ms each, or 1.41 points at 4 looks a second. So decode straight into the slot.
- **All readers' crops** (gaze, mood, print, hands, planes) at 4 looks a second: 0.97 points of an A55 core in total. A reader's JPEG copy at 25 a second: 0.15 points.
- **Safety, 14 of 14 PASS on each core:**
  - readers find the ring sealed, and can't map it writable, write to it, shrink it or punch a hole in it;
  - a reader sees the wipe;
  - no torn copy passes the sequence check;
  - every look read 0.9 s late is skipped.
- **Net estimate:** the ring and crops cost about +0.5 points of an A55 core against today. This doesn't count each new program's baseline, its bus subscriptions or its NPU-call overhead, which are measured per step in the migration.
