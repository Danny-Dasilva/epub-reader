import unittest
import numpy as np
import live_speech_probe as live

class LiveRateTests(unittest.TestCase):
    def test_piecewise_clock_and_event_boundaries(self):
        events=[{'source_frame':0,'rate':1.0}, {'source_frame':24000,'rate':2.0}, {'source_frame':48000,'rate':0.5}]
        for frame, output in [(0,0), (12000,12000), (24000,24000), (36000,30000),
                              (48000,36000), (60000,60000), (72000,84000)]:
            self.assertEqual(live.expected(frame,events),output)

    def test_streaming_speed_changes_preserve_tone_pitch_and_close_duration(self):
        frames=3*live.RATE
        signal=(0.2*np.sin(2*np.pi*440*np.arange(frames)/live.RATE)).astype(np.float32)
        output,events,_=live.stretch(signal,[1.,2.,0.5])
        self.assertEqual([e['source_frame'] for e in events],[0,24000,48000])
        self.assertLess(abs(len(output)-live.expected(frames,events)),live.RATE*0.15)
        crossings=np.count_nonzero((output[:-1]<=0)&(output[1:]>0))
        hz=crossings*live.RATE/len(output)
        self.assertTrue(425<hz<455, hz)
        self.assertTrue(np.isfinite(output).all())

if __name__=='__main__':unittest.main()
