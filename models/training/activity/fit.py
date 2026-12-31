"""The activity read's last layer, fitted from the one before it: W = old + D, D held small by `lam`, so what the old
layer learned from sets we no longer hold is kept. `lam` is chosen by five folds on the training photos alone.

    fit.py OUT.json SET [SET ...]      (the old layer is read from doing_now/head.rs)

A SET is `NAME.npy` (one unit embedding of 768 numbers a row, from read.Encoder) beside `NAME.json` (a list of
{"truth": class}). Prints the folds; writes OUT.json: classes, weights, bias, lam and how many of each class."""
import hashlib, json, sys
from collections import Counter
from pathlib import Path
import numpy as np, torch
from read import head, named, shares

LAMS = (3e-4, 1e-4, 3e-5, 1e-5, 3e-6)


def fit(e, y, w0, b0, lam):
    e, y = torch.tensor(e, dtype=torch.float64), torch.tensor(y)
    w0, b0 = torch.tensor(w0, dtype=torch.float64), torch.tensor(b0, dtype=torch.float64)
    each = torch.bincount(y, minlength=7).double().clamp(min=1)
    share = (len(y) / (7 * each))[y]
    d = torch.zeros(7, 769, dtype=torch.float64, requires_grad=True)
    step = torch.optim.LBFGS([d], max_iter=300, line_search_fn="strong_wolfe", tolerance_grad=1e-7)

    def loss():
        step.zero_grad()
        z = e @ (w0 + d[:, :768]).T + b0 + d[:, 768]
        out = (share * torch.nn.functional.cross_entropy(z, y, reduction="none")).sum() / share.sum()
        out = out + lam * (d[:, :768] ** 2).sum() + 0.01 * lam * (d[:, 768] ** 2).sum()
        out.backward()
        return out

    step.step(loss)
    d = d.detach().numpy()
    return (w0.numpy() + d[:, :768]).astype(np.float32), (b0.numpy() + d[:, 768]).astype(np.float32)


def right(e, truth, w, b, classes):
    said = [named(p, classes) for p in shares(e, w, b)]
    six = [a == t for a, t in zip(said, truth) if t != "none"]
    none = [a == t for a, t in zip(said, truth) if t == "none"]
    return np.array([sum(six), len(six), sum(none), len(none)])


def main():
    out, sets = sys.argv[1], sys.argv[2:]
    classes, w0, b0 = head()
    e = np.concatenate([np.load(s + ".npy") for s in sets])
    truth = [r["truth"] for s in sets for r in json.load(open(s + ".json"))]
    y = np.array([classes.index(t) for t in truth])
    fold = np.random.default_rng(0).integers(0, 5, len(y))
    best = None
    for lam in LAMS:
        s = sum(right(e[fold == k], [truth[i] for i in np.flatnonzero(fold == k)],
                      *fit(e[fold != k], y[fold != k], w0, b0, lam), classes) for k in range(5))
        print(f"lam {lam}: the six {s[0]}/{s[1]}, none {s[2]}/{s[3]}", flush=True)
        best = max(best or (0, 0), (s[0] / s[1] + s[2] / s[3], lam))
    w, b = fit(e, y, w0, b0, best[1])
    Path(out).write_text(json.dumps({"classes": classes, "lam": best[1], "trained_on": dict(Counter(truth)),
                                     "bias": [round(float(v), 6) for v in b],
                                     "weights": [[round(float(v), 6) for v in row] for row in w]}) + "\n")
    print(out, hashlib.sha256(Path(out).read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
