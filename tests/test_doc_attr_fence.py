from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.extract import extract_catalog


class DocAttributeFenceTests(unittest.TestCase):
    def test_doc_attribute_inside_example_keeps_fence_state(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                "/// ```rust\n"
                '#[doc = concat!("assert_eq!(", stringify!($value), ");")]\n'
                "/// ```\n"
                "pub fn example() {}\n",
                encoding="utf-8",
            )
            rows, report = extract_catalog(root, ("core",))
        # 示例里的 #[doc = concat!(…)] 也有一条属性文档记录，因为在围栏里所以不可翻译
        self.assertEqual(len(rows), 3)
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 1)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)
        self.assertFalse(any(row["eligible"] for row in rows))

    def test_multiline_doc_concat_inside_example_keeps_fence_state(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                "/// ```\n"
                "/// assert_eq!(1, 1);\n"
                '#[doc = concat!("assert_eq!(",\n'
                '    stringify!($t), ", 2);")]\n'
                "/// ```\n"
                "/// Prose between examples.\n"
                "/// ```\n"
                "/// let value = 1;\n"
                "/// ```\n",
                encoding="utf-8",
            )
            rows, report = extract_catalog(root, ("core",))
        self.assertEqual([row["eligible"] for row in rows], [False, False, False, False, False, True, False, False, False])
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 1)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)


if __name__ == "__main__":
    unittest.main()
