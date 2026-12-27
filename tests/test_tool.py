from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.apply import add_heading_anchors, apply_translations
from rustdoc_zh.batch import create_batches
from rustdoc_zh.common import ToolError, read_jsonl, write_jsonl
from rustdoc_zh.extract import extract_catalog, write_catalog
from rustdoc_zh.validate import validate_translations


class TranslationToolTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.source = self.root / "rust"
        self.file = self.source / "library" / "core" / "src" / "lib.rs"
        self.file.parent.mkdir(parents=True)
        self.file.write_text(
            'const EXAMPLE: &str = r##"\n'
            '/// 这不是 Rust 文档，不能提取。\n'
            '"##;\n'
            '/// Returns `None` if the value is empty.\n'
            '/// # Example\n'
            '/// ```rust\n'
            '/// let value = None;\n'
            '/// ```\n'
            'pub fn example() {}\n',
            encoding="utf-8",
            newline="",
        )

    def tearDown(self) -> None:
        self.temp.cleanup()

    def _extract(self):
        rows, report = extract_catalog(self.source, ("core",))
        return rows, report

    def test_extract_ignores_raw_string_and_protects_fenced_code(self) -> None:
        rows, report = self._extract()
        self.assertEqual(report["files_scanned"], 1)
        self.assertEqual(report["doc_lines"], 5)
        self.assertEqual(report["translatable_lines"], 2)
        self.assertEqual(report["protected_lines"], 3)
        self.assertNotIn("这不是 Rust 文档", "\n".join(row["source"] for row in rows))
        self.assertTrue(rows[0]["eligible"])
        self.assertFalse(rows[2]["eligible"])
        self.assertEqual(rows[0]["line"], 4)

    def test_pack_contains_glm_max_and_context(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        output = self.root / "batches"
        paths = create_batches(catalog, output, max_chars=1000, context_lines=2)
        self.assertEqual(len(paths), 1)
        payload = json.loads(paths[0].read_text(encoding="utf-8"))
        self.assertEqual(payload["model"], "zai-api/GLM-5.4")
        self.assertEqual(payload["reasoning_effort"], "max")
        self.assertEqual(len(payload["items"]), 2)
        self.assertEqual(payload["items"][1]["context_before"], ["/// Returns `None` if the value is empty."])
        self.assertEqual(payload["items"][1]["context_after"], ["/// ```rust"])

    def test_validate_preserves_prefix_and_inline_code(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        results = self.root / "results.jsonl"
        eligible = [row for row in rows if row["eligible"]]
        translations = [
            {"id": eligible[0]["id"], "translation": "/// 如果值为空，则返回 `None`。"},
            {"id": eligible[1]["id"], "translation": "/// # 示例"},
        ]
        write_jsonl(results, translations)
        accepted, summary = validate_translations(catalog, results)
        self.assertEqual(len(accepted), 2)
        self.assertEqual(summary[1], "已提供译文：2")

    def test_validate_rejects_changed_code_span(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        result = self.root / "bad.jsonl"
        eligible = [row for row in rows if row["eligible"]]
        write_jsonl(
            result,
            [
                {"id": eligible[0]["id"], "translation": "/// 如果值为空，则返回 `Some`。"},
                {"id": eligible[1]["id"], "translation": "/// # 示例"},
            ],
        )
        with self.assertRaisesRegex(ToolError, "行内代码"):
            validate_translations(catalog, result)

    def test_apply_writes_overlay_and_does_not_modify_source(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        eligible = [row for row in rows if row["eligible"]]
        results = self.root / "results.jsonl"
        write_jsonl(
            results,
            [
                {"id": eligible[0]["id"], "translation": "/// 如果值为空，则返回 `None`。"},
                {"id": eligible[1]["id"], "translation": "/// # 示例"},
            ],
        )
        original = self.file.read_bytes()
        output = self.root / "overlay"
        files, lines = apply_translations(self.source, catalog, results, output)
        self.assertEqual((files, lines), (1, 2))
        self.assertEqual(self.file.read_bytes(), original)
        translated = output / "library" / "core" / "src" / "lib.rs"
        content = translated.read_text(encoding="utf-8")
        self.assertIn("/// 如果值为空，则返回 `None`。", content)
        self.assertIn("/// let value = None;", content)
        self.assertEqual(len(content.splitlines()), len(original.decode("utf-8").splitlines()))

    def test_apply_rejects_stale_source_line(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        eligible = [row for row in rows if row["eligible"]]
        results = self.root / "results.jsonl"
        write_jsonl(
            results,
            [
                {"id": eligible[0]["id"], "translation": "/// 如果值为空，则返回 `None`。"},
                {"id": eligible[1]["id"], "translation": "/// # 示例"},
            ],
        )
        self.file.write_text(self.file.read_text(encoding="utf-8").replace("Returns", "Returns a"), encoding="utf-8")
        with self.assertRaisesRegex(ToolError, "源码和清单不一致"):
            apply_translations(self.source, catalog, results, self.root / "overlay")

    def test_apply_adds_english_anchors_to_translated_headings(self) -> None:
        rows, _ = self._extract()
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, rows)
        eligible = [row for row in rows if row["eligible"]]
        results = self.root / "results.jsonl"
        write_jsonl(
            results,
            [
                {"id": eligible[0]["id"], "translation": "/// 如果值为空，则返回 `None`。"},
                {"id": eligible[1]["id"], "translation": "/// # 示例"},
            ],
        )
        output = self.root / "overlay"
        apply_translations(self.source, catalog, results, output)
        content = (output / "library" / "core" / "src" / "lib.rs").read_text(encoding="utf-8")
        self.assertIn('/// # <a id="example"></a>示例\n', content)

    def test_heading_anchor_ids_follow_rustdoc_rules(self) -> None:
        lines = [
            "/// # Safety\n",
            "/// ```text\n",
            "/// # Examples\n",
            "/// ```\n",
            "/// # 示例\n",
            "///\n",
            "/// # 示例\n",
            "///\n",
            "/// # 布局\n",
            "///\n",
            "/// # 宽度和对齐\n",
            "fn f() {}\n",
            "/// # 安全要求\n",
            "///\n",
            "/// # 安全要求\n",
        ]
        translated = {
            4: "/// # Examples\n",
            6: "/// # Examples\n",
            8: "/// # Layout\n",
            10: "/// # Fill/Alignment (宽和对齐)\n",
            12: "/// # Safety\n",
            14: "/// # Safety\n",
        }
        added = add_heading_anchors(lines, translated)
        # 第 0 行仍是英文；围栏里的不是标题；其余 6 个改了文字的标题都要补锚点
        self.assertEqual(added, 6)
        self.assertEqual(lines[0], "/// # Safety\n")
        self.assertEqual(lines[2], "/// # Examples\n")
        self.assertEqual(lines[4], '/// # <a id="examples"></a>示例\n')
        self.assertEqual(lines[6], '/// # <a id="examples-1"></a>示例\n')
        # layout 和 rustdoc 自己的页面元素重名，第一次出现就是 layout-1；括号直接去掉，空格变成 -
        self.assertEqual(lines[8], '/// # <a id="layout-1"></a>布局\n')
        self.assertEqual(lines[10], '/// # <a id="fillalignment-宽和对齐"></a>宽度和对齐\n')
        # fn 行之后是新的文档块，id 从头数
        self.assertEqual(lines[12], '/// # <a id="safety"></a>安全要求\n')
        self.assertEqual(lines[14], '/// # <a id="safety-1"></a>安全要求\n')

    def test_heading_anchors_follow_doc_attributes(self) -> None:
        # cfg_attr 里的围栏也算数；属性行不会把文档块截断；原文不是标题的行不补锚点
        lines = [
            "/// # 示例\n",
            "///\n",
            '    #[cfg_attr(not(target_has_atomic = "8"), doc = "```ignore")]\n',
            '    #[cfg_attr(target_has_atomic = "8", doc = "```")]\n',
            "/// let x = 1;\n",
            "/// ```\n",
            "///\n",
            "/// # 示例\n",
            "///\n",
            "/// # 示例：\n",
            "    #[inline]\n",
            "    pub fn f() {}\n",
        ]
        translated = {0: "/// # Examples\n", 7: "/// # Examples\n", 8: "///\n", 9: "/// Examples:\n"}
        added = add_heading_anchors(lines, translated)
        self.assertEqual(added, 2)
        self.assertEqual(lines[0], '/// # <a id="examples"></a>示例\n')
        self.assertEqual(lines[7], '/// # <a id="examples-1"></a>示例\n')
        self.assertEqual(lines[9], "/// # 示例：\n")


if __name__ == "__main__":
    unittest.main()
