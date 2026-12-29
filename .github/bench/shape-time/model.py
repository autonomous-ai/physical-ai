"""One small listener, three heads (speech, name, stop). Its sound picture is its own: a 40-band
log-mel from plain arithmetic (25 ms window, 10 ms step), no file of anybody's front end.
Causal: an output every 20 ms of only the sound up to then."""
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F

RATE, HOP, WIN, NFFT, BANDS = 16000, 160, 400, 512, 40
OUT_HOP = 320          # samples between outputs
HEADS = ["speech", "name", "stop"]

def mel_matrix():
    to = lambda f: 2595 * np.log10(1 + f / 700); back = lambda m: 700 * (10 ** (m / 2595) - 1)
    edges = back(np.linspace(to(40.0), to(7600.0), BANDS + 2))
    f = np.linspace(0, RATE / 2, NFFT // 2 + 1)
    m = np.zeros((BANDS, len(f)), np.float32)
    for b in range(BANDS):
        lo, mid, hi = edges[b:b + 3]
        m[b] = np.clip(np.minimum((f - lo) / (mid - lo), (hi - f) / (hi - mid)), 0, None)
    return m

class Front(nn.Module):
    def __init__(self):
        super().__init__()
        self.register_buffer("mel", torch.from_numpy(mel_matrix()), persistent=False)
        self.register_buffer("window", torch.hann_window(WIN), persistent=False)
    def forward(self, x):                      # [b, samples] on the 16-bit scale
        x = F.pad(x / 32768.0, (WIN - HOP, 0))  # frame k ends at sample HOP*(k+1)
        fr = x.unfold(1, WIN, HOP) * self.window
        p = torch.fft.rfft(fr, NFFT).abs() ** 2
        return (torch.log(p @ self.mel.T + 1e-6).transpose(1, 2) + 6.0) / 5.0   # [b, 40, frames]

class Block(nn.Module):
    def __init__(self, c, d, k=5):
        super().__init__()
        self.pad = (k - 1) * d
        self.dw = nn.Conv1d(c, c, k, dilation=d, groups=c, bias=False)
        self.pw = nn.Conv1d(c, c, 1, bias=False)
        self.norm = nn.BatchNorm1d(c)
    def forward(self, x):
        return x + F.relu(self.norm(self.pw(self.dw(F.pad(x, (self.pad, 0))))))

class Listener(nn.Module):
    def __init__(self, c=128, dilations=(1, 2, 4, 8, 1, 2, 4, 8, 1, 2, 4)):
        super().__init__()
        self.front = Front()
        self.stem = nn.Conv1d(BANDS, c, 5, stride=2, bias=False)
        self.stem_norm = nn.BatchNorm1d(c)
        self.blocks = nn.ModuleList(Block(c, d) for d in dilations)
        self.heads = nn.Conv1d(c, len(HEADS), 1)
    def forward(self, x):                      # -> [b, heads, samples // OUT_HOP] logits
        m = self.front(x)
        y = F.relu(self.stem_norm(self.stem(F.pad(m, (3, 0)))))   # output j sees frames up to 2j+1
        for b in self.blocks:
            y = b(y)
        return self.heads(y)

def size(model):
    params = sum(p.numel() for p in model.parameters())
    macs = sum(m.weight.numel() for m in model.modules() if isinstance(m, nn.Conv1d))  # per output step
    return params, macs * RATE // OUT_HOP
