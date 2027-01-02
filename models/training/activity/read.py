"""The eyes' activity read, step by step as os/crates/eyes/src/doing_now.rs does it, in float on this Mac.

photo -> 1280x960 camera frame (padded, never stretched) -> 320x240 by nearest pixel (picture.rs)
-> YuNet's tallest face -> the square 7 face heights wide round it, or the middle square (doing_now::around)
-> 256 square by Pillow's bilinear -> PE-Core B16 -> unit vector -> the head's W x + b, softmax -> named at 0.35.
"""
import math, os, re
from pathlib import Path
import cv2, numpy as np, timm, torch
from PIL import Image

REPO = Path(__file__).resolve().parents[3]
YUNET = os.environ.get("YUNET", "face_detection_yunet_2023mar.onnx")  # the product's pinned file
AROUND, NAMED_FROM = 7.0, 0.35
cv2.setNumThreads(4); torch.set_num_threads(4)
DEV = "mps" if torch.backends.mps.is_available() else "cpu"


def head():
    text = (REPO / "os/crates/eyes/src/doing_now/head.rs").read_text()
    classes = re.search(r"pub const CLASSES.*?=\s*\[(.*?)\];", text, re.S)[1]
    classes = re.findall(r'"([a-z_]+)"', classes)
    number = r"-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?"
    w = text[text.index("pub static WEIGHTS"):text.index("pub const BIAS")]
    w = re.sub(r"//.*", "", w[w.index("= [") + 2:])
    w = np.array([float(x) for x in re.findall(number, w)], np.float32)
    assert w.size == 7 * 768, w.size
    b = text[text.index("pub const BIAS"):]
    b = np.array([float(x) for x in re.findall(number, re.sub(r"//.*", "", b[b.index("= [") + 2:b.index("];")]))], np.float32)
    assert b.size == 7 and len(classes) == 7, (b.size, classes)
    return classes, w.reshape(7, 768), b


def camera(rgb, box=None):
    """A photo as a 4:3 camera frame of 1280x960: its middle 4:3 (or the 4:3 that holds `box`), resized. Returns
    the frame and (scale, left, top), so that boxes can follow."""
    h, w = rgb.shape[:2]
    if w * 3 > h * 4:
        cw, ch = round(h * 4 / 3), h
    else:
        cw, ch = w, round(w * 3 / 4)
    cx, cy = (w / 2, h / 2) if box is None else (box[0] + box[2] / 2, box[1] + min(box[3], ch) / 2)
    left = int(min(max(cx - cw / 2, 0), w - cw)); top = int(min(max(cy - ch / 2, 0), h - ch))
    frame = cv2.resize(rgb[top:top + ch, left:left + cw], (1280, 960), interpolation=cv2.INTER_AREA if cw > 1280 else cv2.INTER_LINEAR)
    return frame, (1280 / cw, left, top)


def small(frame):
    """picture.rs: nearest pixel to 320x240."""
    ys = ((np.arange(240) + 0.5) * 4).astype(int); xs = ((np.arange(320) + 0.5) * 4).astype(int)
    return frame[ys][:, xs]


_yunet = None


def faces(look, least):
    """YuNet on the 320x256 planes (the frame in the top 240 rows). x, y, w, h, score, best first."""
    global _yunet
    if _yunet is None:
        _yunet = cv2.FaceDetectorYN.create(YUNET, "", (320, 256), least, 0.3, 50)
    pad = np.zeros((256, 320, 3), np.uint8); pad[:240] = look[:, :, ::-1]
    found = _yunet.detect(pad)[1]
    return [] if found is None else [tuple(map(float, (*f[:4], f[14]))) for f in found]


def around(face, size=(320, 240)):
    x, y, fw, fh = face[:4]; w, h = size
    half_up = lambda v: math.floor(v + 0.5)
    if fh <= 0: return None
    side = max(half_up(AROUND * fh), 1)
    if side >= min(w, h): return None
    mx, my = x + fw / 2, y + fh / 2 + 0.2 * side
    return (min(max(half_up(mx - side / 2), 0), w - side), min(max(half_up(my - side / 2), 0), h - side), side)


def model_input(look, face):
    image = Image.fromarray(look)
    cut = around(face) if face else None
    if cut:
        l, t, s = cut
        return np.asarray(image.crop((l, t, l + s, t + s)).resize((256, 256), Image.BILINEAR))
    w, h = image.size; k = 256 / min(w, h)
    image = image.resize((max(round(w * k), 256), max(round(h * k), 256)), Image.BILINEAR)
    l, t = (image.size[0] - 256) // 2, (image.size[1] - 256) // 2
    return np.asarray(image.crop((l, t, l + 256, t + 256)))


class Encoder:
    def __init__(self, name="vit_pe_core_base_patch16_224.fb", size=256):
        self.net = timm.create_model(name, pretrained=True, img_size=size, num_classes=0).eval().to(DEV)

    @torch.inference_mode()
    def __call__(self, pictures, batch=32):
        out = []
        for i in range(0, len(pictures), batch):
            x = torch.from_numpy(np.stack(pictures[i:i + batch])).to(DEV).permute(0, 3, 1, 2).float() / 127.5 - 1
            e = self.net(x).float().cpu().numpy()
            out.append(e / np.linalg.norm(e, axis=1, keepdims=True))
        return np.concatenate(out)


def shares(embeddings, w, b):
    z = embeddings @ w.T + b
    z = np.exp(z - z.max(1, keepdims=True))
    return z / z.sum(1, keepdims=True)


def named(p, classes, least=NAMED_FROM):
    i = int(p.argmax())
    return classes[i] if p[i] >= least else "none"
