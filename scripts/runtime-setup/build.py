"""Build public dependency assets from an isolated, verified runtime directory."""
import hashlib
import json
from pathlib import Path
import sys
import zipfile

VERSION = "2026.11.29.1"
TAG = "runtime-windows-x64-20261129-1"
BASE = f"https://github.com/Darkerhao/shuyin-ai/releases/download/{TAG}/"
SKIP = {"__pycache__", ".cache", ".git"}


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def archive(source, destination, omit=()):
    with zipfile.ZipFile(destination, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zip:
        for path in sorted(source.rglob("*")):
            relative = path.relative_to(source)
            if set(relative.parts) & SKIP or relative.as_posix() in omit:
                continue
            if path.is_symlink():
                raise ValueError(f"Links cannot be packaged: {path}")
            if path.is_file():
                if path.name in {"pyvenv.cfg", ".env"} or path.suffix in {".sqlite3", ".db"}:
                    raise ValueError(f"Unexpected private/non-portable file: {path}")
                zip.write(path, relative.as_posix())
    if destination.stat().st_size >= 2 * 1024 ** 3:
        raise ValueError(f"GitHub asset too large: {destination}")


def build(stage, output):
    output.mkdir(parents=True, exist_ok=True)
    components = []
    specs = [("video-python", "字幕识别 Python 环境"), ("voice-python", "本地配音 Python 环境"),
             ("engine", "Frametell 视频引擎和全部字体"), ("node", "Node.js 24.22.2")]
    for folder, label in specs:
        name = f"{folder}-{VERSION}.zip"
        omit = ("node_modules/ffmpeg-static/ffmpeg.exe",) if folder == "engine" else ()
        archive(stage / folder, output / name, omit)
        components.append({"name": name, "label": label, "kind": "zip", "target": folder, "url": BASE + name, "sha256": digest(output / name)})
    for folder, label, omit in [("whisper", "字幕识别模型配置", ("model.bin",)),
                                ("qwen", "Qwen3-TTS 模型配置", ("model.safetensors", "speech_tokenizer/model.safetensors"))]:
        name = f"{folder}-config-{VERSION}.zip"
        archive(stage / folder, output / name, omit)
        components.append({"name": name, "label": label, "kind": "zip", "target": folder, "url": BASE + name, "sha256": digest(output / name)})
    for target, repo, revision, name in [
        ("whisper/model.bin", "Systran/faster-whisper-small", "536b0662742c02347bc0e980a01041f333bce120", "model.bin"),
        ("qwen/model.safetensors", "Qwen/Qwen3-TTS-12Hz-0.6B-Base", "5d83992436eae1d760afd27aff78a71d676296fc", "model.safetensors"),
        ("qwen/speech_tokenizer/model.safetensors", "Qwen/Qwen3-TTS-12Hz-0.6B-Base", "5d83992436eae1d760afd27aff78a71d676296fc", "speech_tokenizer/model.safetensors")]:
        components.append({"name": target.replace("/", "-"), "label": target, "kind": "file", "target": target,
                           "url": f"https://huggingface.co/{repo}/resolve/{revision}/{name}?download=true", "sha256": digest(stage / target)})
    # These third-party binaries are downloaded directly from the original distributor.
    components.extend(json.loads((stage.parent / "upstream-assets.json").read_text(encoding="utf-8")))
    theme = output / f"themes-{VERSION}.json"
    theme.write_bytes((stage / "themes.json").read_bytes())
    components.append({"name": theme.name, "label": "视频主题清单", "kind": "file", "target": "themes.json", "url": BASE + theme.name, "sha256": digest(theme)})
    result = {"version": VERSION, "platform": "windows-x64", "components": components}
    (Path(__file__).parent / "manifest.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"version": VERSION, "tag": TAG, "assets": [{"name": path.name, "bytes": path.stat().st_size} for path in output.iterdir() if path.is_file()]}))


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
