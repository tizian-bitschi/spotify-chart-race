"""Use rising tones to identify the recording and source position in a mix."""

import subprocess


def rising_tone(path, hz, seconds):
    # The pitch rises by 40 Hz per second.
    subprocess.run([
        "ffmpeg", "-v", "error", "-f", "lavfi", "-i",
        f"aevalsrc=0.1*sin(2*PI*({hz}*t+20*t*t)):d={seconds}",
        path,
    ], check=True)


def pitch_at(audio, second):
    """Count rising zero crossings over one second centered at the given time."""
    rate = audio.getframerate()
    audio.setpos(round((second - 0.5) * rate))
    channel = memoryview(audio.readframes(rate)).cast("h")[::audio.getnchannels()]
    if len(channel) != rate:
        raise AssertionError(f"Incomplete audio sample at {second}s")
    return sum(a <= 0 < b for a, b in zip(channel, channel[1:]))
