"""One stop model from several: the average of their sums, before the sigmoid.

    python average.py OUT.onnx --bar 0.906 0.34:FIRST.onnx 0.33:SECOND.onnx 0.33:THIRD.onnx

Each model is what train.py wrote. `--bar` moves every score, so that this
one reads 0.9, the lamp's bar.
"""

from __future__ import annotations

import argparse
import math

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("models", nargs="+", help="SHARE:MODEL.onnx")
    p.add_argument("--bar", type=float, default=0.9)
    args = p.parse_args()
    nodes, numbers, sums = [], [], []
    for k, given in enumerate(args.models):
        share, path = given.split(":", 1)
        graph = onnx.load(path).graph

        def of(name: str, k: int = k) -> str:
            return name if name == "input" else f"m{k}_{name}"

        last = next(n for n in graph.node if n.op_type == "Gemm")
        for t in graph.initializer:
            x = numpy_helper.to_array(t)
            if t.name in last.input[1:]:
                x = (x * float(share)).astype(x.dtype)
            numbers.append(numpy_helper.from_array(x, of(t.name)))
        for n in graph.node:
            if n.op_type == "Sigmoid":
                sums.append(of(n.input[0]))
                continue
            copy = onnx.NodeProto()
            copy.CopyFrom(n)
            copy.name = f"n{len(nodes)}"
            copy.input[:] = [of(x) for x in n.input]
            copy.output[:] = [of(x) for x in n.output]
            nodes.append(copy)
    total = sums[0]
    for i, x in enumerate(sums[1:]):
        nodes.append(helper.make_node("Add", [total, x], [f"s{i}"]))
        total = f"s{i}"
    move = math.log(9) - math.log(args.bar / (1 - args.bar))
    numbers.append(numpy_helper.from_array(np.array([[move]], np.float32), "shift"))
    nodes.append(helper.make_node("Add", [total, "shift"], ["z"]))
    nodes.append(helper.make_node("Sigmoid", ["z"], ["output"]))
    graph = helper.make_graph(
        nodes,
        "stop",
        [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 16, 96])],
        [helper.make_tensor_value_info("output", TensorProto.FLOAT, [1, 1])],
        numbers,
    )
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
    model.ir_version = 8
    onnx.checker.check_model(model)
    onnx.save(model, args.out)


if __name__ == "__main__":
    main()
