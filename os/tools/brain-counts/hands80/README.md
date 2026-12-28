# Where Hands loses the gesture

Offline replay for [the count agreed before the run](https://github.com/autonomous-ai/physical-ai/issues/13080#issuecomment-8157557173).
One vote per series. A held palm, thumbs-up and wave each need their own
name. The bar is 36/40 and **zero** target reports on 40 one-way swipes.
A palm reported during a wave is a wrong kind. A swipe may start with a
real held palm. We still charge it as a false report under the clip label.

## Inputs

- [imsparsh's MIT TV gesture dataset](https://github.com/imsparsh/Gesture-Recognition-Dataset/tree/0ab9ba7f24ffbfd250e6df7f53a13a0ebc26aaac).
  In validation CSV order take the first 15 Stop, first 15 Thumbs Up, first
  40 Left or Right Swipe combined. No training folders. Each series contains
  30 ordered photos. The source specifies no capture rate. Replay at ten
  photos/s, then test sensitivity at 15 and 30. Use distinct indices with
  no padding. Some original files have identical pixels. A second control
  blacks out every repeated picture after its first appearance.
- [NMu11er's group wave](https://commons.wikimedia.org/wiki/File:HandWaveExample.webm)
  (CC BY-SA 4.0) and nine [Wan synthetic waves](https://huggingface.co/datasets/linoyts/wan_waving_hands)
  (Apache 2.0, all except the cartoon mouse), each on its own video clock.
  These are separate groups. One real greeting cannot establish recall on
  people waving at a lamp.

## Run outside the lamp

Run from this directory on a Mac or Linux with Rust, Python 3.11 and Git.
Data, third-party sources, binaries and models stay outside this checkout.
The TV clone alone needs about 3.3 GiB here. The model and movie hashes and
the CSV hash are checked on load. Keep the TV checkout clean at the given SHA.

```sh
set -eu
H=$(mktemp -d)
mkdir "$H/models" "$H/wan"
python3.11 -m venv "$H/venv"
. "$H/venv/bin/activate"
python -m pip install numpy==1.26.4 opencv-python-headless==4.11.0.86 onnxruntime==1.23.2
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
git clone https://github.com/imsparsh/Gesture-Recognition-Dataset "$H/tv"
git -C "$H/tv" checkout --detach 0ab9ba7f24ffbfd250e6df7f53a13a0ebc26aaac
curl -fLsS https://upload.wikimedia.org/wikipedia/commons/5/58/HandWaveExample.webm -o "$H/wan/real.webm"
for i in 0 1 2 3 4 5 6 8 9; do
  curl -fLsS "https://huggingface.co/datasets/linoyts/wan_waving_hands/resolve/a98223cbdc139e14c0dc022f45dcf53c8b1948f6/$i.mp4" -o "$H/wan/$i.mp4"
done
for m in face_detection_yunet/face_detection_yunet_2023mar \
  palm_detection_mediapipe/palm_detection_mediapipe_2023feb \
  handpose_estimation_mediapipe/handpose_estimation_mediapipe_2023feb; do
  curl -fLsS "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/$m.onnx" -o "$H/models/${m##*/}.onnx"
done
python -B -m unittest test_count
rustc --edition 2024 -O runner.rs -o "$H/runner"
python -B count.py "$H" > "$H/looks.jsonl"
python -B report.py < "$H/looks.jsonl"
python -B exposure.py "$H"
```

The reference is [pai-eyes](../../../crates/eyes/src/hands_look.rs) on
`cbce64e725`. Use the tallest YuNet detection at least a tenth of the
image high, as in the product video evaluation. Use the production Rust
crop, palm and hand decoders, pose and tracker against the float
[OpenCV Zoo](https://github.com/opencv/opencv_zoo) models on CPU. No camera,
quantization, detector scheduling, NPU contention, model errors or bus
deadlines are simulated. A detected hand anywhere in the clip establishes
availability of landmarks only. It does not identify the intended hand.

At 8 Hz, even and odd samples feed separate 4 Hz trackers, 125 ms apart.
The 8 Hz tracker sees both. All three require six looks. Doubling the rate
also halves the shortest hold from 1.25 s to 625 ms. Compare the two 4 Hz
phases to isolate start time. The whole image and four overlapping tiles
(2/3 side, 1.5× scale) bypass the face gate and measure landmark recovery
only, never extra votes. Palm pixels are wrist to middle root, measured
on the 192 px palm input for the largest reported hand in each clip.
The measure says nothing about actual metres to the camera.

## Independent temporal baseline

Optional experiment on these exact clips with [MIT HAN Lab's online
MobileNetV2 TSM demo](https://github.com/mit-han-lab/temporal-shift-module/tree/1f6a834b02120441d99fa706b7a13ccc5293c6fa/online_demo).
The external model definition and checkpoint are hash-pinned. Review the
external Python before running. Load tensor weights only. Do not bundle either.

```sh
python -m pip install torch==2.2.2
curl -fLsS https://raw.githubusercontent.com/mit-han-lab/temporal-shift-module/1f6a834b02120441d99fa706b7a13ccc5293c6fa/online_demo/mobilenet_v2_tsm.py -o "$H/mobilenet_v2_tsm.py"
curl -fLsS https://hanlab18.mit.edu/projects/tsm/models/mobilenetv2_jester_online.pth.tar -o "$H/tsm.pth"
python -B candidate.py "$H"
```

Reset the temporal state at the start of each clip. RGB, short side 256,
224 centre crop and ImageNet normalization. Pick the largest mean logit
over the entire clip, among all 27 classes. Use Stop Sign, Thumb Up and
Shaking Hand (only a proxy for a wave). Any of those three on a swipe is a
false call. This comparison gets to see the end of each clip. A live
detector has no such boundary and also needs testing on long quiet scenes.

## Can the existing landmarks carry a better answer?

A second optional control fits a small random forest to the strongest
(largest palm) 4 Hz observations from the first 30 **training** series of
each of the five TV classes. It uses the open and thumb fractions, hand
centre, wrist and middle fingertip travel, extent and displacement in
palm lengths. No face coordinates, images, paths or person IDs are saved.
Missed looks are skipped. The hand can switch where two people are present.

There are no waves in TV training. For a deliberately simple motion proxy,
append the reverse of each training swipe that has at least two observations.
This always returns to its start, a limitation on real motion. No validation
clip supplies training examples. A missing test hand counts as a miss on a
positive, and as silence on a negative. This model also knows clip boundaries.

```sh
python -m pip install scikit-learn==1.6.1 scipy==1.17.1
python -B motion.py extract "$H" > "$H/features.jsonl"
python -B motion.py fit "$H/features.jsonl"
```

See [the measured results](results.md). Neither experiment changes what a
running lamp says.
