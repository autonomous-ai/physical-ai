"""Run one echo canceller over scenes.py's files.

    python cancel.py METHOD SCENES_DIR OUT_DIR [--part K/N]

METHOD: `none` (the microphone as it is), `aec3`, `aec3-linear` and `aec3-over`
(pai-audio's canceller: its output, the stage before its suppressor, and the
sound it cleans to keep a voice over the lamp's; CANCEL names its `cancel`
example), `dtln128`, `dtln256`, `dtln512` (DTLN names the folder of
its .tflite files), or a LocalVQE weight file's name without `.gguf` (LVQE
names its shared library, LVQE_W the folder of weights). `aec3-linear+METHOD` gives
METHOD the linear stage in place of the microphone.

Writes OUT_DIR/METHOD/NAME.wav for each NAME.pcm of the microphone, 16 kHz.
"""

from __future__ import annotations

import ctypes
import os
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 16_000


def pcm(path) -> np.ndarray:
    return np.fromfile(path, "<i2").astype(np.float32)


def write(path: Path, x: np.ndarray) -> None:
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(RATE)
        w.writeframes(np.clip(np.round(x), -32768, 32767).astype("<i2").tobytes())


def aec3(mic: np.ndarray, ref24: np.ndarray, method: str) -> np.ndarray:
    with tempfile.TemporaryDirectory() as d:
        files = [f"{d}/{n}" for n in ("mic", "ref", "out")]
        for x, f in zip((mic, ref24), files):
            np.clip(np.round(x), -32768, 32767).astype("<i2").tofile(f)
        subprocess.run([os.environ["CANCEL"], *files], check=True)
        return pcm(files[2] + {"aec3": "", "aec3-linear": ".linear", "aec3-over": ".over"}[method])


class Dtln:
    """breizhn/DTLN-aec, as its run_aec.py runs it: 512-sample blocks every 128."""

    def __init__(self, units: str):
        from ai_edge_litert.interpreter import Interpreter

        self.nets = []
        for k in (1, 2):
            net = Interpreter(model_path=f"{os.environ['DTLN']}/dtln_aec_{units}_{k}.tflite", num_threads=1)
            net.allocate_tensors()
            self.nets.append((net, [d["index"] for d in net.get_input_details()], [d["index"] for d in net.get_output_details()]))
        self.shapes = [net.get_input_details()[1]["shape"] for net, _, _ in self.nets]

    def step(self, k, first, state, far):
        net, ins, outs = self.nets[k]
        for index, value in zip(ins, (first, state, far)):
            net.set_tensor(index, value.astype(np.float32))
        net.invoke()
        return net.get_tensor(outs[0]), net.get_tensor(outs[1])

    def __call__(self, mic: np.ndarray, ref: np.ndarray) -> np.ndarray:
        n = min(len(mic), len(ref)) // 128 * 128
        mic, ref = (np.concatenate([np.zeros(384), x[:n], np.zeros(384)]) / 32768 for x in (mic, ref))
        out, states = np.zeros(len(mic)), [np.zeros(s, np.float32) for s in self.shapes]
        for a in range(0, len(mic) - 511, 128):
            near, far = mic[a : a + 512], ref[a : a + 512]
            z = np.fft.rfft(near)
            mask, states[0] = self.step(0, np.abs(z)[None, None], states[0], np.abs(np.fft.rfft(far))[None, None])
            block, states[1] = self.step(1, np.fft.irfft(z * mask.squeeze())[None, None], states[1], far[None, None])
            out[a : a + 512] += block.squeeze()
        return out[384 : 384 + n] * 32768


class LocalVqe:
    """localai-org/LocalVQE through its C interface, a 16 ms frame at a time, its noise gate off."""

    def __init__(self, name: str):
        self.lib = c = ctypes.CDLL(os.environ["LVQE"])
        c.localvqe_options_new.restype = c.localvqe_new_with_options.restype = ctypes.c_size_t
        c.localvqe_options_set_model_path.argtypes = [ctypes.c_size_t, ctypes.c_char_p]
        c.localvqe_options_set_threads.argtypes = [ctypes.c_size_t, ctypes.c_int]
        c.localvqe_new_with_options.argtypes = c.localvqe_hop_length.argtypes = c.localvqe_reset.argtypes = [ctypes.c_size_t]
        c.localvqe_set_noise_gate.argtypes = [ctypes.c_size_t, ctypes.c_int, ctypes.c_float]
        c.localvqe_process_frame_f32.argtypes = [ctypes.c_size_t] + [ctypes.c_void_p] * 2 + [ctypes.c_int, ctypes.c_void_p]
        options = c.localvqe_options_new()
        c.localvqe_options_set_model_path(options, f"{os.environ['LVQE_W']}/{name}.gguf".encode())
        c.localvqe_options_set_threads(options, 1)
        self.ctx = c.localvqe_new_with_options(options)
        assert self.ctx, f"{name} did not load"
        c.localvqe_set_noise_gate(self.ctx, 0, -60.0)
        self.hop = c.localvqe_hop_length(self.ctx)

    def __call__(self, mic: np.ndarray, ref: np.ndarray) -> np.ndarray:
        self.lib.localvqe_reset(self.ctx)
        n = min(len(mic), len(ref)) // self.hop * self.hop
        mic, ref = ((x[:n] / 32768).astype(np.float32) for x in (mic, ref))
        out = np.zeros(n, np.float32)
        for a in range(0, n, self.hop):
            at = [x[a:].ctypes.data for x in (mic, ref, out)]
            assert self.lib.localvqe_process_frame_f32(self.ctx, at[0], at[1], self.hop, at[2]) == 0
        return out * 32768


def main() -> None:
    method, scenes, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]) / sys.argv[1]
    part, parts = (int(v) for v in sys.argv[5].split("/")) if len(sys.argv) > 5 else (0, 1)
    out.mkdir(parents=True, exist_ok=True)
    before, _, name = method.rpartition("+")
    trained = Dtln(name[4:]) if name.startswith("dtln") else LocalVqe(name) if name.startswith("localvqe") else None
    for path in sorted(scenes.glob("*.pcm"))[part::parts]:
        scene, kind, _ = path.name.split(".")
        if kind not in ("mic", "alone"):
            continue
        mic = pcm(path)
        quiet = scene.startswith("clear")
        ref24 = np.zeros(len(mic) * 3 // 2) if quiet else pcm(scenes / f"{scene}.ref24.pcm")
        ref16 = np.zeros(len(mic)) if quiet else pcm(scenes / f"{scene}.ref16.pcm")
        if before:
            mic = aec3(mic, ref24, before)
        if name == "none":
            y = mic
        elif name.startswith("aec3"):
            y = aec3(mic, ref24, name)
        else:
            y = trained(mic, ref16)
        write(out / f"{scene}.{kind}.wav", y)


if __name__ == "__main__":
    main()
