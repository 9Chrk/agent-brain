# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "scipy", "soundfile", "librosa>=0.10"]
# ///
"""Final mix, static: no automatic ducking of anything under the voice (Jawad, 18 nov., v3).

    MOTION_REEL_SKILL=<skill> uv run lic-launch/audio/mixdown.py [--voice 6] [--sfx 2] [--compare]

v2 ducked the music (-9 dB) and the SFX (-7 dB) under every line and put the voice +12 dB over the
bed: the voice was clear but the SFX felt thin and pumped. v3 keeps every stem at a fixed level and
makes room for the voice the way a mixer would by hand:
1. voice: high-pass 90 Hz, gentle compression (3:1, so its level stays even), +2.5 dB presence at 3 kHz;
2. music: a fixed -3.5 dB dip at 2.5 kHz (the band where the words live), fixed level;
3. SFX: untouched, fixed level, `--sfx` dB louder relative to the music than the score wrote it;
4. voice gain fixed so that, while it speaks, the voice is `--voice` dB above music + SFX (RMS);
5. master -14 LUFS integrated / -1.3 dBTP (gain + 4x oversampled limiter, measured with ebur128).
Writes audio/mix.wav and audio/mix_nosfx.wav (same voice/music balance, SFX removed) and prints
the measurements. `--compare` also prints the same measurements for the v2 settings.
"""
import argparse
import os
import sys
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import resample_poly, sosfilt, butter

sys.path.insert(0, str(Path(os.environ["MOTION_REEL_SKILL"]) / "scripts"))
from dsp import SR, ebur128, limit  # noqa: E402

HERE = Path(__file__).resolve().parent
DUR = 45.0
db = lambda x: 10 ** (x / 20)


def load(name):
    y, sr = sf.read(HERE / name, always_2d=True)
    y = y.T
    if sr != SR:
        y = resample_poly(y, SR // 100, sr // 100, axis=1)
    if y.shape[0] == 1:
        y = np.vstack([y, y])
    n = int(DUR * SR)
    return np.pad(y, ((0, 0), (0, max(0, n - y.shape[1]))))[:, :n]


def smooth(g, ms):
    w = int(ms / 1000 * SR) | 1
    return np.convolve(g, np.ones(w) / w, mode="same")


def rms_db(x, m=None):
    x = x.mean(axis=0) if x.ndim > 1 else x
    if m is not None:
        x = x[m]
    return 10 * np.log10(np.mean(x ** 2) + 1e-12)


def peaking(f0, gain_db, q):
    """RBJ peaking biquad as a second-order section."""
    A, w = 10 ** (gain_db / 40), 2 * np.pi * f0 / SR
    al = np.sin(w) / (2 * q)
    b = [1 + al * A, -2 * np.cos(w), 1 - al * A]
    a = [1 + al / A, -2 * np.cos(w), 1 - al / A]
    return np.array([[*(np.array(b) / a[0]), 1.0, a[1] / a[0], a[2] / a[0]]])


def eq(x, sos):
    return sosfilt(sos, x, axis=1)


def compress(x, thr_db, ratio=3.0, att=0.008, rel=0.12):
    """Feed-forward RMS compressor on the voice only (keeps its level even, not a ducker)."""
    env = np.sqrt(smooth((x.mean(axis=0)) ** 2, 10) + 1e-12)
    lvl = 20 * np.log10(env)
    over = np.maximum(0, lvl - thr_db)
    gr = -over * (1 - 1 / ratio)
    # attack/release smoothing of the gain reduction
    out, g = np.empty_like(gr), 0.0
    ka, kr = np.exp(-1 / (att * SR)), np.exp(-1 / (rel * SR))
    for i, v in enumerate(gr):
        k = ka if v < g else kr
        g = k * g + (1 - k) * v
        out[i] = g
    return x * db(out)


def master(x, path, target=-14.0):
    tmp = HERE / "_pre.wav"
    g = 1.0
    for _ in range(6):
        y = limit(x * g, ceiling_db=-1.3)
        sf.write(tmp, y.T.astype(np.float32), SR)
        I, TP = ebur128(tmp)
        if abs(I - target) <= 0.1:
            break
        g *= 10 ** ((target - I) / 20)
    if path is not None:
        sf.write(path, y.T, SR, subtype="PCM_24")
    tmp.unlink()
    return I, TP, g


def speech_mask(vo):
    v = vo.mean(axis=0)
    e = np.sqrt(smooth(v ** 2, 20))
    m = e > np.max(e) * 10 ** (-42 / 20)
    return smooth(m.astype(float), 180) > 0


def report(name, voice, music, sfx, speech, out):
    bed = music + sfx
    I, TP, g = master(bed + voice, out)
    print(f"{name}")
    print(f"   master {I:.1f} LUFS, true peak {TP:.1f} dBTP" + (f" -> audio/{out.name}" if out else ""))
    print(f"   while speaking: voice {rms_db(voice, speech) - rms_db(bed, speech):+5.1f} dB over music+SFX, "
          f"SFX {rms_db(sfx, speech) - rms_db(voice, speech):+5.1f} dB vs voice")
    for part, m in (("speaking", speech), ("between lines", ~speech)):
        print(f"   SFX level in the master, {part:13s}: {rms_db(sfx * g, m):6.1f} dBFS RMS   "
              f"music {rms_db(music * g, m):6.1f} dBFS")
    pk = 20 * np.log10(np.abs((sfx * g).mean(axis=0)).max())
    print(f"   loudest SFX hit in the master: {pk:.1f} dBFS peak")
    return g


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--voice", type=float, default=4.0, help="voice above music+SFX while it speaks (dB, fixed gain)")
    ap.add_argument("--sfx", type=float, default=8.0, help="SFX relative to the music, vs the score (dB)")
    ap.add_argument("--act1", type=float, default=3.0, help="music+SFX boost before the cut to the sleeper (dB, fixed per section)")
    ap.add_argument("--compare", action="store_true", help="also measure the v2 settings (ducking, +12 dB)")
    a = ap.parse_args()
    music, sfx, vo = load("music.wav"), load("sfx.wav"), load("vo.wav")
    speech = speech_mask(vo)

    # voice chain: HPF 90 Hz -> compressor 3:1 -> presence +2.5 dB @ 3 kHz
    v = sosfilt(butter(2, 90, "highpass", fs=SR, output="sos"), vo, axis=1)
    thr = rms_db(v, speech) + 3          # compress only the louder syllables
    v = compress(v, thr)
    v = eq(v, peaking(3000, 2.5, 0.9))
    # music: fixed pocket for the words; SFX: fixed level
    m = eq(music, peaking(2500, -3.5, 0.8))
    s = sfx * db(a.sfx)
    # act 1 (the driving part, up to the cut to the sleeper) a fixed notch louder: a section level,
    # not a ducker (it does not follow the voice). 150 ms ramp ending on the cut.
    import json
    cut = json.loads((HERE / "events.json").read_text())["S"]["dors"][0] * 0.5
    t = np.arange(m.shape[1]) / SR
    sec_g = db(a.act1 * np.clip((cut - t) / 0.15, 0, 1))
    bed0 = m + s                         # voice gain is set on the unboosted bed: act 2 keeps v3's balance
    m, s = m * sec_g, s * sec_g

    bed = m + s
    gv = db(a.voice - (rms_db(v, speech) - rms_db(bed0, speech)))
    voice = v * gv
    print(f"fixed gains: voice {20*np.log10(gv):+.1f} dB, SFX {a.sfx:+.1f} dB vs music; no ducking anywhere")
    report("MIX v3 (static)", voice, m, s, speech, HERE / "mix.wav")
    report("TWIN v3 (no SFX)", voice, m, s * 0, speech, HERE / "mix_nosfx.wav")

    if a.compare:   # v2 settings on the same stems, for the numbers only (nothing written)
        duck = smooth(speech.astype(float), 60)
        m2, s2 = music * db(-9 * duck), sfx * db(-7 * duck)
        g2 = db(12 - (rms_db(vo, speech) - rms_db(m2 + s2, speech)))
        report("v2 for comparison (ducking -9/-7, voice +12)", vo * g2, m2, s2, speech, None)


if __name__ == "__main__":
    main()
