from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.common import ToolError, safe_relative_path
from rustdoc_zh.extract import extract_catalog


class SafetyAndCoverageTests(unittest.TestCase):
    def test_rejects_unsafe_catalog_paths(self) -> None:
        for value in ("../outside.rs", "C:/outside.rs", r"..\outside.rs", r"library\std.rs"):
            with self.subTest(value=value):
                with self.assertRaises(ToolError):
                    safe_relative_path(value)

    def test_reports_unsupported_doc_forms(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "library" / "core" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(
                "/** Block docs are reported. */\n"
                "#[doc = \"attribute docs are reported\"]\n"
                "/// Supported line docs.\n"
                "pub struct Example;\n",
                encoding="utf-8",
            )
            rows, report = extract_catalog(root, ("core",))
        # 行文档注释一条，属性文档一条（现在属性文档也被提取了）
        self.assertEqual([row["kind"] for row in rows], ["attr", "outer"])
        self.assertTrue(rows[0]["eligible"])
        self.assertEqual(report["warnings"]["unsupported_block_doc_starts"], 1)
        self.assertEqual(report["warnings"]["doc_attribute_lines"], 1)


if __name__ == "__main__":
    unittest.main()
