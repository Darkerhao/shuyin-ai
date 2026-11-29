import sys
from pathlib import Path

root = Path(sys.argv[2])
if sys.argv[1] == "whisper":
    from faster_whisper import WhisperModel
    import av
    assert av.__version__ == "16.1.0"
    WhisperModel(str(root / "whisper"), device="cpu", compute_type="int8", cpu_threads=1, local_files_only=True)
    print("Whisper offline: OK")
else:
    import torch
    from qwen_tts import Qwen3TTSModel
    torch.set_num_threads(2)
    Qwen3TTSModel.from_pretrained(str(root / "qwen"), device_map="cpu", dtype=torch.float32, attn_implementation="sdpa", local_files_only=True)
    print("Qwen offline: OK")
