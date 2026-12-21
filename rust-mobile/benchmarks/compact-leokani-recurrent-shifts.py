#!/usr/bin/env python3
"""Bound the temporary padding in the pinned Leokani acoustic graph.

The candidate keeps the magnitude, phase and token-duration output contract.
The source is Leokani TTS by Milliwatt Labs (CC BY-NC 4.0).
"""
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
import sys

import numpy as np
import onnx
from onnx import helper as h, numpy_helper as nh
from onnx.reference import ReferenceEvaluator

if len(sys.argv) != 3:
    sys.exit("usage: compact-leokani-recurrent-shifts.py SOURCE.onnx CANDIDATE.onnx")
source, destination = map(Path, sys.argv[1:])
if source.resolve() == destination.resolve():
    sys.exit("choose a separate output for the candidate graph")
digest = sha256(source.read_bytes()).hexdigest()
assert digest == "de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec", digest
model = onnx.load(source)
graph = model.graph
nodes = list(graph.node)
producer = {out: node for node in nodes for out in node.output}
children = defaultdict(list)
for node in nodes:
    for name in node.input:
        children[name].append(node)
constants = {item.name: nh.to_array(item) for item in graph.initializer}


def constant(name):
    if name not in constants:
        node = producer[name]
        feeds = {item: constant(item) for item in node.input if item}
        result = ReferenceEvaluator(node).run(None, feeds)
        constants.update(zip(node.output, result))
    return constants[name]


def makelist(name, values):
    graph.initializer.append(nh.from_array(np.asarray(values, dtype=np.int64), name))
    return name


zero = makelist("compact_shift_zero", [0])
one = makelist("compact_shift_one", [1])
axes = makelist("compact_shift_axes", [0])
offsets = {}
skip = set()
replacement = {}
for pad in nodes:
    if pad.op_type != "Pad" or pad.name.split("/")[1] not in {"fwd", "bwd", "dec.0", "dec.1"}:
        continue
    assert [h.get_attribute_value(a) for a in pad.attribute] == [b"constant"]
    assert len(children[pad.output[0]]) == 1
    slice_ = children[pad.output[0]][0]
    assert slice_.op_type == "Slice"
    np.testing.assert_array_equal(constant(slice_.input[1]), [0])
    np.testing.assert_array_equal(constant(slice_.input[3]), [1])
    np.testing.assert_array_equal(constant(slice_.input[4]), [1])
    data, pads, value = pad.input
    left_padding = constant(pads)
    delta = int(left_padding[1])
    assert delta > 0 and left_padding.tolist() == [0, delta, 0, 0, 0, 0]
    width = producer[slice_.input[2]]
    assert width.op_type == "Unsqueeze"
    np.testing.assert_array_equal(constant(width.input[1]), [0])
    assert not value, "the recurrent shifts must pad with positive float zero"
    # Each recurrent scan preserves its time dimension. Produce just enough
    # zeros for the leading edge, then append the input prefix that fits.
    # Slice and Concat also handle the empty prefix when delta exceeds width.
    length = width.input[0]
    group = length, delta
    new_nodes = []
    if group not in offsets:
        stamp = f"compact_shift_{len(offsets)}"
        configured = makelist(stamp + "_configured", [delta])
        extent = stamp + "_extent"
        left = stamp + "_left"
        retained = stamp + "_retained"
        batch = stamp + "_batch"
        channels = stamp + "_channels"
        shape = stamp + "_shape"
        padded = stamp + "_prefix"
        new_nodes.extend([
            h.make_node("Unsqueeze", [length, axes], [extent]),
            h.make_node("Min", [configured, extent], [left]),
            h.make_node("Sub", [extent, left], [retained]),
            h.make_node("Shape", [data], [batch], start=0, end=1),
            h.make_node("Shape", [data], [channels], start=2, end=3),
            h.make_node("Concat", [batch, left, channels], [shape], axis=0),
            h.make_node("ConstantOfShape", [shape], [padded]),
        ])
        offsets[group] = padded, retained
    padded, retained = offsets[group]
    cropped = pad.name + "_compact_input"
    new_nodes.extend([
        h.make_node("Slice", [data, zero, retained, one, one], [cropped]),
        h.make_node("Concat", [padded, cropped], list(slice_.output), axis=1, name=pad.name),
    ])
    replacement[pad.name] = new_nodes
    skip.add(slice_.name)
assert len(replacement) == 108, len(replacement)
graph.ClearField("node")
for node in nodes:
    if node.name in skip:
        continue
    graph.node.extend(replacement.get(node.name, [node]))

# Keep only live tensors so the replaced pad-argument subgraphs disappear.
references = {out: node for node in graph.node for out in node.output}
live = {item.name for item in graph.output}
pending = list(live)
while pending:
    node = references.get(pending.pop())
    if node is None:
        continue
    for name in node.input:
        if name and name not in live:
            live.add(name)
            pending.append(name)
remaining = [n for n in graph.node if any(name in live for name in n.output)]
initializers = [i for i in graph.initializer if i.name in live]
graph.ClearField("node")
graph.node.extend(remaining)
graph.ClearField("initializer")
graph.initializer.extend(initializers)
onnx.checker.check_model(model, full_check=True)
onnx.save(model, destination)
print(f"{len(replacement)} shifts; {len(offsets)} shared padding plans; {len(nodes)} → {len(remaining)} ONNX nodes")
