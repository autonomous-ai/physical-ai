# The activity read's last layer

What `pai-eyes` names a person's activity with (`os/crates/eyes/src/doing_now/head.rs`): seven rows of 768 numbers over
Perception Encoder Core B16's embedding. Runs on a computer, never on a lamp.

1. `read.py`: the eyes' own steps in Python, from a photo to the encoder's input, and the encoder in float (timm).
2. `sets.py`: photos with a word for the person in them, to a set of embeddings.
3. `fit.py`: the next layer from the one in `head.rs`, with the photos the old one hadn't seen.
4. `head_rs.py`: writes `head.rs` from `fit.py`'s JSON, which is kept in `models/activity/`.

It needs `torch`, `timm`, `opencv-python-headless`, `pillow` and `numpy`, and YuNet's pinned file as `$YUNET`. The sets,
their licences and the counts: [`models/activity/SOURCE.md`](../../activity/SOURCE.md). No photo is kept here.
