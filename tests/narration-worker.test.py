import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, patch
from types import SimpleNamespace

spec = importlib.util.spec_from_file_location("narration_worker", Path(__file__).resolve().parents[1] / "src-tauri/narration/worker.py")
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


class NarrationTextTests(unittest.TestCase):
    def speech_fixture(self, seconds=1):
        samples = MagicMock()
        samples.ndim = 1
        samples.size = round(24000 * seconds)
        samples.__len__.return_value = samples.size
        numpy = MagicMock()
        numpy.asarray.return_value = samples
        numpy.isfinite.return_value.all.return_value = True
        numpy.max.return_value = 0.1
        provider = worker.LocalSpeechProvider.__new__(worker.LocalSpeechProvider)
        provider.model = MagicMock()
        provider.model.generate_voice_clone.return_value = ([samples], 24000)
        provider.prompt = []
        return provider, numpy, samples

    def test_voice_clone_uses_the_models_default_text_audio_alignment(self):
        provider, numpy, samples = self.speech_fixture()
        with patch.dict(sys.modules, {'numpy': numpy}):
            self.assertEqual(provider.synthesize('这是正式讲稿。'), (samples, 24000))
        self.assertEqual(provider.model.generate_voice_clone.call_args.kwargs, {
            'text': '这是正式讲稿。', 'language': 'Chinese', 'voice_clone_prompt': [],
            'non_streaming_mode': False, 'max_new_tokens': 2048,
        })

    def test_abnormally_long_audio_is_rejected_without_blaming_the_script_length(self):
        provider, numpy, _ = self.speech_fixture(seconds=160)
        with patch.dict(sys.modules, {'numpy': numpy}):
            with self.assertRaisesRegex(ValueError, '单段音频异常偏长.*讲稿已保留'):
                provider.synthesize('短讲稿。')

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
        for text in ["  ", "字" * 30001]:
            with self.assertRaises(ValueError):
                worker.split_text(text)

    def test_full_30000_character_script_is_kept_in_bounded_segments(self):
        text = ('这是完整讲稿，包含句号、逗号和数字386。' * 2000)[:30000]
        self.assertEqual(len(text), 30000)
        parts = worker.split_text(text)
        self.assertEqual(''.join(parts), text)
        self.assertTrue(all(0 < len(part) <= 220 for part in parts))

    def test_loudness_reads_json_followed_by_ffmpeg_progress(self):
        log = 'ffmpeg report\n{"input_i":"-23","input_tp":"-7","input_lra":"2","input_thresh":"-33","target_offset":"0.1"}\n[out#0] muxing overhead: unknown\n'
        with patch.object(worker.subprocess, 'run', side_effect=[SimpleNamespace(returncode=0, stderr=log), SimpleNamespace(returncode=0, stderr='')]) as run:
            worker.normalize('ffmpeg', Path('source.wav'), Path('output.wav'))
        self.assertEqual(run.call_count, 2)
        self.assertIn('measured_I=-23', run.call_args.args[0][run.call_args.args[0].index('-af')+1])

    def test_segment_failure_identifies_the_segment_and_preserves_the_cause(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source, output, gate = (root / name for name in ['input.json', 'output.json', 'output.ready'])
            source.write_text(json.dumps({'text': '这是正式讲稿。', 'settings': {}}), encoding='utf-8')
            gate.touch()
            provider = MagicMock()
            provider.synthesize.side_effect = ValueError('模型生成的单段音频异常偏长。')
            with patch.object(sys, 'argv', ['worker.py', str(source), str(output), str(gate)]), \
                 patch.object(worker, 'LocalSpeechProvider', return_value=provider), \
                 patch.dict(sys.modules, {'numpy': MagicMock(), 'soundfile': MagicMock()}):
                with self.assertRaisesRegex(RuntimeError, '第 1/1 段（7 字）.*模型生成的单段音频异常偏长'):
                    worker.main()
            self.assertEqual(json.loads(source.read_text(encoding='utf-8'))['text'], '这是正式讲稿。')
            self.assertFalse(output.exists())

    def test_failed_worker_reports_a_structured_error_and_keeps_its_traceback(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source, output, gate = (root / name for name in ['input.json', 'output.json', 'output.ready'])
            source.write_text(json.dumps({'text': '', 'settings': {}}), encoding='utf-8')
            gate.touch()
            result = subprocess.run([sys.executable, '-B', str(spec.origin), str(source), str(output), str(gate)], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b'Traceback', result.stderr)
            self.assertEqual(json.loads(output.read_text(encoding='utf-8')), {'error': '讲稿须为 1—30000 字。'})


if __name__ == "__main__":
    unittest.main()
