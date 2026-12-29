# A sent "stop" model on a lamp's recordings

`stops.py` scores today's stop model and a sent ONNX model on recordings that stay on the computer they are on, and prints counts and times only. Its use and its two counting rules are in its head. `python3 -B stops.py --try` checks the counting on a made recording. `theirs.py` reads the sent model's `model.json`, form `features` or `audio`: an ONNX file, and no program that came with it.
