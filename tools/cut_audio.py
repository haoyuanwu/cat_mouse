"""Split the original Sound foley session into compact mono PCM cues."""
from array import array
from pathlib import Path
import wave
import sys

out = Path(__file__).resolve().parents[1] / "assets" / "audio"
out.mkdir(parents=True, exist_ok=True)
with wave.open(sys.argv[1], "rb") as w:
    assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (2, 2, 48000)
    pcm = array("h", w.readframes(w.getnframes()))
    if sys.byteorder != "little":
        pcm.byteswap()
mono = [(a+b+c+d)/4 for a,b,c,d in zip(*[iter(pcm)]*4)]
for name, start, end, peak in [
    ("meow", .075, 1.095, .54), ("chirp", 1.55, 1.95, .45),
    ("pat", 2.88, 3.15, .19), ("purr", 3.77, 6.36, .29)
]:
    x = mono[round(start * 24000):round(end * 24000)]
    dc = sum(x)/len(x)
    gain = peak * 32767 / max(abs(v-dc) for v in x)
    fade = 2400 if name == "purr" else 240
    v = array("h", (round((s-dc)*gain*min(1,i/fade,(len(x)-1-i)/(fade*2))) for i,s in enumerate(x)))
    if sys.byteorder != "little":
        v.byteswap()
    with wave.open(str(out / (name + ".wav")), "wb") as w:
        w.setparams((1,2,24000,0,"NONE",""))
        w.writeframes(v)
