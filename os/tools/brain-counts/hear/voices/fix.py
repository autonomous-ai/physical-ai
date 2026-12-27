"""onnxruntime divides an incomplete last piece by the whole kernel, tract (the lamp) by what it holds. This file says so to both."""
import onnx; from prints import M
m=onnx.load(M)
for n in m.graph.node:
    if n.op_type=='AveragePool':
        for a in n.attribute:
            if a.name=='count_include_pad': a.i=0
onnx.save(m,'camp.onnx')
