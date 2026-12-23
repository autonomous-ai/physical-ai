# The body study: masses, tipping, torque and reach

The lamp's body, worked out from its CAD, for wide, fast moves that stay safe: no tipping, and
the servos' lifetime kept (the PM's 12:35 and 12:42 on #12464, 23 Dec 2026). The numbers come from
the scripts in [`tools/body-study`](../tools/body-study); `results/` holds their output.

**Nothing here is weighed.** The moving parts' masses are the CAD's by volume. The whole lamp is
taken at the spec's 7 kg, and every result is given twice, **with and without the 3 kg plate**, so
the plate can't hold the study (the PM's 14:0x). The hardware side's real weights (#12610) replace
these when they come. The model files are `measurement: "stand_in"`.

## Units

Joint angles below are **the URDF's degrees: from the middle of each joint's calibrated range**,
which is what the lean file's `angle_zero_rad` encodes (`units.py`, the one place they convert).

- **v1's numbers** (its recordings, aim presets and `SAFETY.md` `joint_limits`) are −100..100 of each calibrated range (`hal/calibration/robots/hal_follower/hal.json`; `v1-verdicts.md`, HAL-4.14). One v1 unit is 1.067° of base yaw, 1.800° of base pitch and elbow, 0.706° of head pitch and 1.157° of head roll.
- **v2's numbers** are encoder counts. The angle is (count − 2048) × 360/4096, less the joint's zero.
- **v2's stand pose,** lamp-06c1's `--stand 1772,2057,2034,2657,2602`, is head pitch −43.5°, roll 10.5°, yaw −2.4°, base pitch 53.6° and elbow 48.7°.

## What the model is

- **Geometry:** the joint frames of `robots/lamp/urdf/lamp.urdf`. The assembly (`robots/lamp/hardware/cad/step/lamp.stp`) matches them to within 0.25 mm at the shoulder, elbow and wrist, and 1.1° on the roll axis.
- **Masses** (`stepmass.py`, `aggregate.py`, `lamp_mass_properties.json`):
  - The STEP parts are open shells, sewn and closed, and volume × density gives each part's mass.
  - Densities: the servo carriers (both arms, the swivel, the neck, cap-servo and the U bracket) are aluminium 6061 at 2.70 g/cm³, as the hardware README says. The rest is printed, solid, at 1.24 g/cm³.
  - Each servo is 55 g, and the bearings are steel.
  - The STEP files carry no material ("Generic", 1 g/cm³), so this split is an assumption.

| link | carried by | mass (g), printed / carriers aluminium | centre of mass at the CAD pose (mm, base frame) |
|---|---|---|---|
| base | the desk | 764 | (1.0, 0.7, 33.4) |
| swivel | base yaw | 132 / 223 | (0.4, −0.3, 76.6) |
| lower arm | base pitch | 275 / 508 | (−44.3, 0.1, 142.9) |
| upper arm | elbow | 254 / 424 | (−56.8, −0.5, 228.9) |
| neck | head pitch | 26 / 56 | (−24.1, 0.0, 294.7) |
| head | head roll | 280 | (4.9, 1.8, 340.4) |
| **total** | | **1,731 / 2,256** | |

- **The two cases** (`safety.py`, `CASE_PLATE` and `CASE_NO_PLATE`):
  - **with the plate, 7.0 kg:** the CAD's 2.26 kg, the 3 kg plate on the base floor (its centre 2.5 mm up), and the 1.74 kg the CAD lacks (the speaker, fan, camera, mics, HAT, buck converter, wiring and screws), 25 mm up inside the base;
  - **without the plate, 4.0 kg:** the same without the plate;
  - **the CAD alone, 2.26 kg,** is given beside them as the pessimistic floor.
- **The 1.74 kg is plausible.** v1 shipped its 29 recordings for months without a fall. On the CAD alone, `shock` and `acknowledge` would tip at their recorded speed (below), so the real base carries at least about 0.5 kg the CAD lacks.
- **The URDF's old estimate** is 1.49 kg, with every centre of mass at its joint.
- **The steel plate:** `components.md` says "5 mm thick, ~3 kg". A 5 mm steel disc of 3 kg is about 312 mm across, wider than the base's 183 mm square. The largest that fits weighs about 1.0 kg, so #12610 asks what it really is. The study takes 3 kg as the PM asks.
- **The footprint:** four feet, their centres on a 152.4 mm square on the yaw axis. That's not the 100 mm circle the first software's model uses.

The model goes to `pai-body` in `pai-lean`'s own schema:
- `deploy/robots/lamp/lean-cad.json` (4.0 kg, without the plate) and `lean-cad-plate.json` (7.0 kg).
- `deploy/robots/lamp/body-study.json` holds what that schema has no field for yet: each part's inertia, the plate, the feet and the joint stops.
- `gen_model.py` writes them.
- `pai-lean` loads both and gives the same centres of mass as the study.

## Standing still

The lamp tips only **backwards**: the head and the upper arm leaning back over the base. Forward
and sideways there is room. Distance of the centre of mass inside the feet's square, in mm
(`safety.py`, `envelope.py`, `recordings.py`):

| pose (URDF degrees) | without the plate (4.0 kg) | with the plate (7.0 kg) | the CAD alone (2.26 kg) |
|---|---|---|---|
| v2 stand (lamp-06c1) | 73 | 74 | 70 |
| v1 centre (yaw 0, pitch 45, elbow 77, head 21, roll 12) | 69 | 72 | 63 |
| v1 desk look | 61 | 68 | 49 |
| stretched forward (pitch 121, elbow −20, head 0; not reachable: the head meets the desk) | 57 | 65 | 42 |
| stretched back (pitch −4, elbow 139, head −63) | 24 | 46 | **−16: tips** |
| worst in v1's clamp (pitch −4, elbow 139, head −28) | **23** | **46** | **−17.5** |
| worst in v1's used range, a grid corner (pitch 16, elbow 130, head −59) | 29 | 49 | −8 |
| worst frame of v1's 29 recordings, standing | 42 | 57 | 16 |

**With the spec's mass, nothing inside v1's clamp tips standing,** with or without the plate:
the feet check (10 mm inside, over a grid of 24,990 poses) refuses none. Only the CAD alone tips,
at the clamp's stretched-back corner.

## Moving fast

A swing pushes on the base. For each joint alone, starting from rest, this is the largest
angular acceleration that keeps the zero-moment point 10 mm inside the feet (rad/s²):

| pose | base yaw | base pitch | elbow | head pitch | head roll |
|---|---|---|---|---|---|
| **without the plate (4.0 kg)** | | | | | |
| v2 stand | 386 | 45 | 106 | 294 | 902 |
| v1 centre | 418 | 44 | 101 | 452 | 1,032 |
| v1 desk look | 150 | **40** | 141 | 822 | 1,314 |
| stretched forward | 256 | 184 | 571 | 1,892 | > 2,000 |
| stretched back | 125 | **15** | 36 | 108 | > 2,000 |
| **with the plate (7.0 kg)** | | | | | |
| v2 stand | 676 | 80 | 181 | 503 | 1,580 |
| v1 desk look | 262 | 79 | 232 | 1,324 | > 2,000 |
| stretched back | 220 | **69** | 165 | 488 | > 2,000 |

- **How the servo's register converts:** its acceleration unit is 100 steps/s² (Feetech's datasheet), so the register comes to about 0.153 rad/s² a step. That's 60 ≈ 9 rad/s² (lamp-4ace's unit), 100 ≈ 15, **150 ≈ 23**, and **254 ≈ 39** (the servo's default, v1's).
- **Without the plate,** the base pitch takes 150 anywhere and 254 almost anywhere (upright 44–45, the desk look 40). Only the clamp's stretched-back corner stays under 100 (15). Yaw, elbow and head take 254 everywhere.
- **With the plate,** every joint takes 254 everywhere.
- **A yaw spinning at the servo's top speed** (270°/s, no load, 12 V) pulls the centre outwards. Without the plate it stays 51 mm or more inside the feet, and 12 mm stretched back.
- **The recordings at their recorded speed** (`recordings.py`; accelerations by differences over 0.1 s):
  - every one stands: the worst is `shock`, 29 mm inside without the plate and 49 with it;
  - on the CAD alone, `shock` goes 6 mm past the feet and `acknowledge` 1 mm.

## The servos

The lamp's five servos are STS3215 **C018**: 12 V, 30 kg·cm (2.94 N·m) at stall, **10 kg·cm
(0.98 N·m) rated**, and 0.222 s per 60° unloaded. v1's 60% torque cap (`SAFETY.md`) holds the yaw,
base pitch and elbow to 1.76 N·m. Gravity load on each joint, N·m (CAD, carriers aluminium):

| joint | v2 stand | v1 centre | v1 desk look | stretched back | worst in v1's clamp | worst frame of v1's recordings |
|---|---|---|---|---|---|---|
| base pitch | 0.13 | 0.30 | 0.59 | **2.06 (210% of rated, over the 60% cap)** | **2.08** | **1.33** (`stretching`) |
| elbow | 0.59 | 0.34 | 0.58 | 0.75 | 0.78 | — |
| head pitch | 0.19 | 0.24 | 0.24 | 0.22 | 0.25 | — |
| head roll | 0.01 | 0.01 | 0.01 | 0.00 | 0.09 | — |
| base yaw | 0 (vertical axis) | 0 | 0 | 0 | 0 | — |

- **Where the base pitch holds more than its rated torque** (any head pitch). That's 41% of v1's clamp grid:
  - leaning back: base pitch under about 50° with the elbow above about **2.2 × base pitch + 15°**;
  - leaning far forward: base pitch about 90° and beyond.
  - Between them, base pitch 60–80°, it holds under rated at any elbow. v2's stand is at 53.6° with the elbow at 48.7°, at 0.13 N·m.
- **Heat and life:** a joint holding more than its rated torque heats, and its life shortens with time spent there. So those poses are fine to pass through, not to hold. The temperature guard and the stall cut stay as they are.
- **Power:** five servos at stall draw 13.5 A, against one 12 V 5 A adaptor shared with the computer and the speaker. Several joints accelerating hard at once can sag the supply. Stagger hard starts rather than raising all five together.

## What the camera sees

- **The camera's axis is the head's +x.** I fitted it on v1's aim presets in real angles: `desk` looks 41° down, `wall` 24° up, `user` 16° up, and `left`/`right` level, 95° to each side.
- **Its frame** is 78° across (`components.md`, `pai-eyes`' `FOCAL_SHARE`), and 62.5° up and down at 1280×960.
- **Not modelled:** the lamp hiding part of its own view. Self-collision is in the next section.

| range | camera axis up/down | left/right | directions in view | straight down | straight up | behind |
|---|---|---|---|---|---|---|
| **v2 today** (`REACH_CAP` around lamp-06c1's stand) | **13° to 31° up: it never looks down** | ±30° | 23.5% | no | no | no |
| v1 used (its 29 recordings' range) | 87° down to 87° up | all round | 100% | yes | yes | yes |
| v1 clamp (`SAFETY.md`) | 84° down to 84° up | all round | 100% | yes | yes | yes |

The product owner's questions, within v1's used range and 10 mm inside the feet, in URDF degrees
(`answers.py`, `level.py`):

- **Straight down at the desk, close enough to read a page: yes.** At yaw −46, base pitch 64, elbow 19, head pitch 22, roll 12 the camera looks 87° down from about 20 cm above the desk. Its picture then covers about 32 × 24 cm at about 4 pixels a millimetre. **v2 today: no.**
- **Straight up at the ceiling: yes** (yaw −46, base pitch 35, elbow 90, head pitch −59, roll 12: 87° up). **v2 today: no;** the top of its picture is 62° up.
- **Far left and far right: all the way round**, near level, with nothing touching (the sweep). 176° left at 16° up (yaw −31, base pitch 16, elbow 130, head pitch −59, roll −39), and 176° right at 18° up (yaw 30, roll 53, the rest the same). Plain sideways, 90° each way, as v1's `left` and `right` presets do. **v2 today: 29° each way.**
- **Behind itself: yes**, 171° round at 25° up (yaw −46, base pitch 16, elbow 120, head pitch −59, roll −39). **v2 today: no.**

## Self-collision

The CAD swept for the head and arm meeting the base, each other or the desk (`sweep.py`,
`stops2.py`, `grid2.py`, `posecheck.py`; `results/stops.json`, `grid_overlaps.json`, `posecheck.json`).
- **How:** each link's solids from `lamp.stp`, meshed at 0.2 mm and sampled at about 1 mm (1.8 M points), moved by the URDF's kinematics, with nearest-point gaps by KD-tree. A sampled gap can read up to about 0.5 mm wide, so **under 0.3 mm means the surfaces cross.**
- **The designed running gaps:** arm-1 passes the swivel and arm-2 at a constant 0.5 mm, and the neck passes arm-2 at 1.8–3.4 mm. They are not hits.

**Each joint alone** (2° steps; the first overlap, from v1's centre and from the CAD pose):

| joint | from v1's centre (URDF °) | from the CAD pose | what meets |
|---|---|---|---|
| base yaw | none within ±180 | none | spins freely |
| base pitch + | 129 | 130 | the head shell on the desk |
| base pitch − | −25 | −26 | arm-1 on the base shell |
| elbow + | none within 180° of the start | 195 | the head on the desk (CAD pose) |
| elbow − | 11 | −25 | the head shell on arm-1 (v1's centre); arm-1 on arm-2 |
| head pitch + | 49 | 44 | the head on arm-2 / arm-1 |
| head pitch − | −111 | −110 | the neck on arm-2 |
| head roll ± | none (the head and neck stay 1.75 mm apart all round) | none | — |

**v1's clamp alone is not safe.** Over a grid of it (22,400 poses: yaw ±112, base pitch −3.6..120.6,
elbow −19.8..138.6, head pitch −62.9..40.3, roll ±69), **4,142 poses (18.5%) overlap.** Every one involves
the head: into the desk (about 1,750 poses), against arm-1 or its bearing (1,680), the swivel or the shoulder servo
(1,430), or the base shell (1,240). The worst is base pitch 120.6 with the elbow at −19.8, the head 71–83 mm through
the base and the desk. So the stops are not per-joint limits: a pose is checked whole.

**The poses this study names:**
- v2's stand, v1's eight aim presets, and the answers' straight down, straight up and behind all stand clear (at most the designed gaps).
- The "stretched forward" pose of the tipping tables does not: the head is 19 mm into the desk.

**A quick check, as spheres** (`spheres.py`, `results/spheres.json`): each link's cloud covered by
128 spheres in its own URDF frame (k-means, each radius its farthest point plus 1 mm). The check tests the
head and neck against the base, swivel and arm-1, the upper arm against the base and swivel, and every
moving link against the desk. The head and arm-2 never meet in the sweep, so that pair is left out: at
the wrist their spheres always touch.
- **On the grid:** it catches all 4,142 overlaps and refuses 888 poses besides (4.0%), 695 of them closer than 2 mm on the cloud.
- **Between the grid's points** (`between.py`, `results/between.json`; 3,000 random poses inside the
  swept range, 466 of which overlap on the cloud), it misses none and refuses 117 besides (3.9%). The grid
  cell read whole (colliding when any of its 32 corners does) misses none either, but refuses 337 besides (11.2%).

## The whole-arm aim against these limits

`aimcheck/` (a host-only crate on `pai-body` and `pai-lean`) prints what `pai-body`'s `aim` makes of 396 looks:
- every 15° round;
- every 10° from 80° down to 70° up;
- seven close looks;
- the five named moves.

For each it gives the counts and every frame of `aim::frames` from the stand, with `pai-lean`'s tipping and
joint loads on `lean-cad.json` and `lean-cad-plate.json`. Then `aimcheck.py` checks every frame on the cloud
(`results/aim_check.json`).

- **Tipping, loads, speed: inside.** Worst clearance standing 57.6 mm (4.0 kg) / 65.6 mm (7.0 kg), moving
  51.9 / 62.3 mm. The most a look holds is 0.72 N·m, under the servo's rated 0.98. The peak while moving is 0.93 N·m.
  Speed is at most 1.15 rad/s and acceleration 3.4 rad/s², against the servo's 4.7 rad/s and the 23 rad/s² of acceleration 150.
- **Self-collision: 32 of the 396 looks end with the head in the lamp or the desk.** Every frame that overlaps belongs to one of
  those 32 looks, so the ease from the stand adds none.
  - **All seven close looks, `aim_desk` among them:** at counts 1861, 2783, 1981, 2040, 2198, the head meets the base shell, and 33 of its 63 frames overlap.
  - **24 looks behind, 150° to 180° round, from 80° down to 20° up:** the head meets the base, swivel or arm-1. The ones from 10° up also take the head 2.8 to 4.9 mm into the desk on the way. The close look 90° left ends 6.7 mm into it.
  - **The other four named moves stand clear,** `aim_wall` within 1.8 mm.
- The sphere check refuses all 32 of those, and 6 of the other 364.

## What this allows, until the lamp is weighed

1. **Tipping:** check each pose and clip with `pai-lean` on `lean-cad.json` (4.0 kg, the stricter case), the real feet square with a 10 mm margin, in place of v1's 22 mm radius. Inside v1's clamp it refuses nothing, and it still guards what goes beyond it.
2. **Acceleration:** base pitch at most **150** (≈ 23 rad/s²) without the plate, which is safe everywhere but the clamp's stretched-back corner (there 15 rad/s²). The other four joints, and every joint with the plate, up to the servo's 254.
3. **Holding:** don't hold a pose in the base pitch's over-rated regions (above). Pass through them.
4. **Speed:** the servo's own top speed (270°/s unloaded at 12 V; less under load), not v2's 26°/s.
5. **Range:** v1's clamp (`SAFETY.md`, Mood's table), less the 18.5% of it that overlaps. Check each pose and clip against the sweep (`posecheck.py`, or the grid in `grid_overlaps.json`) until `pai-body` carries a collision model of its own.

These go wider, or narrower, once #12610's weights are in. The plate adds about 22 mm at the back.
