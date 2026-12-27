from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.extract import extract_catalog


class CfgAttrDocTests(unittest.TestCase):
    def test_cfg_attr_fence_literals_protect_example(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                '#[cfg_attr(foo, doc = "```rust,ignore")]\n'
                '#[cfg_attr(bar, doc = "```rust")]\n'
                "/// let value = 1;\n"
                "/// ```\n"
                "pub fn example() {}\n",
                encoding="utf-8",
            )
            rows, report = extract_catalog(root, ("core",))
        # 两行 cfg_attr 各有一条属性文档记录（围栏标记，不可翻译），后面是两行示例代码
        self.assertEqual([row["kind"] for row in rows], ["attr", "attr", "outer", "outer"])
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 2)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)
        self.assertTrue(all(not row["eligible"] for row in rows))

    def scan(self, text: str) -> tuple[list[dict], dict]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(text, encoding="utf-8")
            return extract_catalog(root, ("core",))

    def test_multiline_cfg_attr_openers_protect_the_example(self) -> None:
        rows, report = self.scan(
            "//! # Examples\n"
            "//!\n"
            "#![cfg_attr(all(target_os = \"sgx\"), doc = \"```\")]\n"
            "#![cfg_attr(\n"
            "    not(all(target_os = \"sgx\")),\n"
            "    doc = \"```ignore (needs sgx)\"\n"
            ")]\n"
            "//! use std::ffi::OsString;\n"
            "//!\n"
            "//! let bytes = b\"foo\".to_vec();\n"
            "//! ```\n"
            "//!\n"
            "//! Prose after the example.\n"
        )
        # 多行 cfg_attr 的结尾 `)]` 没有文档文字，也记为不可翻译的上下文行
        self.assertEqual([row["eligible"] for row in rows], [True] + [False] * 9 + [True])
        self.assertEqual([row["kind"] for row in rows[:5]], ["inner", "inner", "attr", "attr", "attr"])
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 2)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)

    def test_attribute_after_unclosed_doc_fence_does_not_hide_later_docs(self) -> None:
        rows, report = self.scan(
            "/// # Examples\n/// ```\n/// let value = 1;\n#[inline]\npub fn example() {}\n/// Documents the next item.\n"
        )
        self.assertEqual([row["eligible"] for row in rows], [True, False, False, True])
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 1)

    def test_macro_wrapped_doc_attribute_inside_example_keeps_fence(self) -> None:
        rows, report = self.scan(
            "/// ```\n"
            "$(#[doc = concat!(\"#![feature(\", stringify!($feature), \")]\")])?\n"
            "/// let value = 1;\n"
            "/// ```\n"
            "/// Prose after the example.\n"
        )
        self.assertEqual([row["eligible"] for row in rows], [False, False, False, False, True])
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)

    def test_paired_cfg_attr_openers_do_not_close_each_other(self) -> None:
        rows, report = self.scan(
            "    /// # Examples\n"
            "    ///\n"
            '#[cfg_attr(not(windows), doc = "```ignore (needs windows)")]\n'
            '#[cfg_attr(windows, doc = "```")]\n'
            "    /// use std::path::Path;\n"
            "    ///\n"
            "    /// ```\n"
            "    /// Prose after the example.\n"
        )
        self.assertEqual([row["eligible"] for row in rows], [True, False, False, False, False, False, False, True])
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 2)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)

    def test_multiline_string_in_attribute_does_not_disturb_later_examples(self) -> None:
        rows, report = self.scan(
            "#[must_use = \"this returns the result, \\\n          without modifying the original\"]\n"
            "/// # Examples\n"
            "/// ```\n"
            "/// let value = 1;\n"
            "// A plain comment inside the example.\n"
            "/// assert_eq!(value, 1);\n"
            "/// ```\n"
            "/// Prose after the example.\n"
        )
        self.assertEqual([row["eligible"] for row in rows], [True, False, False, False, False, True])
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)


if __name__ == "__main__":
    unittest.main()
