# Two offline checks for the eyes

These checks answer two questions. Can the model tell a look into the camera from a look just outside the lamp's cone? When two faces share a soundtrack, does it pick the one speaking?

Use local research copies under the data providers' terms. Keep the recordings, photos, derived frames and model weights outside the repository. Only counts go on the issue. Nothing here runs on a lamp.

From `os/`, build the replay and run the tests. The Python checks used Python 3.11, FFmpeg on PATH and these packages in an isolated environment.

```sh
cargo build --locked -p pai-eyes --example gaze_replay
python -m pip install numpy==1.26.4 torch==2.2.2 torchvision==0.17.2 safetensors==0.8.0 onnx==1.16.2 onnxruntime==1.19.2 opencv-python-headless==4.11.0.86 scipy==1.17.1 python_speech_features==0.6
python -m unittest discover -s tools/eyes-model-count
```

## 100 looks

Use Smith, Yin, Feiner and Nayar's [Columbia Gaze Data Set](https://cave.cs.columbia.edu/repository/ColumbiaGazeDataSet) for noncommercial research. Point `$PHOTOS` at the extracted directory containing `0001/` through `0050/`. Put the two ONNX files for YuNet and Face Mesh listed in `deploy/product/models.json` in `$MODELS`. Save [ptgaze's ETH-XGaze ResNet-18](https://huggingface.co/hysts/ptgaze-eth-xgaze-resnet18) there as `eth.safetensors`. Use a fresh private `$OUT` for each run.

```sh
python tools/eyes-model-count/export_gaze.py "$MODELS"
python tools/eyes-model-count/photos.py "$PHOTOS" "$OUT" "$MODELS" target/debug/examples/gaze_replay
```

Each of the first 50 people contributes a pair at the same head pose. The poses cycle through −30°, −15°, 0°, 15° and 30°. One target is the lens. The other is at ±15° horizontal and ±10° vertical, about 18° away. The signs cycle independently of model output. These are static targets, not a test of motion, darkness or gaze at a specific object.

The replay fits the whole image to 1536 × 1024, runs the detector and mesh and reads the float model on the lamp's normalized patch. The count uses the angle of each photo at the existing 16° boundary. Missing reads count as misses. The temporal vote would mix different photos. The four outputs distinguish the network alone, the mesh alone, the combined map and the product blend. A missing network never earns credit for a mesh fallback in the network column.

## 40 paired clips and controls

Use Donley et al.'s [EasyCom](https://github.com/facebookresearch/EasyComDataset/tree/91b0ff14d7bc495e984879cf8ef271769c195f4e) (CC BY-NC 4.0). Point `$MAIN` to `Main/` with the actual files from Git LFS. For `Session_2/02-00-311`, `Session_3/02-00-318`, `Session_6/02-00-327` and `Session_12/01-00-273`, use `Video_Compressed` MP4, `Face_Bounding_Boxes` and `Speech_Transcriptions` JSON. The optional close-mic check also needs all the matching `Close_Microphone_Audio` WAVs.

Point `$LIGHT` at a trusted checkout of [Liao et al.'s Light-ASD](https://github.com/Junhua-Liao/Light-ASD/tree/ed38c232de5efe0261dbd68627c0ade7cdfe14eb). The script imports its Python model and loads its public AVA weights. The lamp's 14-meeting fine-tune has a different head and encoders. Never mix the two.

```sh
python tools/eyes-model-count/pairs.py "$MAIN" "$LIGHT" "$OUT/room.jsonl"
python tools/eyes-model-count/pairs.py "$MAIN" "$LIGHT" "$OUT/peak.jsonl" --peak
python tools/eyes-model-count/pairs.py "$MAIN" "$LIGHT" "$OUT/close.jsonl" --close
```

Scan forward for disjoint seconds with exactly two consistent face IDs and one annotated speaker throughout. Keep the first five seconds per side per session for the balanced count. Also count every eligible second, including cases when the speaker is outside the pair. The same utterance can supply several seconds. These are four conversations, not 40 independent conversations.

Boxes use the full video coordinates including the side panel. Sample the 20 Hz frames at 25 Hz, smooth the boxes, cut the center 112 pixels from a 224-pixel crop and give both tracks the same 16 kHz mono sound. Count a face when the public model's speaking logit is positive in at least 13 of 25 frames. Only the correct face alone counts. The separate rank diagnostic compares mean logits assuming one of the two must be speaking. It cannot handle a third voice or overlapping talk.

`--peak` changes only the gain, once per recording. `--close` supplies both faces with the same peak-normalized sum of all available close microphones. It skips outside voices because the camera wearer has no close microphone. Both are offline controls, not changes to the lamp.
