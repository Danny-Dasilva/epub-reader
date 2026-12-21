#!/usr/bin/env python3
"""Build a benchmark graph for the pinned Leokani acoustic model.

The source is Leokani TTS by Milliwatt Labs (CC BY-NC 4.0).
Integer accumulation changes where rounding occurs, so compare the rendered
audio and timing outputs with the stock graph when evaluating the candidate.
"""

from difflib import SequenceMatcher
from hashlib import sha256
from pathlib import Path
from struct import pack
import sys

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper


def rewrite(graph):
    nodes = list(graph.node)
    producers = {output: node for node in nodes for output in node.output}
    constants = {tensor.name: numpy_helper.to_array(tensor) for tensor in graph.initializer}

    def produced_by(name, operator):
        node = producers.get(name)
        return node if node is not None and node.op_type == operator else None

    def scalar(name):
        value = constants.get(name)
        if value is None:
            node = produced_by(name, "Constant")
            if node is not None:
                value = numpy_helper.to_array(node.attribute[0].t)
        return value.item() if value is not None and value.size == 1 else None

    def replace_projection(node):
        activation = produced_by(node.input[0], "Mul")
        weight = produced_by(node.input[1], "Mul")
        if activation is None or weight is None:
            return None
        clip = produced_by(activation.input[0], "Clip")
        cast = produced_by(weight.input[0], "Cast")
        if clip is None or cast is None or len(clip.input) != 3:
            return None
        low, high = (scalar(name) for name in clip.input[1:])
        activation_step = scalar(activation.input[1])
        if (low, high) != (-32768, 32767) or activation_step is None:
            return None
        if np.frexp(activation_step)[0] != 0.5:
            return None
        weight_ids_name = cast.input[0]
        weight_ids = constants.get(weight_ids_name)
        weight_step = constants.get(weight.input[1])
        if weight_ids is None or weight_step is None or weight_ids.dtype != np.int8 or weight_ids.ndim != 2:
            return None
        if not np.all(np.frexp(weight_step)[0] == 0.5):
            return None

        signed_weights = weight_ids.astype(np.int64)
        # Bound the intermediate sum before subtracting the unsigned offset.
        if np.abs(signed_weights).sum(axis=0).max() * 65535 >= 2**31:
            return None
        prefix = node.name.removesuffix("/MatMul") + "/packed-"

        def constant(label, value):
            graph.initializer.append(numpy_helper.from_array(value, prefix + label))

        def op(operator, inputs, label, **attrs):
            return helper.make_node(operator, inputs, [prefix + label], name=prefix + label, **attrs)

        constant("radix", np.array(256, dtype=np.int32))
        constant("activation-bias", np.array(32768, dtype=np.int32))
        constant("output-bias", (32768 * signed_weights.sum(axis=0)).astype(np.int32))
        constant("output-step", np.float32(activation_step) * weight_step)

        # Split each unsigned level into its high and low byte. Subtract the
        # offset's dot product after combining the two integer products.
        return [
            op("Cast", [activation.input[0]], "signed-levels", to=TensorProto.INT32),
            op("Add", [prefix + "signed-levels", prefix + "activation-bias"], "nonnegative-levels"),
            op("Div", [prefix + "nonnegative-levels", prefix + "radix"], "high-levels"),
            op("Mul", [prefix + "high-levels", prefix + "radix"], "high-place"),
            op("Sub", [prefix + "nonnegative-levels", prefix + "high-place"], "low-levels"),
            op("Cast", [prefix + "high-levels"], "high-bytes", to=TensorProto.UINT8),
            op("Cast", [prefix + "low-levels"], "low-bytes", to=TensorProto.UINT8),
            op("MatMulInteger", [prefix + "high-bytes", weight_ids_name], "high-products"),
            op("MatMulInteger", [prefix + "low-bytes", weight_ids_name], "low-products"),
            op("Mul", [prefix + "high-products", prefix + "radix"], "high-products-scaled"),
            op("Add", [prefix + "high-products-scaled", prefix + "low-products"], "biased-products"),
            op("Sub", [prefix + "biased-products", prefix + "output-bias"], "products"),
            op("Cast", [prefix + "products"], "float-products", to=TensorProto.FLOAT),
            helper.make_node(
                "Mul", [prefix + "float-products", prefix + "output-step"],
                list(node.output), name=prefix + "scale",
            ),
        ]

    converted = 0
    output = []
    for node in nodes:
        replacement = replace_projection(node) if node.op_type == "MatMul" else None
        if replacement is None:
            output.append(node)
        else:
            output.extend(replacement)
            converted += 1
    if converted != 26:
        raise ValueError(f"expected 26 eligible projections, found {converted}")
    graph.ClearField("node")
    graph.node.extend(output)


def protobuf_fields(data):
    """Return complete wire fields and the byte offset of each boundary."""
    offset = 0
    boundaries = [0]

    def read_varint():
        nonlocal offset
        value = 0
        for shift in range(0, 64, 7):
            byte = data[offset]
            offset += 1
            value |= (byte & 127) << shift
            if byte < 128:
                return value
        raise ValueError("invalid protobuf varint")

    while offset < len(data):
        wire_type = read_varint() & 7
        if wire_type == 0:
            read_varint()
        elif wire_type == 2:
            length = read_varint()
            offset += length
        elif wire_type in (1, 5):
            offset += 8 if wire_type == 1 else 4
        else:
            raise ValueError(f"unsupported protobuf wire type {wire_type}")
        boundaries.append(offset)
    if boundaries[-1] != len(data):
        raise ValueError("truncated protobuf field")
    return [data[start:end] for start, end in zip(boundaries, boundaries[1:])], boundaries


def graph_delta(original, original_graph, candidate, candidate_graph):
    """Store the graph edit ranges without duplicating its tensor weights."""
    old_start = original.index(original_graph)
    new_start = candidate.index(candidate_graph)
    old_fields, old_offsets = protobuf_fields(original_graph)
    new_fields, new_offsets = protobuf_fields(candidate_graph)
    edits = [(0, old_start, candidate[:new_start])]
    for kind, start, end, replacement_start, replacement_end in SequenceMatcher(
        a=old_fields, b=new_fields, autojunk=False,
    ).get_opcodes():
        if kind != "equal":
            edits.append((
                old_start + old_offsets[start],
                old_start + old_offsets[end],
                candidate_graph[new_offsets[replacement_start]:new_offsets[replacement_end]],
            ))
    edits.append((old_start + len(original_graph), len(original), candidate[new_start + len(candidate_graph):]))

    patch = bytearray(b"LKD1")
    reconstructed = bytearray()
    previous = 0
    for start, end, replacement in edits:
        if original[start:end] == replacement:
            continue
        patch += pack("<III", start, end - start, len(replacement))
        patch += replacement
        reconstructed += original[previous:start] + replacement
        previous = end
    reconstructed += original[previous:]
    if reconstructed != candidate:
        raise ValueError("delta does not reproduce the candidate graph")
    return patch


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit("usage: rewrite-leokani-integer-projections.py SOURCE.onnx CANDIDATE.onnx [DELTA]")
    source, destination, *delta = map(Path, sys.argv[1:])
    if len({path.resolve() for path in (source, destination, *delta)}) != len(sys.argv) - 1:
        sys.exit("choose separate paths for the source and each output")
    original = source.read_bytes()
    source_digest = sha256(original).hexdigest()
    if source_digest != "de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec":
        sys.exit(f"unexpected Leokani source checksum {source_digest}")
    model = onnx.load(source)
    original_graph = model.graph.SerializeToString()
    rewrite(model.graph)
    onnx.checker.check_model(model)
    onnx.save(model, destination)
    candidate = destination.read_bytes()
    print(f"Rewrote 26 projections. SHA-256 {sha256(candidate).hexdigest()}")
    if delta:
        patch = graph_delta(original, original_graph, candidate, model.graph.SerializeToString())
        delta[0].write_bytes(patch)
        print(f"Wrote a {len(patch):,}-byte graph delta")
