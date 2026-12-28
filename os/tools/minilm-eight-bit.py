#!/usr/bin/env python3
"""memory's meaning search model in 8 bits: sentence-transformers/all-MiniLM-L6-v2
(revision 1110a243, onnx/model.onnx) with its weight matrices and word table as
8-bit integers. No training.

    minilm-eight-bit.py model.onnx model-int8.onnx

Needs onnx and onnxruntime.
"""
import sys

from onnxruntime.quantization import QuantType, quantize_dynamic

quantize_dynamic(sys.argv[1], sys.argv[2], per_channel=True, reduce_range=False, weight_type=QuantType.QInt8,
                 op_types_to_quantize=["MatMul", "Gather"], extra_options={"MatMulConstBOnly": True})
