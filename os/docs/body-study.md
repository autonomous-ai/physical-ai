# The body study: masses, tipping, torque and reach

The lamp's body, worked out from its CAD, for wide, fast moves that stay safe: no tipping, and
the servos' lifetime kept (the PM's 12:35 and 12:42 on #12464, 23 Dec 2026). The numbers come from
the scripts in [`tools/body-study`](../tools/body-study); `results/` holds their output.

**Nothing here is weighed.** Until the hardware side answers #12610 (the native CAD's materials,
a weighed lamp, the plate), every mass is the CAD's by volume, and the files are
`measurement: "stand_in"`.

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

- **Missing from the totals:** the speaker, fan, camera, mics, the HAT, the buck converter, wiring, screws, the silicone pad and the steel plate.
- **The real lamp is heavier at the base, by at least about 0.5 kg.** v1 shipped its 29 recordings for months without a fall. Played at their recorded speed on the CAD masses alone, `shock` and `acknowledge` would tip (below). With 0.5 kg low in the base, every one stands.
- **The URDF's old estimate** is 1.49 kg, with every centre of mass at its joint. The spec's 7 kg doesn't fit this CAD.
- **The steel plate:** `components.md` says "5 mm thick, ~3 kg". A 5 mm steel disc of 3 kg is about 312 mm across, and the base is about 183 mm square, so the largest that fits weighs about 0.9–1.1 kg. The study takes 1.0 kg on the base floor, as an assumption.
- **The footprint:** four feet, their centres on a 152.4 mm square on the yaw axis. That's not the 100 mm circle the first software's model uses.

The model goes to `pai-body` in `pai-lean`'s own schema:
- `deploy/robots/lamp/lean-cad.json`, and `lean-cad-plate.json` with the plate.
- `deploy/robots/lamp/body-study.json` holds what that schema has no field for yet: each part's inertia, the plate, the feet and the joint stops.
- `gen_model.py` writes them.
- `pai-lean` loads both and gives the same centre of mass as the study: v1's centre pose at (−13.1, −0.5) mm.

## Standing still

The lamp **tips backwards**: the head and the upper arm leaning back over the base. Forward and
sideways there is room. Distance of the centre of mass inside the feet's square, in mm
(`safety.py`):

| pose (URDF degrees) | carriers aluminium | + 0.5 kg in the base | + 1.0 kg plate |
|---|---|---|---|
| v2 stand (lamp-06c1) | 70 | 71 | 72 |
| v1 centre (yaw 0, pitch 45, elbow 77, head 21, roll 12) | 63 | 66 | 67 |
| v1 desk look | 49 | 54 | 58 |
| stretched forward (pitch 121, elbow −20, head 0) | 42 | 48 | 52 |
| stretched back (pitch −4, elbow 139, head −63) | **−16: tips** | 1 | 12 |
| worst in v1's clamp (pitch −4, elbow 139, head −28) | **−17.5** | −0.5 | 11 |
| worst in v1's used range, a grid corner (pitch 16, elbow 130, head −59) | **−8** | 7 | 18 |
| **worst frame of v1's 29 recordings** (`stretching`) | **16** | 27 | 34 |

Over a grid of v1's clamp, the feet check (10 mm inside, `envelope.py`) refuses **15.6%** of
poses on the CAD masses. With the plate it refuses none.

## Moving fast

A swing pushes on the base. For each joint alone, starting from rest, this is the largest
angular acceleration that keeps the zero-moment point 10 mm inside the feet (rad/s², CAD masses,
carriers aluminium):

| pose | base yaw | base pitch | elbow | head pitch | head roll |
|---|---|---|---|---|---|
| v2 stand | 218 | **24** | 62 | 172 | 508 |
| v1 centre | 235 | **22** | 51 | 230 | 580 |
| v1 desk look | 84 | **18** | 61 | 531 | 739 |
| stretched forward | 144 | 86 | 238 | > 2,000 | > 2,000 |
| stretched back | 0: already tips | 0 | 0 | 0 | 0 |
| v1 desk look, + 0.5 kg in the base | 103 | 24 | 84 | 614 | 904 |

- **How the servo's register converts:** its acceleration unit is 100 steps/s² (Feetech's datasheet), so the register comes to about 0.153 rad/s² a step. That's 60 ≈ 9 rad/s² (lamp-4ace's unit), **100 ≈ 15**, **150 ≈ 23**, and 254 ≈ 39 (the servo's default, v1's).
- **Base pitch binds.** 150 is just past the CAD-only limit at the desk look (18), and inside it once the base carries the half kilogram v1's recordings imply (24).
- **Yaw, elbow and head** have room for 254 in every pose but the stretched-back one.
- **A yaw spinning at the servo's top speed** (270°/s, no load, 12 V) pulls the centre outwards. It stays 32 mm or more inside the feet in every pose but the stretched-back one.
- **The recordings at their recorded speed** (`recordings.py`; accelerations by differences over 0.1 s) on the CAD masses alone:
  - `shock` goes 6 mm past the feet, and `acknowledge` 1 mm;
  - `music_hype` keeps 7 mm and `laugh` 11 mm;
  - the rest keep 14 mm or more.
  - With 0.5 kg in the base, the worst is 8 mm inside.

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
- **Far left and far right: all the way round**, near level (v1 used: 176° left and 177° right, within 20° of level). **v2 today: 29° each way.**
- **Behind itself: yes**, 171° round at 25° up (yaw −46, base pitch 16, elbow 120, head pitch −59, roll −39). **v2 today: no.**

## Self-collision

(The CAD sweep's per-joint stops and the grid over v1's clamp go here.)

## What this allows, until the lamp is weighed

1. **Tipping:** check each pose and clip with `pai-lean` on `lean-cad.json`, the real feet square with a 10 mm margin, in place of v1's 22 mm radius. Every frame of v1's recordings passes it. Over v1's clamp it refuses 15.6% of poses.
2. **Acceleration:** base pitch at most **100** (≈ 15 rad/s²) until the base is weighed. That rises to 150 once #12610 confirms the half kilogram. The other four joints go up to the servo's 254.
3. **Holding:** don't hold a pose in the base pitch's over-rated regions above. Pass through them.
4. **Speed:** the servo's own top speed (270°/s unloaded at 12 V; less under load), not v2's 26°/s.
5. **Range:** v1's clamp (`SAFETY.md`), less what point 1 and the collision sweep refuse.

These go wider once #12610's weights are in. The plate alone adds about 28 mm at the back.
