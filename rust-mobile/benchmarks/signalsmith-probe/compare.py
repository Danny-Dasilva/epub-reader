#!/usr/bin/env python3
"""Offline dynamic-rate Signalsmith experiment; spectral alignment is not ground truth."""
import hashlib, json, os, subprocess, sys, tempfile, time, wave
from pathlib import Path
import numpy as np
root=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(root/'benchmarks/desktop-speed-sonic'))
import unmodified_probe as spectral
import live_speech_probe as sonic
RATE=24000
binary=Path(os.environ.get('SIGNALSMITH_PROBE',str(root/'benchmarks/signalsmith-probe/narrator-signalsmith-probe-linux-x86_64')))
source_dir=root/'benchmarks/results/desktop-sonic-probe'
output=root/'benchmarks/results/signalsmith-live-speech'
output.mkdir(parents=True,exist_ok=True)

def run(source,rates,work):
    src=work/'source.f32';dst=work/'output.f32'
    np.asarray(source,dtype='<f4').tofile(src)
    completed=subprocess.run([str(binary),str(src),str(dst),*[str(round(v*100)) for v in rates]],check=True,capture_output=True,text=True)
    meta=json.loads(completed.stdout); audio=np.fromfile(dst,dtype='<f4')
    if len(audio)!=meta['output_frames'] or not np.isfinite(audio).all(): raise RuntimeError('invalid stretcher output')
    return audio,meta

def save_listening_wav(path, audio):
    # Output is unnormalized; record clipping if the conversion exceeds PCM16.
    clipped=int(np.count_nonzero(np.abs(audio)>1.))
    samples=(np.clip(audio,-1.,1.)*32767.).astype('<i2')
    with wave.open(str(path),'wb') as wav:
        wav.setnchannels(1);wav.setsampwidth(2);wav.setframerate(RATE);wav.writeframes(samples.tobytes())
    return {'file':path.name,'peak':round(float(np.max(np.abs(audio))),6),'clipped_samples':clipped,
        'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}

def analyze(wav_path,meta_path,rates,work):
    with wave.open(str(wav_path),'rb') as wav:
        if (wav.getnchannels(),wav.getsampwidth(),wav.getframerate())!=(1,2,RATE):raise ValueError('expected mono 24 kHz PCM16')
        source=np.frombuffer(wav.readframes(wav.getnframes()),dtype='<i2').astype(np.float32)/32768.
    metadata=json.loads(meta_path.read_text()); words=metadata['runs'][0]['words']
    if not words: raise ValueError('missing model word timing')
    stretched,stats=run(source,rates,work)
    if rates==[1.,1.,1.]:
        denom=np.linalg.norm(source)*np.linalg.norm(stretched)
        if not denom:raise RuntimeError('silent unity comparison')
        stats['unity_correlation']=round(float(np.dot(source,stretched)/denom),6)
        if stats['unity_correlation'] < 0.99:raise AssertionError('unity rate no longer matches source')
    if wav_path.name=='sample-4.wav' and rates==[1.,2.,.5]:
        reference,_,_=sonic.stretch(source,rates)
        stats['listening_samples']=[save_listening_wav(output/'signalsmith.wav',stretched),
            save_listening_wav(output/'sonic.wav',reference)]
    events=stats['events']
    mapping,cost=spectral.align(source,stretched,1.0,band_seconds=0.5,
        expected_mapping=lambda i:sonic.expected(i*spectral.HOP,events)/spectral.HOP)
    marks=[]
    for word in words:
        frame=word['samples'][0]
        i=max(0,min(len(mapping)-1,round((frame-spectral.WINDOW/2)/spectral.HOP)))
        actual=(mapping[i]*spectral.HOP+spectral.WINDOW/2)*1000/RATE
        nominal=sonic.expected(frame,events)*1000/RATE
        marks.append({'word':word['text'],'source_ms':round(frame*1000/RATE,1),'nominal_ms':round(nominal,1),
            'estimated_output_ms':round(actual,1),'estimated_offset_ms':round(actual-nominal,1)})
    return {'text':metadata['input_text'],'source_sha256':hashlib.sha256(wav_path.read_bytes()).hexdigest(),
        'rates':rates,**stats,'path_cost':round(cost,2),'max_abs_estimated_word_offset_ms':max(abs(mark['estimated_offset_ms']) for mark in marks),'words':marks}

with tempfile.TemporaryDirectory(prefix='narrator-signalsmith-') as temp:
    work=Path(temp)
    # Tone is only a sanity check of pitch and duration; this is not a listening test.
    tone=(.2*np.sin(2*np.pi*440*np.arange(3*RATE)/RATE)).astype(np.float32)
    tone_out,tone_meta=run(tone,[1.,2.,.5],work)
    crossings=np.count_nonzero((tone_out[:-1]<=0)&(tone_out[1:]>0))
    frequency=crossings*RATE/len(tone_out)
    if not 425<frequency<455:raise AssertionError(f'tone pitch {frequency}')
    inputs=[(source_dir/'source.wav',source_dir/'source.json')]+[(source_dir/'corpus'/f'sample-{i}.wav',source_dir/'corpus'/f'sample-{i}.json') for i in (1,4,5)]
    rates=[[1.,1.,1.],[1.,2.,.5],[2.,.5,1.],[.5,1.5,2.]]
    results=[analyze(wav,meta,speeds,work) for wav,meta in inputs for speeds in rates]
    report={'sample_rate':RATE,'window_ms':25,'hop_ms':10,'search_band_ms':500,
        'method':'Signalsmith default preset, 20 ms input blocks; seek pre-roll and flush tail; processing-time changes on input boundaries',
        'limitation':'Spectral DTW centered on nominal map and model word timings, not acoustic ground truth.',
        'tone_test':{'frequency_hz':round(frequency,2),**tone_meta},'results':results}
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n')
    for row in results:print(row['rates'],row['max_abs_estimated_word_offset_ms'],row['text'],flush=True)
