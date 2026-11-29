"""Configure existing Shuyin settings only after an explicit dependency installation."""
import json
from pathlib import Path
import sqlite3
import sys
from datetime import datetime, timezone
from contextlib import closing


def configure(root, database):
    root = Path(root).resolve()
    database = Path(database).resolve()
    settings = {
        "engineRoot": str(root / "engine"), "nodePath": str(root / "node/node.exe"),
        "pythonPath": str(root / "video-python/python.exe"), "modelPath": str(root / "whisper"),
    }
    for file in [root / "engine/package.json", Path(settings["nodePath"]), Path(settings["pythonPath"]),
                 root / "whisper/model.bin", root / "voice-python/python.exe", root / "qwen/model.safetensors",
                 root / "qwen/speech_tokenizer/model.safetensors", root / "ffmpeg/ffmpeg.exe", root / "browser/chrome-win64/chrome.exe"]:
        if not file.is_file():
            raise RuntimeError(f"Missing runtime: {file}")
    if not database.is_file():
        return {"configured": False, "reason": "请先安装并启动书引 AI 一次，再关闭软件后运行桌面上的‘书引 AI（完整环境）’。"}
    # mode=rw never creates a new/partial application database.
    with closing(sqlite3.connect(database.as_uri() + "?mode=rw", uri=True, timeout=3)) as connection:
        if not connection.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='app_settings'").fetchone():
            raise RuntimeError("所选文件不是已初始化的书引 AI 数据库。")
        previous = dict(connection.execute("SELECT key,value FROM app_settings WHERE key IN ('video_runtime','local_narration')"))
        voice = json.loads(previous["local_narration"]) if "local_narration" in previous else None
        updates = {"video_runtime": settings}
        if voice:
            voice.update(pythonPath=str(root / "voice-python/python.exe"), modelPath=str(root / "qwen"), ffmpegPath=str(root / "ffmpeg/ffmpeg.exe"))
            updates["local_narration"] = voice
        if all(previous.get(key) and json.loads(previous[key]) == value for key, value in updates.items()):
            return {"configured": True, "changed": False}
        backup = database.parent / "runtime-settings-backups"
        backup.mkdir(exist_ok=True)
        name = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ") + ".json"
        (backup / name).write_text(json.dumps(previous, ensure_ascii=False, indent=2), encoding="utf-8")
        with connection:
            for key, value in updates.items():
                connection.execute("INSERT INTO app_settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", (key, json.dumps(value, ensure_ascii=False)))
    return {"configured": True, "changed": True}


def voice_config(root, profile):
    root, profile = Path(root).resolve(), Path(profile).resolve()
    if profile.suffix != ".safetensors" or not profile.is_file():
        raise ValueError("请选择自己的 safetensors 音色文件。")
    metadata = json.loads(profile.with_suffix(".json").read_text(encoding="utf-8-sig"))
    if metadata.get("model") != "Qwen/Qwen3-TTS-12Hz-0.6B-Base" or not metadata.get("reference_text"):
        raise ValueError("音色说明与 Qwen3-TTS 0.6B 不匹配。")
    target = root / "my-voice-config.json"
    target.write_text(json.dumps({"pythonPath": str(root / "voice-python/python.exe"), "modelPath": str(root / "qwen"),
                                  "ffmpegPath": str(root / "ffmpeg/ffmpeg.exe"), "profilePath": str(profile)}, ensure_ascii=False, indent=2), encoding="utf-8")
    return {"config": str(target)}


if __name__ == "__main__":
    try:
        result = voice_config(sys.argv[2], sys.argv[3]) if sys.argv[1] == "voice" else configure(sys.argv[2], sys.argv[3])
        print(json.dumps(result, ensure_ascii=False))
    except Exception as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
