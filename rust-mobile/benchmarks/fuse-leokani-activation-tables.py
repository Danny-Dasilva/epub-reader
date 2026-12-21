#!/usr/bin/env python3
"""Expand the pinned aligned Leokani model's integer activation tables.

Run with numpy and onnx installed. The result uses ordinary ONNX operators.
The source and generated model are CC BY-NC 4.0.
"""

import argparse
import hashlib
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper


SOURCE_SHA256 = "de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec"
QUANT_MIN = -32768
QUANT_MAX = 32767
TABLE_STEP = 32


def expand_table(table, scale):
    # The model's fixed power-of-two scales cancel. Each input to the
    # activation was already rounded and clipped to the signed 16-bit range.
    # Interpolation uses the model's ties-to-even rounding and saturation.
    indices = np.arange(QUANT_MAX - QUANT_MIN + 1, dtype=np.int32)
    low, remainder = np.divmod(indices, TABLE_STEP)
    base = table[low]
    delta = (table[low + 1] - base) * remainder.astype(np.float32)
    quantized = np.clip(base + np.rint(delta / np.float32(TABLE_STEP)), QUANT_MIN, QUANT_MAX)
    return quantized * scale


def fuse(model):
    graph = model.graph
    producers = {value: node for node in graph.node for value in node.output}
    initializers = {tensor.name: tensor for tensor in graph.initializer}
    scopes = {f"/v_gelu.{index}" for index in range(8)}
    scopes.update(f"/gelus.{index}" for index in range(3))
    scopes.add("/post_gelu")
    scopes.update(
        f"/{block}/{activation}"
        for block in ("fwd", "bwd", "dec.0", "dec.1")
        for activation in ("sig_f", "silu", "sig_g")
    )

    def constant(value):
        if value in initializers:
            return numpy_helper.to_array(initializers[value])
        node = producers[value]
        if node.op_type == "Constant":
            return numpy_helper.to_array(node.attribute[0].t)
        if node.op_type == "Identity":
            return constant(node.input[0])
        if node.op_type == "Cast" and node.attribute[0].i == TensorProto.FLOAT:
            return constant(node.input[0]).astype(np.float32)
        raise ValueError(f"Expected a constant table or scale for {value}")

    offset = "narrator_lut_offset"
    graph.initializer.append(numpy_helper.from_array(np.array(-QUANT_MIN, dtype=np.int32), name=offset))
    tables = {}
    replacements = {}
    removed = set()
    for gather in graph.node:
        if gather.op_type != "Gather" or not gather.name.endswith("/Gather"):
            continue
        scope = gather.name.removesuffix("/Gather")
        if scope not in scopes:
            continue

        activation_input = producers[f"{scope}/Mul_output_0"]
        scaled = producers[activation_input.input[0]]
        clipped = producers[scaled.input[0]]
        product = constant(scaled.input[1]) * constant(activation_input.input[1])
        clip_bounds = [float(constant(value)) for value in clipped.input[1:]]
        table = constant(gather.input[0])
        if (
            scaled.op_type != "Mul"
            or clipped.op_type != "Clip"
            or producers[clipped.input[0]].op_type != "Round"
            or product != 1
            or clip_bounds != [QUANT_MIN, QUANT_MAX]
            or table.shape != (2049,)
            or table.dtype != np.float32
        ):
            raise ValueError(f"Unexpected activation domain in {scope}")

        final = producers[f"{scope}/Mul_3_output_0"]
        values = expand_table(table, constant(final.input[1]))
        key = values.tobytes()
        if key not in tables:
            tables[key] = f"narrator_lut_{len(tables)}"
            graph.initializer.append(numpy_helper.from_array(values, name=tables[key]))
        signed = f"{scope}/narrator_lookup_signed"
        index = f"{scope}/narrator_lookup_index"
        replacements[final.name] = [
            helper.make_node("Cast", [clipped.output[0]], [signed], name=signed, to=TensorProto.INT32),
            helper.make_node("Add", [signed, offset], [index], name=index),
            helper.make_node("Gather", [tables[key], index], list(final.output), name=f"{scope}/narrator_lookup", axis=0),
        ]
        removed.update(node.name for node in graph.node if node.name.startswith(f"{scope}/"))

    if len(replacements) != len(scopes):
        raise ValueError(f"Expected {len(scopes)} activation paths, found {len(replacements)}")

    # Drop the original lookup paths and any producers that only fed them.
    nodes = []
    for node in graph.node:
        if node.name in replacements:
            nodes.extend(replacements[node.name])
        elif node.name not in removed:
            nodes.append(node)
    used = {output.name for output in graph.output}
    keep = []
    for node in reversed(nodes):
        if any(value in used for value in node.output):
            keep.append(node)
            used.update(node.input)
    weights = [tensor for tensor in graph.initializer if tensor.name in used]
    del graph.node[:]
    graph.node.extend(reversed(keep))
    del graph.initializer[:]
    graph.initializer.extend(weights)
    return len(replacements), len(tables)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="pinned leokani-aligned.onnx")
    parser.add_argument("destination", type=Path, help="output ONNX graph")
    args = parser.parse_args()
    if args.source.resolve() == args.destination.resolve():
        parser.error("destination must differ from the source model")
    original = args.source.read_bytes()
    if hashlib.sha256(original).hexdigest() != SOURCE_SHA256:
        parser.error("source does not match the pinned aligned Leokani graph")

    model = onnx.load_model_from_string(original)
    paths, tables = fuse(model)
    onnx.checker.check_model(model)
    encoded = model.SerializeToString()
    args.destination.write_bytes(encoded)
    print(f"Fused {paths} activation paths into {tables} shared tables")
    print(f"Graph bytes {len(original)} → {len(encoded)}")
    print(f"SHA-256 {hashlib.sha256(encoded).hexdigest()}")


if __name__ == "__main__":
    main()
