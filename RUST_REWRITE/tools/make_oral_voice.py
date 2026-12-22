"""Records the French oral practice (crates/zenko-desktop/data/oral/french.txt) into data/oral/voice.bin.

The voice is Supertonic 3 (model: OpenRAIL-M, code: MIT), run offline through sherpa-onnx. It isn't part of the app:
only the finished recordings are. Needs `pip install sherpa-onnx numpy`, ffmpeg, and a folder with the model's files
(duration_predictor.onnx, text_encoder.onnx, vector_estimator.onnx, vocoder.onnx, tts.json, unicode_indexer.bin,
voice.bin).

  python3 tools/make_oral_voice.py <model folder> <work folder>        unchanged lines are reused from the work folder

voice.bin: b"ZOV1", u16 count, then per clip: u8 id length, id, u32 milliseconds, u32 byte length, Ogg Vorbis bytes.
Ids: `say:<id>` the examiner's lines, `q:<id>` a question, `m:<id>` its model answer, `p:<scene>` a presentation.
"""
import hashlib, os, re, struct, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, "..", "crates", "zenko-desktop", "data", "oral")
EXAMINER, STUDENT = 0, 7
RATE = 22050
# lines that came out slurred at the normal speed: (what the voice reads, None for the text itself, speed)
RETAKE = {
    "q:in5": ("Quelle musique écoute-tu ?", 0.8),
    "q:in8": ("Comment seront les villes dans vingt ans ?", 0.8),
    "q:marche3": ("Qu'as tu acheté récemment ?", 0.88),
    "m:velo3": (None, 0.88),
}


def lines():
    """(clip id, text, who) for everything spoken, in file order"""
    scene = q = None
    for raw in open(os.path.join(DATA, "french.txt"), encoding="utf-8"):
        t = raw.strip()
        if t.startswith("@say "):
            i, fr, _ = [x.strip() for x in t[5:].split("|")]
            yield "say:" + i, fr, EXAMINER
        elif t.startswith("@scene "):
            scene, q = t[7:].split("|")[0].strip(), None
        elif t.startswith("@theme "):
            scene = q = None
        elif t.startswith("? "):
            q, _, fr, _ = [x.strip() for x in t[2:].split("|")]
            yield "q:" + q, fr, EXAMINER
        elif t.startswith("= "):
            yield ("m:" + q if q else "p:" + scene), t[2:], STUDENT


def spoken(s):
    """allé(e) is read as allé"""
    return re.sub(r"\((?:e|s|es)\)", "", s)


def main(model, work):
    import numpy as np
    import sherpa_onnx as so
    os.makedirs(work, exist_ok=True)
    c = so.OfflineTtsConfig()
    m, j = c.model.supertonic, lambda n: os.path.join(model, n)
    m.duration_predictor, m.text_encoder = j("duration_predictor.onnx"), j("text_encoder.onnx")
    m.vector_estimator, m.vocoder = j("vector_estimator.onnx"), j("vocoder.onnx")
    m.tts_json, m.unicode_indexer, m.voice_style = j("tts.json"), j("unicode_indexer.bin"), j("voice.bin")
    c.model.num_threads = os.cpu_count() or 2
    tts = so.OfflineTts(c)
    out = []
    for cid, text, who in lines():
        text = spoken(text)
        speed = 0.92
        if cid in RETAKE:
            text, speed = RETAKE[cid][0] or text, RETAKE[cid][1]
        key = hashlib.sha1((f"{who}|{text}" + (f"|{speed}" if cid in RETAKE else "")).encode()).hexdigest()[:16]
        ogg = os.path.join(work, key + ".ogg")
        if not os.path.exists(ogg):
            parts, sr = [], tts.sample_rate
            for s in re.split(r"(?<=[.!?])\s+", text):  # sentence by sentence, with a breath between
                g = so.GenerationConfig()
                g.sid, g.speed, g.num_steps, g.extra = who, speed, 10, {"lang": "fr"}
                a = np.array(tts.generate(s, g).samples, dtype=np.float32)
                on = np.flatnonzero(np.abs(a) > 0.01)
                a = a[max(0, on[0] - sr // 20):on[-1] + sr // 12] if len(on) else a
                parts += [a, np.zeros(int(sr * 0.42), dtype=np.float32)]
            a = np.concatenate(parts[:-1])
            a = a * (0.8 / max(1e-6, float(np.abs(a).max())))
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "f32le", "-ar", str(sr), "-ac", "1", "-i", "-",
                            "-ar", str(RATE), "-c:a", "libvorbis", "-q:a", "1", "-map_metadata", "-1", ogg],
                           input=a.tobytes(), check=True)
        ms = float(subprocess.check_output(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of",
                                            "csv=p=0", ogg]).strip()) * 1000
        out.append((cid, int(ms), open(ogg, "rb").read()))
        print(cid, int(ms), flush=True)
    with open(os.path.join(DATA, "voice.bin"), "wb") as f:
        f.write(b"ZOV1" + struct.pack("<H", len(out)))
        for cid, ms, b in out:
            f.write(bytes([len(cid)]) + cid.encode() + struct.pack("<II", ms, len(b)) + b)
    print(len(out), "clips,", sum(x[1] for x in out) // 1000, "seconds,", sum(len(x[2]) for x in out) // 1024, "KB")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
