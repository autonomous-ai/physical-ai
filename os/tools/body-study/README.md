# The body study's tools

What [`docs/body-study.md`](../../docs/body-study.md) is computed with. None of these touch a lamp.

## The kinematics and the safety sums (plain Python 3.12, no packages)

| script | what it does |
|---|---|
| `units.py` | The one place joint units convert: v1's −100..100 numbers and v2's encoder counts to the URDF's degrees (from the middle of each calibrated range, as `deploy/lamp-4ace/lean-first-software.json`'s zeros say). |
| `fk.py` | Forward kinematics of `robots/lamp/urdf/lamp.urdf`. |
| `presets.py` | The head's axes at v1's aim presets: the camera looks along the head's +x. |
| `safety.py` | On the CAD masses (`lamp_mass_properties.json`): the centre of mass against the feet, the zero-moment point under one joint's acceleration, and each joint's gravity and inertia torque. Writes `results/safety.json`. |
| `let_go.py TODAY [NEW]` | Which way a raised arm falls when a run ends in the middle of a quick move, in MuJoCo (`pip install mujoco`), on what the body's own test wrote (#12964). |
| `envelope.py` | Over v1's clamp: what the feet check refuses, and where the base pitch holds more than its rated torque. |
| `recordings.py DIR` | Every frame of v1's recordings (`hal/recordings/*.csv` from the v1 tree), standing and at its recorded speed. |
| `acts_load.py [DIR ...]` | How hard each act of the library works the shoulder, held and moving, and how near it comes to tipping, laid over a stand as the body plays it. `crates/body/tools/lighter.py` rounds off what is too much. |
| `cover.py`, `level.py`, `answers.py` | What the camera can see over a joint range, and the poses that answer "straight down, straight up, left, right, behind". |
| `gen_model.py` | Writes `deploy/robots/lamp/lean-cad.json`, `lean-cad-plate.json` and `body-study.json`. |

Run each with `python3 -I SCRIPT`, from this folder or any other.

## The CAD's mass properties (OCCT)

`stepmass.py`, `placements.py`, `footprint.py`, `areas.py`, `aggregate.py` and the sweep scripts
read the STEP files. They are Git LFS files, so fetch them first (the `.stp` pointers in
`robots/lamp/hardware/cad/step/` give each file's sha256). Then, in a venv of their own:

```sh
uv venv --python 3.12 && uv pip install cadquery-ocp numpy scipy
.venv/bin/python -I stepmass.py OUT.json FILE.stp...
```
Each script's first lines give its arguments. The sweep (`cloud.py` builds the point cloud, then `stops2.py`,
`grid2.py`, `gridsum.py` and `posecheck.py`) reads that cloud and `lamp_mass_properties.json`.
So do the quick check and the aim's check:

| script | what it does |
|---|---|
| `spheres.py CLOUD PROPS GRID OUT [K]` | Covers each link's cloud with K spheres (128 in `results/spheres.json`) and checks them against the grid. |
| `between.py CLOUD PROPS GRID SPHERES OUT [N]` | N random poses between the grid's points: the cloud's verdict against the spheres' and the grid cell's. |
| `aimcheck/` then `aimcheck.py CLOUD PROPS LOOKS OUT` | `cargo run --release --manifest-path aimcheck/Cargo.toml -- ../../deploy/robots/lamp/lean-cad.json ../../deploy/robots/lamp/lean-cad-plate.json > LOOKS` prints `pai-body`'s aim for 396 looks with every frame of its move, then `aimcheck.py` checks each frame on the cloud. |

`lamp_mass_properties.json` here is that output, with cadquery-ocp 8.0.1.1 and numpy 2.5.5. It
holds every part's volume, centroid and inertia, each link's mass, centre of mass and inertia in
its own URDF frame, the fit of the assembly to the URDF, and the feet.
