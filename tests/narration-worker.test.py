import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch
from types import SimpleNamespace

spec = importlib.util.spec_from_file_location("narration_worker", Path(__file__).resolve().parents[1] / "src-tauri/narration/worker.py")
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


class NarrationTextTests(unittest.TestCase):
    def test_keeps_words_punctuation_and_order_across_segments(self):
        text = "水蒸气遇冷会凝结。" * 37 + "这就是今天的结论！"
        parts = worker.split_text(text)
        self.assertGreater(len(parts), 1)
        self.assertEqual("".join(parts), text)
        self.assertTrue(all(len(p) <= 220 for p in parts))

    def test_long_sentence_and_paragraph_boundaries(self):
        text = "科普，" * 170 + "\n下一段。"
        parts = worker.split_text(text)
        self.assertEqual("".join(parts).replace("\n", ""), text.replace("\n", ""))
        self.assertTrue(all(len(p) <= 220 for p in parts))

    def test_rejects_empty_or_oversized_script(self):
        for text in ["  ", "字" * 5001]:
            with self.assertRaises(ValueError):
                worker.split_text(text)

    def test_loudness_reads_json_followed_by_ffmpeg_progress(self):
        log = 'ffmpeg report\n{"input_i":"-23","input_tp":"-7","input_lra":"2","input_thresh":"-33","target_offset":"0.1"}\n[out#0] muxing overhead: unknown\n'
        with patch.object(worker.subprocess, 'run', side_effect=[SimpleNamespace(returncode=0, stderr=log), SimpleNamespace(returncode=0, stderr='')]) as run:
            worker.normalize('ffmpeg', Path('source.wav'), Path('output.wav'))
        self.assertEqual(run.call_count, 2)
        self.assertIn('measured_I=-23', run.call_args.args[0][run.call_args.args[0].index('-af')+1])


if __name__ == "__main__":
    unittest.main()
