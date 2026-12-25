"""Make the synthetic mono 16 kHz, little-endian signed PCM fixtures from the held-out speaker split in models/training/stop/speak.py.

Use the en_US-libritts-high model in os/docs/train-call.md. LibriTTS train-clean-360, CC BY 4.0.
Run with piper-tts 1.9.2, numpy and scipy. Keep the generated samples fixed across CI plays.
"""
import json
from pathlib import Path
import sys
import numpy as np
import onnxruntime as ort
from piper_tts import PiperVoice, SynthesisConfig
from piper_tts.config import PiperConfig
from scipy.signal import resample_poly

out = Path(__file__).resolve().parent
model = Path(sys.argv[1])
options = ort.SessionOptions()
options.intra_op_num_threads = 2
options.inter_op_num_threads = 1
session = ort.InferenceSession(str(model), options, providers=["CPUExecutionProvider"])
voice = PiperVoice(session, PiperConfig.from_dict(json.loads(Path(str(model)+".json").read_text())))
words = {"answer": "Hey Lamp, how do leaves change color?", "dance": "Hey Lamp, do a body wave dance.",
         "show": "Hey Lamp, give me a light show.", "stop": "Stop."}
manifest = []
for i in range(20):
    # A spread across the 113 voices held out of training. No detector selects the clips.
    speaker = 8 * (i * 43 % 113) + 7
    for what, text in words.items():
        config = SynthesisConfig(speaker_id=speaker, length_scale=0.93 + i % 5 * 0.04, noise_scale=0.56, noise_w_scale=0.6)
        audio = np.concatenate([c.audio_int16_array for c in voice.synthesize(text, syn_config=config)])
        pcm = resample_poly(audio.astype(float), 320, 441)
        # Trim silence once, before scaling the quiet copy, so both have exactly the same endpoint.
        full = np.max(np.abs(pcm))
        edges = np.flatnonzero(np.abs(pcm) > full * 10**(-46/20))
        pcm = pcm[edges[0]:edges[-1]+1] * (24000/full)
        print(i, speaker, what, round(len(pcm)/16000,3), flush=True)
        for db in ((0,-12) if what=="stop" else (0,)):
            filename = f"{i:02}-{what}{db or ''}.pcm"
            data = np.rint(pcm * 10**(db/20)).astype("<i2")
            (out/filename).write_bytes(data.tobytes())
            manifest.append(dict(file=filename, text=text, speaker=speaker, samples=len(data), gain_db=db))
(out/"clips.json").write_text(json.dumps(manifest,indent=1)+"\n")
