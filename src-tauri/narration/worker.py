"""Offline, task-bound speech provider. Run only with host-created input/output paths."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time


def split_text(text, limit=220):
    text = text.strip()
    if not text or len(text) > 30000:
        raise ValueError("讲稿须为 1—30000 字。")
    parts, current = [], ""
    for sentence in re.findall(r"[^。！？!?\n]+[。！？!?\n]*|[。！？!?\n]+", text):
        while len(sentence) > limit:
            if current:
                parts.append(current.strip())
                current = ""
            cut = max(sentence.rfind(mark, 0, limit) for mark in "，,；;、 ")
            cut = cut + 1 if cut >= limit // 2 else limit
            parts.append(sentence[:cut].strip())
            sentence = sentence[cut:]
        if len(current) + len(sentence) > limit:
            parts.append(current.strip())
            current = ""
        current += sentence
    if current.strip():
        parts.append(current.strip())
    return [part for part in parts if part]


def progress(directory, stage, completed, total):
    temp = directory / "progress.tmp"
    temp.write_text(json.dumps({"stage": stage, "completed": completed, "total": total}), encoding="utf-8")
    temp.replace(directory / "progress.json")


class LocalSpeechProvider:
    def __init__(self, settings):
        import torch
        from qwen_tts import Qwen3TTSModel, VoiceClonePromptItem
        from safetensors.torch import load_file
        torch.set_num_threads(6)
        torch.set_num_interop_threads(1)
        torch.manual_seed(20261129)
        self.model = Qwen3TTSModel.from_pretrained(
            settings["modelPath"], device_map="cpu", dtype=torch.float32,
            attn_implementation="sdpa", local_files_only=True,
        )
        path = Path(settings["profilePath"])
        meta = json.loads(path.with_suffix(".json").read_text(encoding="utf-8-sig"))
        if meta.get("model") != "Qwen/Qwen3-TTS-12Hz-0.6B-Base":
            raise ValueError("音色模型不匹配。")
        tensors = load_file(str(path), device="cpu")
        self.prompt = [VoiceClonePromptItem(
            ref_code=tensors["ref_code"], ref_spk_embedding=tensors["ref_spk_embedding"],
            x_vector_only_mode=False, icl_mode=True, ref_text=meta["reference_text"],
        )]

    def synthesize(self, text):
        import numpy as np
        wavs, rate = self.model.generate_voice_clone(
            text=text, language="Chinese", voice_clone_prompt=self.prompt,
            non_streaming_mode=False, max_new_tokens=2048,
        )
        samples = np.asarray(wavs[0], dtype=np.float32)
        if samples.ndim != 1 or not samples.size or not np.isfinite(samples).all():
            raise ValueError("模型未返回有效语音。")
        if len(samples) / rate >= 160:
            raise ValueError("模型生成的单段音频异常偏长，已停止本次配音；讲稿已保留。")
        if np.max(np.abs(samples)) <= 0.0001:
            raise ValueError("本段配音没有可用声音。")
        return samples, rate


def normalize(ffmpeg, source, output):
    base = [ffmpeg, "-hide_banner", "-nostdin", "-i", str(source)]
    options = {"capture_output": True, "text": True, "encoding": "utf-8", "errors": "replace", "timeout": 300}
    if os.name == "nt":
        options["creationflags"] = subprocess.CREATE_NO_WINDOW
    measured = subprocess.run(base + ["-vn", "-af", "loudnorm=I=-18:TP=-1.5:LRA=11:print_format=json", "-f", "null", "-"], **options)
    if measured.returncode:
        raise RuntimeError("音量测量失败：" + measured.stderr[-2000:])
    stats, _ = json.JSONDecoder().raw_decode(measured.stderr[measured.stderr.rfind("{"):])
    import math
    if not all(math.isfinite(float(stats[k])) for k in ["input_i", "input_tp", "input_lra", "input_thresh", "target_offset"]):
        raise ValueError("生成音频没有有效响度。")
    filters = "loudnorm=I=-18:TP=-1.5:LRA=11:linear=true:" + ":".join([
        f"measured_I={stats['input_i']}", f"measured_TP={stats['input_tp']}",
        f"measured_LRA={stats['input_lra']}", f"measured_thresh={stats['input_thresh']}",
        f"offset={stats['target_offset']}",
    ])
    result = subprocess.run(base + ["-n", "-vn", "-af", filters, "-ar", "48000", "-ac", "1", "-c:a", "pcm_s16le", str(output)], **options)
    if result.returncode:
        raise RuntimeError("音量处理失败：" + result.stderr[-2000:])


def main():
    source, output, gate = (Path(value).resolve() for value in sys.argv[1:4])
    deadline = time.monotonic() + 30
    while not gate.exists():
        if time.monotonic() >= deadline:
            raise RuntimeError("等待宿主启动超时。")
        time.sleep(0.02)
    directory = output.parent
    for name, value in {"HF_HUB_OFFLINE":"1", "TRANSFORMERS_OFFLINE":"1", "HF_HUB_DISABLE_TELEMETRY":"1", "DO_NOT_TRACK":"1", "GRADIO_ANALYTICS_ENABLED":"False", "NUMBA_CACHE_DIR":str(directory / "numba-cache")}.items():
        os.environ[name] = value
    request = json.loads(source.read_text(encoding="utf-8-sig"))
    parts = split_text(request["text"])
    progress(directory, "loading", 0, len(parts))
    provider = LocalSpeechProvider(request["settings"])
    import numpy as np
    import soundfile as sf
    raw = directory / "raw.wav"
    with sf.SoundFile(str(raw), "x", samplerate=24000, channels=1, subtype="PCM_16") as stream:
        for index, text in enumerate(parts):
            progress(directory, "generating", index, len(parts))
            try:
                samples, rate = provider.synthesize(text)
            except Exception as error:
                raise RuntimeError(f"第 {index + 1}/{len(parts)} 段（{len(text)} 字）配音失败：{error}") from error
            if rate != stream.samplerate:
                raise ValueError("模型采样率发生变化。")
            if index:
                stream.write(np.zeros(round(rate * 0.24), dtype=np.float32))
            stream.write(samples)
            progress(directory, "generating", index + 1, len(parts))
    progress(directory, "normalizing", len(parts), len(parts))
    audio = directory / "我的声音.wav"
    normalize(request["settings"]["ffmpegPath"], raw, audio)
    metadata = sf.info(str(audio))
    if metadata.samplerate != 48000 or metadata.channels != 1 or metadata.frames <= 0:
        raise ValueError("最终配音格式无效。")
    result = {"durationSeconds": metadata.duration, "sampleRate": metadata.samplerate, "channels": metadata.channels, "segments": len(parts)}
    with output.open("x", encoding="utf-8") as file:
        json.dump(result, file, ensure_ascii=False)
    progress(directory, "completed", len(parts), len(parts))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        try:
            with Path(sys.argv[2]).open("x", encoding="utf-8") as file:
                json.dump({"error": str(error)}, file, ensure_ascii=False)
        except (OSError, IndexError):
            pass  # Keep the original traceback if the error report cannot be written.
        raise
