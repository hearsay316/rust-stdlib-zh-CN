from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.extract import extract_catalog


class FenceTests(unittest.TestCase):
    def test_plain_comment_inside_example_does_not_break_fence(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                "/// ```rust\n"
                "/// let value = 1;\n"
                "// This ordinary comment may appear in a doc example.\n"
                "/// assert_eq!(value, 1);\n"
                "/// ```\n"
                "pub fn example() {}\n",
                encoding="utf-8",
            )
            rows, report = extract_catalog(root, ("core",))
        self.assertEqual(len(rows), 4)
        self.assertEqual(report["warnings"]["unclosed_doc_fences"], 0)
        self.assertTrue(all(not row["eligible"] for row in rows))


if __name__ == "__main__":
    unittest.main()
