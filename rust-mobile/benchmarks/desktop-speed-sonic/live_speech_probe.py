#!/usr/bin/env python3
"""Measure approximate source/output alignment across real speech rate changes.

Spectral DTW is a diagnostic, not ground truth or a production frame clock.
"""
import hashlib, json, sys, time, wave
from pathlib import Path
import numpy as np
import probe
import unmodified_probe as spectral

RATE=probe.sample_rate
CHUNK=480

def stretch(source, rates):
    stream=probe.sonic.sonicCreateStream(RATE,1)
    if not stream: raise RuntimeError('could not create Sonic stream')
    output=[]; total=0; fed=0; events=[]; started=time.perf_counter()
    def drain():
        nonlocal total
        while True:
            available=probe.sonic.sonicSamplesAvailable(stream)
            if available < 0: raise RuntimeError('invalid output count')
            if available == 0:return
            buf=np.empty(available,dtype=np.float32)
            got=probe.sonic.sonicReadFloatFromStream(stream,buf.ctypes.data_as(probe.fp),available)
            if not 0 < got <= available:raise RuntimeError('Sonic read failed')
            output.append(buf[:got]);total+=got
    try:
        # Setter changes take place only on complete 20 ms input boundaries.
        splits=[0, (len(source)//3//CHUNK)*CHUNK, (2*len(source)//3//CHUNK)*CHUNK]
        if not 0 < splits[1] < splits[2] < len(source):raise ValueError('speech sample too short')
        current=0
        probe.sonic.sonicSetPitch(stream,1.0)
        for offset in range(0,len(source),CHUNK):
            if current < len(splits) and offset == splits[current]:
                probe.sonic.sonicSetSpeed(stream,rates[current])
                events.append({'source_frame':offset,'rate':rates[current],'output_frames_drained':total})
                current+=1
            chunk=np.ascontiguousarray(source[offset:offset+CHUNK], dtype=np.float32)
            if not probe.sonic.sonicWriteFloatToStream(stream,chunk.ctypes.data_as(probe.fp),len(chunk)):
                raise RuntimeError('Sonic write failed')
            fed+=len(chunk);drain()
        if not probe.sonic.sonicFlushStream(stream):raise RuntimeError('Sonic flush failed')
        drain()
    finally:probe.sonic.sonicDestroyStream(stream)
    return np.concatenate(output), events, (time.perf_counter()-started)*1000

def expected(frame, events):
    out=0.0
    for i,event in enumerate(events):
        end=events[i+1]['source_frame'] if i+1 < len(events) else frame
        if frame <= event['source_frame']: break
        out+=max(0, min(frame,end)-event['source_frame'])/event['rate']
        if frame <= end:break
    return out

def analyze(wav_path, meta_path, rates):
    with wave.open(str(wav_path),'rb') as wav:
        if (wav.getnchannels(),wav.getsampwidth(),wav.getframerate()) != (1,2,RATE):raise ValueError('expected mono 24 kHz PCM16')
        source=np.frombuffer(wav.readframes(wav.getnframes()),dtype='<i2').astype(np.float32)/32768.
    metadata=json.loads(meta_path.read_text());words=metadata['runs'][0]['words']
    if not words:raise ValueError('missing model-derived word timing')
    output,events,cpu_ms=stretch(source,rates)
    # Search a wide band around the hypothetical zero-buffer piecewise map.
    # The chosen path can be biased by that map and is not acoustic annotation.
    mapping,cost=spectral.align(source,output,1.0,band_seconds=0.5,
        expected_mapping=lambda i: expected(i*spectral.HOP,events)/spectral.HOP)
    marks=[]
    for word in words:
        frame=word['samples'][0]
        index=max(0,min(len(mapping)-1,round((frame-spectral.WINDOW/2)/spectral.HOP)))
        estimated=(mapping[index]*spectral.HOP+spectral.WINDOW/2)*1000/RATE
        nominal=expected(frame,events)*1000/RATE
        marks.append({'word':word['text'],'source_ms':round(frame*1000/RATE,1),
            'nominal_ms':round(nominal,1),'estimated_output_ms':round(estimated,1),
            'estimated_offset_ms':round(estimated-nominal,1)})
    return {'text':metadata['input_text'],'source_sha256':hashlib.sha256(wav_path.read_bytes()).hexdigest(),
        'rates':rates,'events':events,'source_frames':len(source),'output_frames':len(output),
        'nominal_output_frames':round(expected(len(source),events),1),'processing_ms':round(cpu_ms,2),
        'path_cost':round(cost,2),'max_abs_estimated_word_offset_ms':max(abs(mark['estimated_offset_ms']) for mark in marks),'words':marks}

if __name__=='__main__':
    base=Path(sys.argv[1]); output=Path(sys.argv[2])
    inputs=[(base/'source.wav',base/'source.json')]+[(base/'corpus'/f'sample-{i}.wav',base/'corpus'/f'sample-{i}.json') for i in (1,4,5)]
    rates=[[1.,1.,1.],[1.,2.,0.5],[2.,0.5,1.],[0.5,1.5,2.]]
    result={'sample_rate':RATE,'window_ms':25,'hop_ms':10,'search_band_ms':500,
        'method':'single uninterrupted Sonic stream, 20 ms input writes; changes occur before the indicated write',
        'limitation':'Spectral DTW centered on a nominal piecewise map and model word timings; not human acoustic ground truth.',
        'results':[analyze(wav,meta,speeds) for wav,meta in inputs for speeds in rates]}
    output.write_text(json.dumps(result,indent=2)+'\n')
    for row in result['results']:
        print(row['rates'], row['max_abs_estimated_word_offset_ms'],row['text'],flush=True)
