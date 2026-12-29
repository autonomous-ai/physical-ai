"""A model somebody sends, behind the same steps() as today's: one score every 80 ms. Told by a small JSON file:
{"form": "features" | "audio" | "custom",
 "file": "model.onnx"            (or "name_file" and "stop_file")
 "name_output": 0, "stop_output": 1,   which value of the output is which (counted over all outputs, flattened per call)
 "sigmoid": false,               true when the file gives raw scores (logits)
 "name_bar": 0.9, "stop_bar": 0.9,     REQUIRED from the sender, before scoring
 features: input [calls, 16, 96], today's front end;  "name_grids": 8, "stop_grids": 2
 audio:    input [calls, "window"] samples at 16 kHz; "window": 32000, "scale": "float" (-1..1) or "int16", "hop_ms": 80
 custom:   "adapter": "adapter.py" with steps(sound_int16_scale, task, step_end_samples) -> one score per step}"""
import importlib.util, json, os
from pathlib import Path
import numpy as np

FIRST, STEP = 31712, 1280          # the repo's rule: step j has heard sound up to sample FIRST + STEP*j

class Theirs:
    def __init__(self, spec_path, task, g):
        self.dir = Path(spec_path).resolve().parent
        self.c = json.loads(Path(spec_path).read_text()); self.task = task
        form = self.c["form"]
        if form == "custom":
            s = importlib.util.spec_from_file_location("adapter", self.dir / self.c["adapter"]); self.ad = importlib.util.module_from_spec(s); s.loader.exec_module(self.ad)
            return
        import onnxruntime as ort
        o = ort.SessionOptions(); o.intra_op_num_threads = int(os.environ.get("OMP_NUM_THREADS", "1")); o.inter_op_num_threads = 1
        self.sess = ort.InferenceSession(str(self.dir / self.c.get(task + "_file", self.c.get("file", ""))), o, providers=["CPUExecutionProvider"])
        inp = self.sess.get_inputs()[0]; self.input = inp.name; self.one = inp.shape[0] == 1
        self.index = self.c.get(task + "_output", 0)
        if form == "features":
            from features import FrontEnd, stacks
            self.front = FrontEnd(g["T"].parents[1] / ".cache/stop/oww", threads=int(os.environ.get("OMP_NUM_THREADS", "1"))); self.stacks = stacks
            self.grids = [160 * k * (8 // n) for n in [self.c.get(task + "_grids", 8 if task == "name" else 2)] for k in range(n)]

    def ask(self, batch):
        """batch [n, ...] -> n scores of this task."""
        if not len(batch): return np.zeros(0, np.float32)
        parts = [batch[i:i + 1] for i in range(len(batch))] if self.one else [batch[i:i + 512] for i in range(0, len(batch), 512)]
        out = []
        for p in parts:
            r = self.sess.run(None, {self.input: p.astype(np.float32)})
            out.append(np.concatenate([np.asarray(x).reshape(len(p), -1) for x in r], 1)[:, self.index])
        y = np.concatenate(out).astype(np.float32)
        return 1 / (1 + np.exp(-y)) if self.c.get("sigmoid") else y

    def steps(self, sound):
        sound = np.asarray(sound, np.float32); n = max(0, (len(sound) - FIRST) // STEP + 1); form = self.c["form"]
        if form == "custom":
            return np.asarray(self.ad.steps(sound, self.task, FIRST + STEP * np.arange(n)), np.float32)
        if form == "features":
            runs = [self.ask(np.asarray(self.stacks(self.front.of(sound[g:])))) for g in self.grids]
            out = np.zeros(len(runs[0]), np.float32)
            for r in runs: out[:len(r)] = np.maximum(out[:len(r)], r[:len(out)])
            return out
        w = self.c["window"]; hop = int(self.c.get("hop_ms", 80) * 16); k = max(1, STEP // hop)
        x = sound / 32768.0 if self.c.get("scale", "float") == "float" else sound
        x = np.concatenate([np.zeros(w, np.float32), x])
        out = np.zeros(n, np.float32)
        for i in range(k):                       # the calls inside each 80 ms; the step keeps the highest
            ends = FIRST + STEP * np.arange(n) - i * hop + w
            for a in range(0, n, 2048):
                got = self.ask(np.stack([x[e - w:e] for e in ends[a:a + 2048]]))
                out[a:a + len(got)] = np.maximum(out[a:a + len(got)], got)
        return out
