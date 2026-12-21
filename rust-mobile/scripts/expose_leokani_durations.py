#!/usr/bin/env python3
"""Expose model-internal 80 Hz per-token durations from the pinned Leokani INT8 graph.

Usage: python expose_leokani_durations.py original.onnx output.onnx
Requires `pip install onnx`. The model is CC BY-NC 4.0; see its card.
"""
import hashlib
import sys
from pathlib import Path

import onnx
from onnx import TensorProto, helper

EXPECTED_SHA256 = "b68ebd5df4e2ac24ed8eddae9519db0b3766b1bf5999ddcff0779be036c14a54"
DURATIONS = "/Mul_18_output_0"


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    source, dest = map(Path, sys.argv[1:])
    if source.resolve() == dest.resolve():
        raise SystemExit("Output must be different from the original model")
    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    if digest != EXPECTED_SHA256:
        raise SystemExit(f"Unexpected model SHA-256: {digest}; use the pinned INT8 export")
    model = onnx.load(source)
    nodes = {output: node for node in model.graph.node for output in node.output}
    duration = nodes.get(DURATIONS)
    consumers = [node for node in model.graph.node if DURATIONS in node.input]
    if duration is None or duration.op_type != "Mul" or not any(node.op_type == "CumSum" for node in consumers):
        raise SystemExit("Expected duration expansion graph is absent; refusing to modify model")
    model.graph.output.append(helper.make_tensor_value_info(DURATIONS, TensorProto.INT64, [None]))
    onnx.checker.check_model(model)
    onnx.save(model, dest)
    print(f"Wrote {dest}; preserved original magnitude/phase outputs and exposed duration frames")


if __name__ == "__main__":
    main()
