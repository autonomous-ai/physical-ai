"""export.py OUT [CKPT]: code/model.py's network (after the fixed log-mel) as ONNX; random weights without CKPT."""
import sys, torch, torch.nn as nn, torch.nn.functional as F
from pathlib import Path
sys.path[:0] = [str(Path(__file__).parent), str(Path.home() / "listener-sim1/code")]
from model import Listener

class Net(nn.Module):
    def __init__(self, m):
        super().__init__(); self.m = m
    def forward(self, mel):
        m = self.m
        y = F.relu(m.stem_norm(m.stem(F.pad(mel, (3, 0)))))
        for b in m.blocks:
            y = b(y)
        return m.heads(y)

torch.manual_seed(1)
m = Listener()
if len(sys.argv) > 2:
    m.load_state_dict(torch.load(sys.argv[2], map_location="cpu")["model"])
torch.onnx.export(Net(m).eval(), torch.zeros(1, 40, 198), sys.argv[1], input_names=["mel"], output_names=["logits"], opset_version=17, dynamo=False)
