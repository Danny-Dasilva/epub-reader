#!/usr/bin/env python3
"""Validate the pinned unsigned alignment model and exercise host inference.

Requires the provisioning environment's onnx, numpy and onnxruntime packages.
This host test is not an Android compatibility or acoustic accuracy test.
"""
import hashlib
import sys
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort

path = Path(sys.argv[1] if len(sys.argv) > 1 else "rust-mobile/models/wav2vec2-ctc/model_uint8.onnx")
expected = "cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3"
with path.open("rb") as src:
    digest = hashlib.file_digest(src, "sha256").hexdigest()
if digest != expected:
    raise SystemExit(f"model SHA-256 mismatch: {digest}")
model = onnx.load(path)
initializers = {item.name: item for item in model.graph.initializer}
convs = [node for node in model.graph.node if node.op_type == "ConvInteger"]
if len(convs) != 8:
    raise SystemExit(f"expected eight ConvInteger nodes, found {len(convs)}")
for node in convs:
    weight = initializers.get(node.input[1])
    zero_point = initializers.get(node.input[3]) if len(node.input) > 3 else None
    if not weight or weight.data_type != onnx.TensorProto.UINT8 or not zero_point or zero_point.data_type != onnx.TensorProto.UINT8:
        raise SystemExit(f"unexpected convolution weight dtype: {node.name}")
session = ort.InferenceSession(str(path), providers=["CPUExecutionProvider"])
samples = np.sin(np.arange(16000, dtype=np.float32) * np.float32(0.04))[None, :]
logits = session.run(["logits"], {"input_values": samples})[0]
if logits.ndim != 3 or logits.shape[0] != 1 or logits.shape[1] == 0 or logits.shape[2] != 32 or not np.isfinite(logits).all():
    raise SystemExit(f"invalid acoustic logits: {logits.shape}")
print("Pinned unsigned aligner: SHA-256, convolution dtypes and host inference passed")
