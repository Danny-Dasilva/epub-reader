#!/usr/bin/env python3
"""Generate a cached incremental decoder from the pinned Leokani G2P export.

Usage: python3 cache-leokani-oov-decoder.py oov-decoder.onnx candidate.onnx
Leokani G2P model by Milliwatt Labs (milliwattlabs.com), CC BY 4.0.
"""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import sys

import numpy as np
import onnx
from onnx import helper as h, numpy_helper as nh, TensorProto as T

if len(sys.argv) != 3:
    sys.exit("usage: cache-leokani-oov-decoder.py oov-decoder.onnx candidate.onnx")
source = Path(sys.argv[1]).read_bytes()
pinned = "fe951d01dc9f2b8e1e3a6bba224ba74ea256713029c8512a02c4192ca503619e"
if sha256(source).hexdigest() != pinned:
    sys.exit("decoder must match the pinned Leokani G2P export")
original = onnx.load_model_from_string(source)
destination = Path(sys.argv[2])
nodes = [deepcopy(n) for n in original.graph.node]
producer = {output: n for n in nodes for output in n.output}
initializers = list(original.graph.initializer)
stamp = "oov_cache_"


def init(name, value, dtype=np.int64):
    name = stamp + name
    initializers.append(nh.from_array(np.array(value, dtype=dtype), name))
    return name


def node(op, inputs, output, **attrs):
    return h.make_node(op, inputs, [output], **attrs)


def dependencies(outputs, external=()):
    selected = set()
    def visit(value):
        n = producer.get(value)
        if n is None or value in external or n.output[0] in selected:
            return
        selected.add(n.output[0])
        for source in n.input:
            visit(source)
    for out in outputs:
        visit(out)
    return [n for n in nodes if n.output[0] in selected]


def value(name, typ, shape):
    return h.make_tensor_value_info(name, typ, shape)


def assert_input(output, op, index, source):
    n = producer[output]
    assert n.op_type == op and n.input[index] == source, (n.op_type, output, n.input[:])
    return n


assert [d.name for d in original.graph.input] == ['memory', 'chars', 'prev']
assert [d.name for d in original.graph.output] == ['logits']
assert len(nodes) == 468 and original.opset_import[0].version == 17
# The loop runs one causal position at a time. Its step is the embedding position.
assert_input('/pos_t/Gather_output_0', 'Gather', 1, '/Range_output_0').input[1] = 'position'
pos_node = node('Unsqueeze', ['iteration', init('position_axes',[0])], 'position')
cross_shape = init('cross_shape', [1, -1, 4, 40])
cross_outputs = ['/Unsqueeze_6_output_0']
past_inputs, derived, next_past, start_buffers, final_caches = [], [], [], [], []
key_input_shape = [1, 4, 40, 'past']
value_input_shape = [1, 4, 'past', 40]
for layer in range(3):
    base = f'/dec_layers.{layer}/'
    att = base + 'att/'
    cross = base + 'cross/'
    # The cache ends at the current position, so the causal mask has no effect.
    assert_input(att+'Softmax_output_0','Softmax',0,att+'Add_output_0').input[0] = att+'Mul_output_0'
    for index, kind, suffix, shape, axis, initial_shape in [
        (1,'key','2',key_input_shape,3,(1,4,40,0)),
        (2,'value','1',value_input_shape,2,(1,4,0,40)),
    ]:
        transpose = att + 'Transpose_' + suffix + '_output_0'
        target = att + ('MatMul_output_0' if kind == 'key' else 'MatMul_1_output_0')
        target_node = assert_input(target,'MatMul',1,transpose)
        cache = f'past_{layer}_{kind}'
        extended = f'present_{layer}_{kind}'
        merged = node('Concat', [cache, transpose], extended, axis=axis)
        producer[extended] = merged
        nodes.insert(nodes.index(target_node), merged)
        target_node.input[1] = extended
        past_inputs.append(value(cache,T.FLOAT,shape))
        next_past.append(value(extended,T.FLOAT,shape))
        final_caches.append(f'final_{layer}_{kind}')
        start_buffers.append(init(f'empty_{kind}_{layer}',np.empty(initial_shape,dtype=np.float32),np.float32))
        reshape = cross + f'Reshape_{index}_output_0'
        cross_transpose = cross + f'Transpose_{suffix}_output_0'
        assert producer[reshape].op_type == 'Reshape'
        assert_input(cross_transpose,'Transpose',0,reshape)
        producer[reshape].input[1] = cross_shape
        cross_outputs.append(cross_transpose)

# All operations that depend only on source characters and encoder output run
# once per word. The loop captures their projected source keys, values and mask.
prefill = dependencies(cross_outputs)
prefill_outputs = {x for n in prefill for x in n.output}
step = dependencies(['logits', *(v.name for v in next_past)], prefill_outputs)
step_shape = init('token_shape',[1,1])
head_axes = init('squeeze_axes',[0,1])
zero = init('zero',0)
one = init('one',1)
invalid = init('invalid',-1)
step += [
    node('IsNaN',['logits'],'nan'),
    node('IsInf',['logits'],'inf'),
    node('Or',['nan','inf'],'nonfinite'),
    node('Cast',['nonfinite'],'nonfinite_integer',to=T.INT64),
    node('ReduceSum',['nonfinite_integer'],'nonfinite_count',keepdims=0),
    node('Equal',['nonfinite_count',zero],'finite'),
    node('ArgMax',['logits'],'next_id',axis=2,keepdims=0,select_last_index=0),
    node('Squeeze',['next_id',head_axes],'chosen_id'),
    node('Where',['finite','chosen_id',invalid],'symbol'),
    node('Greater',['symbol',one],'continue'),
    node('Reshape',['symbol',step_shape],'next_token'),
]
body = h.make_graph(
    [pos_node, *step],
    'pronunciation_step',
    [value('iteration',T.INT64,[]),value('condition_in',T.BOOL,[]),
     value('prev',T.INT64,[1,1]),*past_inputs],
    [value('continue',T.BOOL,[]),value('next_token',T.INT64,[1,1]),
     *next_past,value('symbol',T.INT64,[])],
)
# Lift dequantized projection weights out of the loop for constant folding.
for n in list(step):
    if n.op_type in ('Cast','Mul') and n.output[0].startswith(('m.', 'onnx::MatMul_')):
        assert all(x in {i.name for i in initializers} or any(x in j.output for j in prefill) for x in n.input)
        prefill.append(n)
        body.node.remove(n)

loop = h.make_node('Loop',
    ['max_outputs',init('start_condition',True,np.bool_),init('bos',[[2]]),*start_buffers],
    ['last_token',*final_caches,'symbols'],body=body)

graph = h.make_graph([*prefill,loop], 'leokani_incremental_oov',
    [*list(original.graph.input)[:2],value('max_outputs',T.INT64,[])],
    [value('symbols',T.INT64,['length'])], initializers)
model = h.make_model(graph, opset_imports=list(original.opset_import), ir_version=original.ir_version)
onnx.checker.check_model(model, full_check=True)
onnx.save(model,destination)
print(destination, destination.stat().st_size, 'bytes')
