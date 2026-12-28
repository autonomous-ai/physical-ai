"""Export the upstream ETH-XGaze safetensors as the 224px float replay model."""

import hashlib
import sys
from pathlib import Path

import numpy as np
import onnxruntime as ort
import torch
import torchvision
from safetensors.torch import load_file


def main(folder):
    path = folder / "eth.safetensors"
    expected = "d1c91b2aa6a0c73856c16890d337afdecdb05563ed52182dfdb77742f1c856bc"
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError("unexpected ETH-XGaze checkpoint")
    torch.set_num_threads(2)
    torch.manual_seed(0)
    model = torchvision.models.resnet18(num_classes=2)
    model.load_state_dict(load_file(str(path)))
    model.eval()
    patch = torch.randn(1, 3, 224, 224)
    dest = str(folder / "eth.onnx")
    torch.onnx.export(
        model, patch, dest, opset_version=13, input_names=["patch"], output_names=["angles"]
    )
    session = ort.InferenceSession(dest, providers=["CPUExecutionProvider"])
    actual = session.run(None, {"patch": patch.numpy()})[0]
    np.testing.assert_allclose(actual, model(patch).detach().numpy(), atol=1e-5)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
