from __future__ import annotations

import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tools" / "set_html_lang.py"


def load_module() -> "object":
    spec = importlib.util.spec_from_file_location("set_html_lang", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class SetHtmlLangTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()

    def test_changes_only_the_language_of_the_html_tag(self):
        source = b'<!DOCTYPE html><html lang="en" data-theme="light"><head><title>t</title></head><body>\xe4\xb8\xad</body></html>'
        converted = self.module.convert(source)
        self.assertEqual(converted, source.replace(b'<html lang="en"', b'<html lang="zh-CN"', 1))

    def test_keeps_the_doctype(self):
        # rustdoc 的页面以 "<!DOCTYPE html><" 开头，和 <html lang="en"> 恰好一样长。曾经有版本按长度切片，
        # 把 DOCTYPE 吃掉了，浏览器就按怪异模式排版
        converted = self.module.convert(b'<!DOCTYPE html><html lang="en"><head></head><body></body></html>')
        self.assertEqual(converted, b'<!DOCTYPE html><html lang="zh-CN"><head></head><body></body></html>')

    def test_returns_none_when_there_is_nothing_to_change(self):
        self.assertIsNone(self.module.convert(b'<!DOCTYPE html><html lang="zh-CN"><head></head>'))
        self.assertIsNone(self.module.convert(b'<!DOCTYPE html><html><head></head>'))

    def test_english_inside_the_body_is_left_alone(self):
        converted = self.module.convert(b'<!DOCTYPE html><html lang="en"><head></head><body><p lang="en">x</p></body></html>')
        self.assertEqual(converted, b'<!DOCTYPE html><html lang="zh-CN"><head></head><body><p lang="en">x</p></body></html>')

    def test_main_rewrites_english_pages_and_skips_chinese_ones(self):
        with tempfile.TemporaryDirectory() as directory:
            doc_dir = Path(directory)
            root = doc_dir / "index.html"
            root.write_bytes(b'<!DOCTYPE html><html lang="en"><head></head><body></body></html>')
            english = doc_dir / "std" / "index.html"
            english.parent.mkdir()
            english.write_bytes(b'<!DOCTYPE html><html lang="en"><head></head><body></body></html>')
            chinese = doc_dir / "core" / "index.html"
            chinese.parent.mkdir()
            chinese.write_bytes(b'<!DOCTYPE html><html lang="zh-CN"><head></head><body></body></html>')
            special = doc_dir / "404.html"
            special.write_bytes(b"<html><head></head></body></html>")
            before = chinese.stat().st_mtime_ns

            arguments = ["set_html_lang.py", "--doc-dir", directory]
            original_argv, original_stdout = sys.argv, sys.stdout
            sys.argv, sys.stdout = arguments, io.StringIO()
            try:
                self.module.main()
                output = sys.stdout.getvalue()
            finally:
                sys.argv, sys.stdout = original_argv, original_stdout

            self.assertEqual(root.read_bytes(), b'<!DOCTYPE html><html lang="zh-CN"><head></head><body></body></html>')
            self.assertEqual(english.read_bytes(), b'<!DOCTYPE html><html lang="zh-CN"><head></head><body></body></html>')
            self.assertEqual(chinese.read_bytes(), b'<!DOCTYPE html><html lang="zh-CN"><head></head><body></body></html>')
            self.assertEqual(chinese.stat().st_mtime_ns, before)
            self.assertEqual(special.read_bytes(), b"<html><head></head></body></html>")
            self.assertIn("改成 zh-CN 的 2 个", output)
            self.assertIn("本来就是 zh-CN 的 1 个", output)
            self.assertIn("没有改动的 1 个", output)


if __name__ == "__main__":
    unittest.main()
