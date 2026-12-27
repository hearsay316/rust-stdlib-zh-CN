from __future__ import annotations

import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tools" / "publish_pages.py"


def load_module() -> "object":
    spec = importlib.util.spec_from_file_location("publish_pages", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class PublishPagesChecksTests(unittest.TestCase):
    """发布前的两道检查都在调用 git 之前进行：页面语言还得是 en、或者文件开头的 DOCTYPE 丢了，都拒绝发布。"""

    def setUp(self):
        self.module = load_module()

    def run_main(self, index: bytes) -> str:
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / "index.html").write_bytes(index)
            arguments = ["publish_pages.py", "--doc-dir", directory, "--version", "0.0.0"]
            original_argv, original_stdout = sys.argv, sys.stdout
            sys.argv, sys.stdout = arguments, io.StringIO()
            try:
                with self.assertRaises(SystemExit) as raised:
                    self.module.main()
                return str(raised.exception)
            finally:
                sys.argv, sys.stdout = original_argv, original_stdout

    def test_refuses_pages_still_in_english(self):
        message = self.run_main(b'<!DOCTYPE html><html lang="en"><head></head><body></body></html>')
        self.assertIn("set_html_lang.py", message)

    def test_refuses_pages_whose_doctype_is_gone(self):
        # 旧版 set_html_lang.py 把开头的 <!DOCTYPE html> 吃掉之后的文件就是这个样子
        message = self.run_main(b'<html lang="zh-CN">html lang="en"><head></head><body></body></html>')
        self.assertIn("<!DOCTYPE html>", message)


if __name__ == "__main__":
    unittest.main()
