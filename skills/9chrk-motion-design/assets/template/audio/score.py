# /// script
# requires-python = ">=3.10"
# dependencies = ["librosa>=0.10", "numpy", "scipy", "soundfile"]
# ///
"""LIC Booking — « Pendant que tu dors »: bespoke score + bespoke SFX, locked to the picture's own events.

    node lic-launch/audio/events.mjs && MOTION_REEL_SKILL=<skill> uv run lic-launch/audio/score.py

Reads  audio/events.json (beats exported from timing.js + the scenes: clock ticks, 08:00, tile flips, the
       loss, snoreAt(k), mineAt(i), the logo, the placed VO phrases)
Writes audio/music.wav (score), audio/sfx.wav (sound design), beats.json (the exact 120 bpm grid both
       are built on), and prints a measurement report (levels per section, event onsets found in the stems).

120 bpm, 90 beats = 45 s. Act 1 in D minor (night, red): a tuned wooden clock (D5 tick / A4 tock),
a drone and a heartbeat that tighten toward 08:00, a swarm of mouse clicks, silence, the 08:00 impact,
a driving pulse under the rush, an inhale into the shock on « Partie ». Then silence and room tone, snores
on the sleeper's own breath, and D major: the brand motif (A4 D5 F#5 A5 D6, glass) one note per blue tile,
resolving on the logo.
"""
import json
import os
import sys
from pathlib import Path

import numpy as np
import soundfile as sf


def _skill_dir():
    if os.environ.get("MOTION_REEL_SKILL"):
        return Path(os.environ["MOTION_REEL_SKILL"])
    sys.exit("set MOTION_REEL_SKILL to the motion-reel skill folder (the one holding scripts/dsp.py)")


sys.path.insert(0, str(_skill_dir() / "scripts"))
import dsp  # noqa: E402
from dsp import SR, filt, hz, tvec, adsr, saw, sweep_filter, sub_drop, whoosh, kick, Bus, reverb, limit  # noqa: E402

HERE = Path(__file__).resolve().parent
FILM = HERE.parent
EV = json.loads((HERE / "events.json").read_text())
BPM, DUR, NB = 120, 45.0, 90
B = 60 / BPM
VO, S = EV["VO"], EV["S"]
dsp.seed(1119)
R = np.random.default_rng(1119)


def sec(beat):
    return beat * B


# ---------------------------------------------------------------- instruments (sound design)

def wood_tick(f, length=0.18, bright=1.0):
    """Tuned woodblock: two inharmonic modes + a click. The clock is pitched (D5 tick / A4 tock)."""
    n = int(length * SR); t = tvec(n)
    body = np.sin(2 * np.pi * f * t) * np.exp(-t / 0.035) + 0.45 * np.sin(2 * np.pi * f * 2.76 * t) * np.exp(-t / 0.012)
    click = filt(R.standard_normal(n) * np.exp(-t / 0.0015), "highpass", 2500) * 0.5 * bright
    return (body + click) * (1 - np.exp(-t / 0.0004))


def mouse_click(var=0.0):
    """Press + release of a real mouse switch: two tiny transients 70-95 ms apart, a plastic resonance."""
    n = int(0.16 * SR); t = tvec(n); out = np.zeros(n)
    f0 = 2600 + 900 * var
    for k, (dt, g) in enumerate(((0.0, 1.0), (0.07 + 0.025 * abs(var), 0.55))):
        i = int(dt * SR); m = n - i; tt = tvec(m)
        tr = filt(R.standard_normal(m) * np.exp(-tt / 0.0009), "highpass", 1800)
        ping = np.sin(2 * np.pi * (f0 * (1.25 if k else 1)) * tt) * np.exp(-tt / 0.006) * 0.6
        out[i:] += g * (tr + ping)
    return out * 0.6


def heartbeat():
    n = int(0.5 * SR); t = tvec(n)
    def thump(d, g):
        tt = np.clip(t - d, 0, None)
        return g * np.sin(2 * np.pi * (48 + 40 * np.exp(-tt / 0.03)) * tt) * np.exp(-tt / 0.09) * (t >= d)
    return np.tanh(1.5 * (thump(0, 1) + thump(0.16, 0.6)))


def impact_0800():
    """08:00: a sub drop, a struck low D, a dark noise slam and an inharmonic metal ring (the alarm)."""
    n = int(2.6 * SR); t = tvec(n)
    sub = np.pad(sub_drop(1.6, 95, 31), (0, n - int(1.6 * SR)))
    boom = np.sin(2 * np.pi * hz("D2") * t) * np.exp(-t / 0.5) * 0.7
    slam = filt(R.standard_normal(n) * np.exp(-t / 0.09), "lowpass", 2200) * 0.8
    metal = sum(np.sin(2 * np.pi * hz("D5") * r * t) * np.exp(-t / d) for r, d in ((1, 0.9), (2.41, 0.6), (3.93, 0.35), (5.3, 0.2))) * 0.12
    return np.tanh(1.4 * (sub + boom + slam + metal))


def choc():
    """« Partie. »: a muffled, heavy blow (the door shuts), no ring."""
    n = int(2.0 * SR); t = tvec(n)
    k = np.pad(kick(soft=True), (0, n - int(0.42 * SR)))
    sub = np.pad(sub_drop(1.4, 70, 28), (0, n - int(1.4 * SR)))
    body = filt(R.standard_normal(n) * np.exp(-t / 0.05), "lowpass", 500) * 0.9
    return np.tanh(1.6 * (k * 0.9 + sub + body))


def inhale(length):
    """Reverse-swell into the shock: noise opening upward, cut dead at the end."""
    n = int(length * SR); p = np.linspace(0, 1, n)
    x = sweep_filter(R.standard_normal(n), 300 * (12 ** p), "bandpass", 1.4)
    return x * p ** 3


def crowd(length):
    """The others breathing at their screens: a band of pink-ish noise, slowly beating."""
    n = int(length * SR); t = tvec(n)
    x = filt(np.cumsum(R.standard_normal(n)) * 0.02 + R.standard_normal(n) * 0.3, "bandpass", [250, 1800])
    am = 0.7 + 0.3 * np.sin(2 * np.pi * 0.9 * t + 1) * np.sin(2 * np.pi * 0.37 * t)
    return x * am


def snore(length=1.05):
    """A snore on the inhale: a fluttering soft palate (~30 Hz) chopping a low buzz + breath, through
    two vocal-tract formants. Peak at 40 % of its length."""
    n = int(length * SR); t = tvec(n); p = t / length
    env = np.where(p < 0.4, (p / 0.4) ** 1.6, ((1 - p) / 0.6) ** 1.3)
    fl = 29 + 4 * np.sin(2 * np.pi * 1.3 * t)
    flutter = 0.5 + 0.5 * np.sign(np.sin(2 * np.pi * np.cumsum(fl) / SR)) * 0.85
    buzz = filt(saw(92 + 10 * p, n), "lowpass", 900) * 0.5
    air = R.standard_normal(n) * 0.6
    src = (buzz + air) * flutter
    x = filt(src, "bandpass", [280, 480]) * 1.2 + filt(src, "bandpass", [800, 1150]) * 0.5 + filt(src, "lowpass", 220) * 0.6
    return np.tanh(1.3 * x * env)


def exhale(length=1.3):
    n = int(length * SR); p = np.linspace(0, 1, n)
    return filt(R.standard_normal(n), "bandpass", [500, 1500]) * np.sin(np.pi * p) ** 2 * 0.35


def cut_whoosh(length=0.6, f0=600, f1=3500):
    """A short air pass whose peak (70 %) lands on a cut."""
    return whoosh(length, f0, f1, peak=0.7, q=1.3)


def page_flick():
    """A calendar page turning: a dry paper snap with a short airy tail."""
    n = int(0.25 * SR); t = tvec(n)
    snap = filt(R.standard_normal(n) * np.exp(-t / 0.004), "bandpass", [1500, 7000])
    air = filt(R.standard_normal(n) * np.exp(-t / 0.05), "bandpass", [800, 3000]) * 0.3
    return snap + air


def room_tone(length):
    n = int(length * SR)
    return filt(R.standard_normal(n), "lowpass", 320) * 0.25 + filt(R.standard_normal(n), "bandpass", [2000, 6000]) * 0.015


def whir(length, rate):
    """The spinner: a soft rotating whoosh at the spinner's own turn rate."""
    n = int(length * SR); t = tvec(n)
    x = filt(R.standard_normal(n), "bandpass", [900, 2600])
    return x * (0.55 + 0.45 * np.sin(2 * np.pi * rate * t)) * 0.4


# ---------------------------------------------------------------- instruments (music)

def glass(note, length=2.2, g=1.0):
    """The brand's voice: a struck glass/marimba tone (fundamental + two inharmonic partials)."""
    f = hz(note); n = int(length * SR); t = tvec(n)
    x = np.sin(2 * np.pi * f * t) * np.exp(-t / 1.1) + 0.35 * np.sin(2 * np.pi * f * 2.76 * t) * np.exp(-t / 0.3) \
        + 0.12 * np.sin(2 * np.pi * f * 5.4 * t) * np.exp(-t / 0.12)
    return g * x * (1 - np.exp(-t / 0.002))


def drone(length, notes=("D1", "D2", "A2")):
    n = int(length * SR); t = tvec(n)
    x = sum(np.sin(2 * np.pi * hz(nt) * t + i) * (0.9 / (i + 1)) for i, nt in enumerate(notes))
    x += filt(saw(hz("D2") * 1.003, n), "lowpass", 300) * 0.25
    return x


def cluster(length, cut):
    """Dark dissonant pad (D3 Eb3 A3): the tension under the clock."""
    return dsp.pad_chord(["D3", "Eb3", "A3"], length, cut, attack=1.2, release=0.4)


def hat(open_=False):
    return dsp.hat(open_)


# ---------------------------------------------------------------- arrangement

def build():
    mus, sfx = Bus(DUR, BPM), Bus(DUR, BPM)
    T08, FRZ = EV["T08"], EV["freeze"]
    tous, yeux, doigt = VO["tous"]["at"], VO["yeux"]["at"], VO["doigt"]["at"]
    rame, P0, loss, partie, dors = VO["rame"]["at"], S["perte"][0], EV["loss"], VO["partie"]["at"], S["dors"][0]
    vo_spans = sorted((v["at"], v["end"] or v["at"] + 0.6 * len(v["text"].split())) for v in VO.values())
    under_vo = lambda b: any(a <= b <= e for a, e in vo_spans)
    next_vo = lambda b: min([a for a, _ in vo_spans if a > b], default=1e9)

    def under(sig, beat, depth=None):
        """No automatic ducking under the voice (Jawad, 18 nov.): beds keep a fixed level; the mix
        makes room for the voice with static gains and EQ (mixdown.py)."""
        return sig

    # ---- ACT 1 · the clock (tick on every clock second; tocks tighten in between)
    for i, b in enumerate(EV["ticks"]):
        sfx.add(wood_tick(hz("D5"), bright=1 + 0.1 * i), b, gain=0.55 + 0.05 * i, pan=0.0)
    for b in np.arange(1.0, FRZ - 0.2, 0.5):
        if any(abs(b - x) < 0.01 for x in EV["ticks"]):
            continue
        dens = 1.0 if b % 1 == 0 else (0.0 if b < yeux else 1.0)   # tock on beats, then on every half beat
        if dens:
            sfx.add(wood_tick(hz("A4"), 0.12, 0.6), b, gain=0.18 + 0.2 * b / T08, pan=-0.15)
    for b in EV["postTicks"]:                                         # the small clock keeps counting
        sfx.add(wood_tick(hz("D5"), bright=1.4), b, gain=0.35)
    # drone + cluster swelling toward 08:00, cut dead at the freeze
    L = sec(FRZ)
    d = drone(L) * np.linspace(0.25, 1.0, int(L * SR)) ** 1.5
    mus.add(d * 0.32, 0)
    mus.add(cluster(L, (300, 2400)) * 0.5, 0)
    # heartbeat from « tous », one per beat (double thump)
    for b in np.arange(tous, FRZ - 0.4, 1.0):
        mus.add(heartbeat() * (0.35 + 0.4 * (b - tous) / (FRZ - tous)), b)
    # the others: crowd breath from « tous » to the freeze
    cl = sec(FRZ - tous)
    sfx.add(under(crowd(cl) * np.linspace(0.2, 1, int(cl * SR)) * 0.22, tous), tous)
    # the swarm: clicks thicken from « Le doigt » to the freeze (seeded, panned across the room)
    for i in range(110):
        b = doigt + (FRZ - 0.15 - doigt) * (i / 110) ** 0.6 + R.uniform(-0.05, 0.05)
        sfx.add(mouse_click(R.uniform(-1, 1)), b, gain=R.uniform(0.18, 0.4), pan=R.uniform(-0.8, 0.8))
    # 08:00: the impact, and the frozen swarm firing at once
    sfx.add(impact_0800() * 0.9, T08)
    for i in range(40):
        sfx.add(mouse_click(R.uniform(-1, 1)), T08 + R.uniform(0, 0.6) + 0.02, gain=R.uniform(0.15, 0.35), pan=R.uniform(-0.9, 0.9))

    # ---- the rush: driving pulse in D minor, every flipped tile is a click (panned by its column)
    for b in np.arange(S["ruee"][0], rame, 1.0):
        mus.add(kick() * 0.55, b)
    for b in np.arange(S["ruee"][0], rame, 0.25):
        mus.add(hat() * (0.12 if b % 0.5 else 0.2), b, pan=0.25)
    for i, b in enumerate(np.arange(S["ruee"][0], rame, 0.5)):
        mus.add(dsp.bass_note(["D2", "D2", "F2", "D2", "C2", "D2", "A1", "D2"][i % 8], 0.24) * 0.42, b)
    mus.add(dsp.pad_chord(["D3", "F3", "A3", "C4"], sec(rame - S["ruee"][0]), (500, 1800), attack=0.3) * 0.38, S["ruee"][0])
    for b in EV["flips"]:
        if b < rame:
            sfx.add(mouse_click(R.uniform(-1, 1)), b - 0.02, gain=0.42, pan=R.uniform(-0.6, 0.6))
    # « Ça rame »: the pulse falls away to a heartbeat, the spinner whirs
    for b in np.arange(np.ceil(VO["rame"]["end"] or rame + 2), P0, 1.0):   # after the word: a thump would eat its m
        mus.add(heartbeat() * 0.55, b)
    mus.add(drone(sec(P0 - rame), ("D1", "D2")) * 0.25 * np.linspace(1, 0.6, int(sec(P0 - rame) * SR)), rame)
    sfx.add(under(whir(sec(P0 - rame), 5 / (2 * np.pi) / B), rame, 0.25), rame, gain=0.5)
    # the loss: an inhale from the push-in to « Partie », the crowd's clicks on your tile, the shock
    sfx.add(cut_whoosh(), P0 - 0.7 * 0.6 / B, gain=0.5, pan=0.2)       # back to the grid: peak on the cut
    sfx.add(inhale(sec(partie - P0)) * 0.55, P0)
    mus.add(dsp.riser(sec(partie - P0)) * 0.3, P0)
    sfx.add(mouse_click(0.3), loss - 0.03, gain=0.7)                  # the click that takes your room, on « Partie »
    for i in range(14):
        sfx.add(mouse_click(R.uniform(-1, 1)), loss + R.uniform(0.04, 0.3), gain=0.22, pan=R.uniform(-0.5, 0.5))
    sfx.add(choc(), partie + 0.1, gain=0.95)                         # on the vowel of « Partie », after its P

    # ---- ACT 2 · silence, room tone, snores on the sleeper's own breath
    sfx.add(cut_whoosh(1.2, 2600, 380) * 0.8, dors - 0.3, gain=0.22)   # the pull-back out of your eye: a long soft exhale of air
    rt = sec(S["veille"][0] - dors)
    sfx.add(under(room_tone(rt) * np.minimum(1, np.linspace(0, 6, int(rt * SR))), dors), dors, gain=0.5)
    for b in EV["snores"]:
        if b - 0.42 / B < dors - 0.1:                                  # nothing before the cut to the sleeper
            continue
        g = 1.25 if b < S["veille"][0] else 2.0                      # loud and clear (Jawad, 18 nov.): ~+8 dB vs v3
        ln = 1.05
        if not under_vo(b):                                           # between two lines: end before the next
            ln = float(np.clip(sec(next_vo(b) - b) / 0.6 - 0.05, 0.7, 1.05))
        sfx.add(snore(ln), b - 0.4 * ln / B, gain=g, pan=-0.1)
        if not under_vo(b + 1.6):
            sfx.add(exhale(), b + 1.6, gain=g * 0.8, pan=-0.1)
    # D major enters under « toi, tu dors »
    pad_in = VO["dors"]["at"] + 1
    mus.add(dsp.pad_chord(["D3", "F#3", "A3", "E4"], sec(S["ouverture"][0] - pad_in), (400, 1400), attack=2.5, release=1.0) * 0.4, pad_in)
    sfx.add(cut_whoosh(0.8, 1800, 500), S["veille"][0] - 0.7 * 0.8 / B, gain=0.3)   # back to the day before
    sfx.add(page_flick(), S["veille"][0], gain=0.45, pan=0.2)                          # a calendar page turns
    # la veille: the motif's first three notes on « Une salle. », « Une heure. », « C'est tout. »
    for note, key in (("A4", "usalle"), ("D5", "uheure"), ("F#5", "tout")):
        mus.add(reverb(np.stack([glass(note)] * 2) * 0.38, wet=0.35), VO[key]["at"])

    # ---- the opening: a discreet kick, a bright pluck bed, one motif note per blue tile
    op = S["ouverture"][0]
    for b in np.arange(op, S["reveil"][0], 1.0):
        mus.add(kick(soft=True) * 0.4, b)
    for i, b in enumerate(np.arange(op, S["reveil"][0], 0.5)):
        mus.add(dsp.pluck([["D4", "A4"], ["F#4", "D5"], ["A4", "E5"], ["F#4", "D5"]][i % 4], 0.25) * 0.16, b, pan=0.3 * (1 if i % 2 else -1))
    mus.add(dsp.pad_chord(["D3", "A3", "F#4", "B4"], sec(S["reveil"][0] - op), (900, 2600), attack=0.5) * 0.3, op)
    for i, (b, note) in enumerate(zip(EV["mine"], ["A4", "D5", "F#5", "A5", "D6"])):
        mus.add(reverb(np.stack([glass(note, 2.0)] * 2) * 0.5, wet=0.3), b, pan=-0.4 + 0.2 * i)

    # ---- the wake-up: G/D -> D, a soft bell on the confirmed card
    rv = S["reveil"][0]
    mus.add(dsp.pad_chord(["D3", "G3", "B3", "D4"], sec(2), 1500, attack=0.4) * 0.38, rv)
    mus.add(dsp.pad_chord(["D3", "F#3", "A3", "D4"], sec(S["end"][0] - rv - 2), 1800, attack=0.6) * 0.38, rv + 2)
    mus.add(reverb(np.stack([glass("D6", 2.5, 0.6)] * 2), wet=0.4), EV["card"])   # the confirmed card lands

    # ---- signature: the motif lands with the three bars, resolves on D
    lg = EV["logo"]
    sfx.add(sub_drop(1.2, 80, 36) * 0.35, lg)
    for i, note in enumerate(["A4", "D5", "F#5"]):
        mus.add(reverb(np.stack([glass(note, 3.0)] * 2) * 0.55, wet=0.45), lg - 0.1 + i * 0.35)
    tail = sec(NB - lg) - 0.2
    end = dsp.pad_chord(["D2", "A2", "D3", "F#3", "A3", "E4"], tail, (2400, 700), attack=0.05, release=2.5) * 0.5
    mus.add(reverb(end, wet=0.5), lg)
    return mus, sfx


def finish(bus, fade_out=1.6):
    x = bus.x[:, : bus.n]
    n = int(fade_out * SR)
    x[:, -n:] *= np.linspace(1, 0, n) ** 2
    return x


def main():
    mus, sfx = build()
    m, s = finish(mus), finish(sfx)
    # leave the masters to mix.mjs: just keep each stem clear of clipping, same scale for both
    peak = max(np.abs(m).max(), np.abs(s).max())
    m, s = m / peak * 0.8, s / peak * 0.8
    sf.write(HERE / "music.wav", m.T.astype(np.float32), SR)
    sf.write(HERE / "sfx.wav", s.T.astype(np.float32), SR)
    grid = {"bpm": 120.0, "period": B, "offset": 0.0, "beats": [round(i * B, 5) for i in range(NB + 1)],
            "source": "score.py (bespoke, synthesized on the exact grid)", "duration": DUR,
            "sections": [{"name": "act1", "beat": 0}, {"name": "rush", "beat": S["ruee"][0]}, {"name": "sleep", "beat": S["dors"][0]},
                         {"name": "opening", "beat": S["ouverture"][0]}, {"name": "end", "beat": S["end"][0]}]}
    (FILM / "beats.json").write_text(json.dumps(grid, indent=1))
    # measurement report: RMS per section (dBFS), both stems
    def db(x):
        return 20 * np.log10(np.sqrt(np.mean(x ** 2)) + 1e-9)
    secs = [("0 clock", 0, EV["freeze"]), ("freeze", EV["freeze"], EV["T08"]), ("rush", S["ruee"][0], S["perte"][0]),
            ("loss", S["perte"][0], S["dors"][0]), ("sleep", S["dors"][0], S["veille"][0]), ("veille", S["veille"][0], S["ouverture"][0]),
            ("opening", S["ouverture"][0], S["reveil"][0]), ("wake", S["reveil"][0], S["end"][0]), ("end", S["end"][0], NB)]
    for name, a, b in secs:
        i0, i1 = int(sec(a) * SR), int(sec(b) * SR)
        print(f"  {name:8s} beats {a:5.1f}-{b:5.1f}   music {db(m[:, i0:i1]):6.1f} dBFS   sfx {db(s[:, i0:i1]):6.1f} dBFS")
    # event check, measured in the stems (not by ear): snore peaks vs snoreAt(k), glass onsets vs mineAt(i)
    def env(x, a, b, band):
        y = filt(x.mean(axis=0)[int(sec(a) * SR):int(sec(b) * SR)], "bandpass", band)
        w = int(0.02 * SR); e = np.sqrt(np.convolve(y ** 2, np.ones(w) / w, mode="same"))
        return e
    for b in EV["snores"]:
        if b - 0.42 / B < S["dors"][0] - 0.1:
            continue
        e = env(s, b - 1.2, b + 1.2, [250, 1200])
        print(f"  snore  beat {b:5.2f}: envelope peak {(np.argmax(e) / SR - sec(1.2)) * 1000:+6.0f} ms from snoreAt")
    for b, note in zip(EV["mine"], ["A4", "D5", "F#5", "A5", "D6"]):
        e = env(m, b - 0.4, b + 0.4, [hz(note) * 0.94, hz(note) * 1.06])   # this note's own band
        d = np.diff(e); on = np.argmax(d) / SR - sec(0.4)
        print(f"  tile   beat {b:5.2f}: steepest glass attack {on * 1000:+6.0f} ms from mineAt")
    print(f"-> audio/music.wav, audio/sfx.wav, beats.json  ({DUR} s, {NB} beats at {BPM} bpm)")


if __name__ == "__main__":
    main()
