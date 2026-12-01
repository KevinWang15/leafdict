"""Verify cold and warm pronunciation output using an isolated ALSA file sink."""

from array import array
from itertools import groupby
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import wave


def write_clip(path):
    rate = 44100
    samples = array("h")
    for frequency in [440, 880]:
        samples.extend(round(12000 * math.sin(2 * math.pi * frequency * frame / rate))
                       for frame in range(rate // 10))
    with wave.open(str(path), "wb") as clip:
        clip.setparams((1, 2, rate, 0, "NONE", "not compressed"))
        clip.writeframes(samples.tobytes())


def check_capture(path):
    with wave.open(str(path), "rb") as capture:
        rate = capture.getframerate()
        channels = capture.getnchannels()
        assert capture.getsampwidth() == 2
        size = rate // 100
        tones = []
        while data := capture.readframes(size):
            mono = array("h", data)[::channels]
            if max(mono) > 1000:
                cycles = sum(a <= 0 < b for a, b in zip(mono, mono[1:]))
                tones.append("high" if cycles >= 7 else "low")
    runs = [(tone, len(list(frames))) for tone, frames in groupby(tones)]
    runs = [(tone, count) for tone, count in runs if count > 1]
    assert [tone for tone, _ in runs] == ["low", "high", "low", "high"], runs
    assert all(8 <= count <= 12 for _, count in runs), runs
    print("Both 200 ms clips retained their opening and closing tones.")


with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    clip, output, config = root / "clip.wav", root / "out.wav", root / "alsa.conf"
    write_clip(clip)
    config.write_text(f'''
pcm.null {{ type null }}
pcm.capturefile {{ type file slave.pcm "null" file "{output}" format "wav" }}
pcm.!default {{ type plug slave {{ pcm "capturefile" format S16_LE rate 44100 channels 2 }} }}
''')
    clips = [clip]
    if encoder := shutil.which("lame"):
        mp3 = root / "clip.mp3"
        subprocess.run([encoder, "--silent", str(clip), str(mp3)], check=True)
        clips.append(mp3)
    for audio in clips:
        output.unlink(missing_ok=True)
        command = sys.argv[1:] or ["cargo", "test", "--locked"]
        subprocess.run([*command, "speech::recordings::tests::capture_cold_and_warm",
                        "--", "--exact", "--ignored"], check=True, timeout=120,
                       env=dict(os.environ, ALSA_CONFIG_PATH=str(config), PULSE_SERVER="unix:/nonexistent",
                                LEAFDICT_AUDIO_TEST_CLIP=str(audio)))
        check_capture(output)
