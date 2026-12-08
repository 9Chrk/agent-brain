# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["soundfile", "numpy", "scipy", "faster-whisper>=1.1", "certifi"]
# ///
"""Intelligibility check, by measurement: transcribe the MIX (music + SFX under the voice) and diff it
against audio/script.txt word by word.   uv run demo-launch/audio/vo_check.py [audio/mix.wav]"""
import difflib
import os
import re
import sys
import unicodedata
from pathlib import Path

import certifi
import numpy as np
import soundfile as sf
from scipy.signal import resample_poly

os.environ.setdefault("SSL_CERT_FILE", certifi.where())
HERE = Path(__file__).resolve().parent


def norm(s):
    s = unicodedata.normalize("NFD", s.lower().replace("’", "'"))
    s = "".join(c for c in s if unicodedata.category(c) != "Mn")
    s = s.replace("7h59", "7 h 59").replace("8h", "8 heures")
    return [w for w in re.sub(r"[^a-z0-9' ]", " ", s).replace("' ", "'").split() if w]


path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "mix.wav"
y, sr = sf.read(path)
y = y.mean(axis=1) if y.ndim > 1 else y
y16 = resample_poly(y, 160, sr // 100).astype(np.float32)
from faster_whisper import WhisperModel  # noqa: E402
segs, _ = WhisperModel("large-v3-turbo", device="cpu", compute_type="int8").transcribe(y16, language="fr", beam_size=5)
heard = " ".join(s.text.strip() for s in segs)
print("HEARD:", heard)
a, b = norm((HERE / "script.txt").read_text()), norm(heard)
ops = [o for o in difflib.SequenceMatcher(a=a, b=b).get_opcodes() if o[0] != "equal"]
for tag, i1, i2, j1, j2 in ops:
    print(f"  {tag:8s} script: {' '.join(a[i1:i2]) or '-':30s} heard: {' '.join(b[j1:j2]) or '-'}")
print(f"{len(a) - sum(i2 - i1 for _, i1, i2, _, _ in ops)}/{len(a)} script words heard as written")
