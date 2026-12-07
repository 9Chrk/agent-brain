# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["torch", "torchaudio", "soundfile", "numpy", "scipy", "faster-whisper>=1.1", "certifi"]
# ///
"""VO take -> checked transcript + word timings (take time).

    uv run demo-launch/audio/vo_align.py demo-launch/audio/vo_fish.wav [--acronym "de mo"] [--whisper turbo]

1. Whisper (faster-whisper, local, fr) transcribes the take on its own: the independent check that every
   word, and the brand name, is actually said. Printed side by side with the script.
2. Forced alignment (torchaudio MMS_FA, CTC) of audio/script.txt against the take: per-word onsets
   (more precise than Whisper's own word stamps). Words are written in their spoken form for the aligner
   (digits spelled out, accents dropped); --acronym sets how the take pronounces the brand acronym.
Writes audio/vo_words.json: {take, dur, whisper: [{w,t0,t1}], words: [{w, line, t0, t1, score}]}
"""
import argparse
import os
import json
import re
import sys
import unicodedata
from pathlib import Path

import certifi
import numpy as np
import soundfile as sf
import torch
import torchaudio
from scipy.signal import resample_poly

HERE = Path(__file__).resolve().parent
os.environ.setdefault("SSL_CERT_FILE", certifi.where())   # python.org builds ship without a CA bundle
SPOKEN = {"7": "sept", "8": "huit", "59": "cinquante neuf", "h": "heures"}


def plain(s):
    s = unicodedata.normalize("NFD", s.lower().replace("’", "'"))
    s = "".join(c for c in s if unicodedata.category(c) != "Mn")
    return re.sub(r"[^a-z' ]", " ", s)


def script_words(acronym):
    out = []
    for li, line in enumerate((HERE / "script.txt").read_text().splitlines()):
        for w in line.split():
            core = w.strip(".,?…!:;")
            if not core:
                continue
            sp = SPOKEN.get(core) or (acronym if core == "DEMO" else plain(core))
            toks = [t.strip("'") for t in sp.split() if t.strip("'")]
            out.append({"w": w, "line": li, "spoken": toks})
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("take")
    ap.add_argument("--acronym", default="demo", help='spoken form of brand acronym, e.g. "demo" or "d e m o"')
    ap.add_argument("--whisper", default="large-v3-turbo")
    a = ap.parse_args()
    y, sr = sf.read(a.take)
    y = y.mean(axis=1) if y.ndim > 1 else y
    y16 = resample_poly(y, 160, sr // 100).astype(np.float32)
    dur = len(y) / sr

    # 1. independent transcript
    from faster_whisper import WhisperModel
    wm = WhisperModel(a.whisper, device="cpu", compute_type="int8")
    segs, _ = wm.transcribe(y16, language="fr", word_timestamps=True, beam_size=5, vad_filter=False)
    wh = [{"w": w.word.strip(), "t0": round(w.start, 3), "t1": round(w.end, 3)} for s in segs for w in s.words]
    print("WHISPER:", " ".join(w["w"] for w in wh))

    # 2. forced alignment of the script
    words = script_words(a.acronym)
    b = torchaudio.pipelines.MMS_FA
    m, tok, aligner = b.get_model(with_star=False).eval(), b.get_tokenizer(), b.get_aligner()
    flat = [t for w in words for t in w["spoken"]]
    with torch.inference_mode():
        em, _ = m(torch.from_numpy(y16).unsqueeze(0))
    spans = aligner(em[0], tok(flat))
    ratio = len(y16) / em.shape[1] / 16000
    k = 0
    for w in words:
        sp = spans[k:k + len(w["spoken"])]
        k += len(w["spoken"])
        w["t0"] = round(sp[0][0].start * ratio, 3)
        w["t1"] = round(sp[-1][-1].end * ratio, 3)
        w["score"] = round(float(np.mean([s.score for t in sp for s in t])), 3)
        del w["spoken"]
    for w in words:
        flag = "  <-- low" if w["score"] < 0.35 else ""
        print(f'{w["t0"]:7.3f} {w["t1"]:7.3f}  {w["score"]:.2f}  L{w["line"]}  {w["w"]}{flag}')
    (HERE / "vo_words.json").write_text(json.dumps({"take": Path(a.take).name, "dur": dur, "whisper": wh, "words": words}, ensure_ascii=False, indent=1))
    print(f"-> {HERE / 'vo_words.json'}  ({len(words)} words, take {dur:.2f} s)")


if __name__ == "__main__":
    sys.exit(main())
