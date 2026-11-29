import importlib.util
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from contextlib import closing

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("configure", ROOT / "scripts/runtime-setup/configure.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class RuntimeSetupTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name) / "中文 依赖"
        self.database = Path(self.directory.name) / "app.sqlite3"
        for file in ["engine/package.json", "node/node.exe", "video-python/python.exe", "whisper/model.bin",
                     "voice-python/python.exe", "qwen/model.safetensors", "qwen/speech_tokenizer/model.safetensors",
                     "ffmpeg/ffmpeg.exe", "browser/chrome-win64/chrome.exe"]:
            path = self.root / file
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture")

    def initialize(self):
        with closing(sqlite3.connect(self.database)) as connection, connection:
            connection.execute("CREATE TABLE app_settings(key TEXT PRIMARY KEY,value TEXT)")
            connection.execute("CREATE TABLE projects(id TEXT PRIMARY KEY,title TEXT)")
            connection.execute("INSERT INTO projects VALUES('book','保留的书籍')")
            connection.execute("INSERT INTO app_settings VALUES('unrelated','keep')")
            connection.execute("INSERT INTO app_settings VALUES('local_narration',?)", (json.dumps({"profilePath": "D:/私人音色.safetensors", "pythonPath": "old", "ffmpegPath": "old", "modelPath": "old"}),))

    def test_missing_database_is_not_created(self):
        self.assertFalse(module.configure(self.root, self.database)["configured"])
        self.assertFalse(self.database.exists())

    def test_configuration_preserves_voice_and_books_and_is_idempotent(self):
        self.initialize()
        self.assertTrue(module.configure(self.root, self.database)["changed"])
        self.assertFalse(module.configure(self.root, self.database)["changed"])
        with closing(sqlite3.connect(self.database)) as connection:
            saved = dict(connection.execute("SELECT key,value FROM app_settings"))
            self.assertEqual(connection.execute("SELECT title FROM projects").fetchone()[0], "保留的书籍")
        self.assertEqual(saved["unrelated"], "keep")
        self.assertEqual(json.loads(saved["local_narration"])["profilePath"], "D:/私人音色.safetensors")
        self.assertEqual(json.loads(saved["video_runtime"])["engineRoot"], str(self.root / "engine"))
        backups = list((self.database.parent / "runtime-settings-backups").glob("*.json"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(json.loads(json.loads(backups[0].read_text(encoding="utf-8"))["local_narration"])["pythonPath"], "old")

    def test_second_write_failure_rolls_back_first_setting(self):
        self.initialize()
        with closing(sqlite3.connect(self.database)) as connection, connection:
            connection.execute("CREATE TRIGGER reject_voice BEFORE UPDATE ON app_settings WHEN NEW.key='local_narration' BEGIN SELECT RAISE(ABORT,'blocked'); END")
        with self.assertRaises(sqlite3.IntegrityError):
            module.configure(self.root, self.database)
        with closing(sqlite3.connect(self.database)) as connection:
            self.assertIsNone(connection.execute("SELECT value FROM app_settings WHERE key='video_runtime'").fetchone())

    def test_incomplete_environment_does_not_touch_settings(self):
        self.initialize()
        (self.root / "qwen/model.safetensors").unlink()
        with self.assertRaisesRegex(RuntimeError, "Missing runtime"):
            module.configure(self.root, self.database)
        self.assertFalse((self.database.parent / "runtime-settings-backups").exists())

    def test_voice_config_uses_separate_tts_runtime(self):
        profile = Path(self.directory.name) / "voice.safetensors"
        profile.write_bytes(b"private voice")
        profile.with_suffix(".json").write_text(json.dumps({"model": "Qwen/Qwen3-TTS-12Hz-0.6B-Base", "reference_text": "参考声音"}))
        output = module.voice_config(self.root, profile)
        config = json.loads(Path(output["config"]).read_text(encoding="utf-8"))
        self.assertEqual(config["pythonPath"], str(self.root / "voice-python/python.exe"))
        self.assertEqual(config["profilePath"], str(profile))
        self.assertFalse((self.root / "voice.safetensors").exists())


if __name__ == "__main__":
    unittest.main()
