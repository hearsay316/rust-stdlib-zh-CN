from __future__ import annotations

import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tools" / "publish_pages.py"

# 首页的正文：一条 crate 清单
GOOD_SECTION = (
    b'<section id="main-content" class="content" tabindex="-1"><div class="main-heading">'
    b"<h1>List of all crates</h1><rustdoc-toolbar></rustdoc-toolbar></div>"
    b'<ul class="all-items"><li><a href="alloc/index.html">alloc</a></li>'
    b'<li><a href="core/index.html">core</a></li><li><a href="std/index.html">std</a></li></ul></section>'
)
# 重新构建前没删旧的 index.html 时，rustdoc 把清单写成了这样
GARBLED_SECTION = (
    b'<section id="main-content" class="content" tabindex="-1"><div class="main-heading">'
    b"<h1>List of all crates</h1><rustdoc-toolbar></rustdoc-toolbar></div>"
    b'<ul class="all-item<li><a href="alloc/index.html">alloc</a></li><li><a href="core/index.html">core</a></li>'
    b'<li><a href="std/index.html">std</a></li>li><li><a href="core/index.html">core</a></li></ul></section>'
)


def load_module() -> "object":
    spec = importlib.util.spec_from_file_location("publish_pages", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def page(section: bytes, lang: str = "zh-CN") -> bytes:
    return f'<!DOCTYPE html><html lang="{lang}"><head></head><body>'.encode("utf-8") + section + b"</body></html>"


class PublishPagesChecksTests(unittest.TestCase):
    """发布前的三道检查都在调用 git 之前进行：页面语言还得是 en、文件开头的 DOCTYPE 丢了、首页的 crate 清单被写乱，都拒绝发布。"""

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
        message = self.run_main(page(GOOD_SECTION, lang="en"))
        self.assertIn("set_html_lang.py", message)

    def test_refuses_pages_whose_doctype_is_gone(self):
        # 旧版 set_html_lang.py 把开头的 <!DOCTYPE html> 吃掉之后的文件就是这个样子
        message = self.run_main(b'<html lang="zh-CN">html lang="en"><head></head><body></body></html>')
        self.assertIn("<!DOCTYPE html>", message)

    def test_refuses_a_garbled_crate_list(self):
        message = self.run_main(page(GARBLED_SECTION))
        self.assertIn("crate 清单", message)
        self.assertIn("index.html", message)

    def test_refuses_duplicated_crates(self):
        section = GOOD_SECTION.replace(
            b'<li><a href="std/index.html">std</a></li>',
            b'<li><a href="std/index.html">std</a></li><li><a href="alloc/index.html">alloc</a></li>',
        )
        message = self.run_main(page(section))
        self.assertIn("重复", message)

    def test_accepts_a_clean_crate_list(self):
        self.assertIsNone(self.module.check_crate_list(page(GOOD_SECTION)))


if __name__ == "__main__":
    unittest.main()
