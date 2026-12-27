from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.apply import apply_translations
from rustdoc_zh.api_translate import restore_batch_labels
from rustdoc_zh.common import read_jsonl, split_comment, write_jsonl
from rustdoc_zh.extract import extract_catalog
from rustdoc_zh.validate import validate_translation_rows

EXAMPLE = """/// Creates a map.
///
/// ```rust
/// # use std::collections::HashMap;
/// // Build a map from names to `Vec<u8>` values.
/// // It can hold `size_of::<T>()` bytes.
/// let mut map = HashMap::new(); // start empty
/// let s = "http://example.com"; // the // here is inside a string
/// map.insert("a", vec![1]); // see [the guide][guide] for details
/// /* // not a comment
/// */
/// let text = r#"
/// // not a comment either
/// "#;
/// # // hidden comment
/// // hide
/// //~ ERROR mismatched types
/// /// Documents the helper.
/// /* block comments are left alone */
/// ```
///
/// ```text
/// // not a Rust comment
/// ```
///
/// ```rust
/// // let y: &i32 = x.as_ref();
/// // assert_eq!(a, b);
/// // println!("{}", map["poneyland"]);
/// //   ready
/// // SAFETY: data_ptr and len are valid for reads
/// ```
pub fn example() {}
"""

# 每一行示例注释对应的合格译文（行号 -> 译文）
TRANSLATIONS = {
    5: "/// // 用名字到 `Vec<u8>` 值的对应关系建一个映射表。",
    6: "/// // 它能装下 `size_of::<T>()` 个字节。",
    7: "/// let mut map = HashMap::new(); // 开始时是空的",
    8: '/// let s = "http://example.com"; // 字符串里的 // 不是注释',
    9: '/// map.insert("a", vec![1]); // 见[指南][指南]了解更多',
    18: "/// /// 给辅助函数写文档。",
    31: "/// // SAFETY: data_ptr 和 len 都可以有效读取",
}
PROSE_TRANSLATIONS = {1: "/// 创建一个映射表。"}


class ExampleCommentTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.source = self.root / "rust"
        self.file = self.source / "library" / "core" / "src" / "lib.rs"
        self.file.parent.mkdir(parents=True)
        self.file.write_text(EXAMPLE, encoding="utf-8", newline="")
        self.rows, self.report = extract_catalog(self.source, ("core",))
        self.by_id = {row["id"]: row for row in self.rows}
        self.by_line = {row["line"]: row for row in self.rows}

    def tearDown(self) -> None:
        self.temp.cleanup()

    def _row(self, number: int) -> dict:
        return self.by_line[number]

    def test_extract_marks_translatable_comments(self) -> None:
        expected = {
            5: True,  # // Build a map …
            6: True,  # // It can hold …
            7: True,  # 代码后面的 // 注释
            8: True,  # 同一行字符串里的 // 不算注释
            9: True,  # // first entry
            10: False,  # 块注释里的 //
            11: False,  # */
            12: False,  # 原始字符串开头
            13: False,  # 原始字符串里的 //
            14: False,  # "#;
            15: False,  # 隐藏行
            16: False,  # // hide
            17: False,  # //~ ERROR
            18: True,  # /// Documents the helper.
            19: False,  # /* … */
            23: False,  # text 代码块
            27: False,  # 注释掉的代码
            28: False,
            29: False,
            30: False,  # 程序输出
            31: True,  # // SAFETY: …
        }
        for number, eligible in expected.items():
            with self.subTest(line=number, source=self._row(number)["source"]):
                self.assertEqual(self._row(number)["eligible"], eligible)
                self.assertEqual(bool(self._row(number).get("comment")), eligible)
        self.assertEqual(self.report["example_comment_lines"], sum(1 for value in expected.values() if value))
        # 代码块外面的正文照旧
        self.assertTrue(self._row(1)["eligible"])
        self.assertNotIn("comment", self._row(1))

    def test_split_comment(self) -> None:
        self.assertEqual(
            split_comment("    // note"), {"code": "    ", "marker": "//", "sep": " ", "prefix": "    // ", "text": "note"}
        )
        self.assertEqual(split_comment("let x = 1; //note")["prefix"], "let x = 1; //")
        self.assertEqual(split_comment('let s = b"http://x"; // real')["text"], "real")
        self.assertEqual(split_comment("let c = '/'; // slash")["text"], "slash")
        self.assertEqual(split_comment("/// Docs")["marker"], "///")
        self.assertIsNone(split_comment("let x = 1;"))

    def test_validate_only_comment_text_may_change(self) -> None:
        def check(translation: str, number: int = 7) -> list[str]:
            _, errors = validate_translation_rows(self.by_id, [{"id": self._row(number)["id"], "translation": translation}])
            return errors

        self.assertEqual(check("/// let mut map = HashMap::new(); // 开始时是空的"), [])
        self.assertEqual(check("/// let mut map = HashMap::new(); // start empty"), [])  # 短注释原样保留也不算错
        # 注释符号、它前面的代码、缩进都必须原样保留
        self.assertTrue(any("示例注释" in error for error in check("/// let mut map = HashMap::new() // 开始时是空的")))
        self.assertTrue(any("示例注释" in error for error in check("/// let mut map = HashMap::new(); //  开始时是空的")))
        self.assertTrue(any("示例注释" in error for error in check("/// let mut map = BTreeMap::new(); // 开始时是空的")))
        # 连示例外面的 /// 都丢了，按“注释形式”报错
        self.assertTrue(any("注释形式" in error for error in check("let mut map = HashMap::new(); // 开始时是空的")))
        self.assertTrue(
            any("示例注释" in error for error in check('/// let s = "http://example.org"; // 字符串里的 // 不是注释', 8))
        )
        # 注释里的代码、带下划线或 :: 的名字不许动
        self.assertTrue(any("注释里的代码" in error for error in check("/// // 它能装下 `size_of::<u8>()` 个字节", 6)))
        self.assertTrue(any("注释里的代码" in error for error in check("/// // 它能装下 size_of::(T) 个字节", 6)))
        self.assertTrue(any("注释里的代码" in error for error in check("/// // SAFETY: data_ptr2 和 len 都可以有效读取", 31)))
        # 整句没翻译要报错；空译文、多行译文也要报错
        self.assertTrue(any("疑似没有翻译" in error for error in check("/// // SAFETY: data_ptr and len are valid for reads", 31)))
        # 把注释文字删空、写成两行，都要报错
        self.assertTrue(check("/// let mut map = HashMap::new(); //"))
        self.assertTrue(check("/// // 第一行\n/// // 第二行"))
        # 注释里的方括号不是链接，可以跟着翻译
        self.assertEqual(check('/// map.insert("a", vec![1]); // 见[指南][指南]了解更多', 9), [])
        self.assertEqual(check("/// // Build a [map] from names to `Vec<u8>` values.", 5), [])

    def test_doc_comment_shown_inside_example_keeps_marker(self) -> None:
        row = self._row(18)
        supplied, errors = validate_translation_rows(self.by_id, [{"id": row["id"], "translation": "/// /// 给辅助函数写文档。"}])
        self.assertEqual(errors, [])
        self.assertEqual(list(supplied), [row["id"]])
        _, errors = validate_translation_rows(self.by_id, [{"id": row["id"], "translation": "/// // 给辅助函数写文档。"}])
        self.assertTrue(any("示例注释" in error for error in errors))

    def test_apply_replaces_only_translated_comments(self) -> None:
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, self.rows)
        translations = self.root / "translations.jsonl"
        write_jsonl(translations, [{"id": self._row(number)["id"], "translation": text} for number, text in TRANSLATIONS.items()])
        output = self.root / "out"
        files, lines = apply_translations(self.source, catalog, translations, output, allow_missing=True)
        self.assertEqual((files, lines), (1, len(TRANSLATIONS)))
        result = (output / "library/core/src/lib.rs").read_text(encoding="utf-8").splitlines()
        original = EXAMPLE.splitlines()
        for number, text in TRANSLATIONS.items():
            self.assertEqual(result[number - 1], text)
        for number in (1, 4, 13, 15, 16, 18 - 1, 27, 30, 33):
            self.assertEqual(result[number - 1], original[number - 1])
        self.assertEqual(len(result), len(original))

    def test_label_repair_ignores_comment_rows(self) -> None:
        catalog = self.root / "catalog.jsonl"
        write_jsonl(catalog, self.rows)
        rows = [self._row(number) for number in sorted(TRANSLATIONS)]
        rows.append(self._row(1))
        batch_dir = self.root / "batches"
        output_dir = self.root / "results"
        batch_dir.mkdir()
        output_dir.mkdir()
        payload = {
            "schema_version": 1,
            "batch_id": "0001",
            "model": "test",
            "reasoning_effort": "max",
            "output_format": "test",
            "items": [
                {"id": row["id"], "file": row["file"], "line": row["line"], "source": row["source"], "context_before": [], "context_after": []}
                for row in rows
            ],
        }
        (batch_dir / "batch-0001.json").write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
        # 注释里的 [文字][标签] 不是链接：不该被改回英文标签，也不该报“引用了没有定义的标签”
        merged = {**TRANSLATIONS, **PROSE_TRANSLATIONS}
        write_jsonl(output_dir / "batch-0001.jsonl", [{"id": row["id"], "translation": merged[row["line"]]} for row in rows])
        written, changed, unresolved = restore_batch_labels(batch_dir, output_dir, catalog, 1, 1)
        self.assertEqual((written, changed, unresolved), (0, 0, []))
        stored = {row["id"]: row["translation"] for row in read_jsonl(output_dir / "batch-0001.jsonl")}
        self.assertEqual(stored[self._row(9)["id"]], '/// map.insert("a", vec![1]); // 见[指南][指南]了解更多')

    def test_commented_out_code_and_continuation_lines(self) -> None:
        example = """/// ```
/// // ptr1.offset_from_unsigned(ptr2)
/// // unsafe impl CloneFromCell for Bad<'_> {}
/// // panic::set_hook(Box::new(move |info| {
/// // let y: &dyn Bar
/// // [Ok("COW"), Err("No Cs")]
/// // Attempting to invoke `func()` again will throw a `use of moved
/// // value` error for `func`.
/// // let x = 1; // or
/// // assert_matches!(a, None); // panics
/// // UB
/// // <-- PANICS
/// // use .extension() instead
/// // stdout must be configured with `Stdio::piped` in order to use
/// // `echo_child.stdout`
/// // `a` is incremented once because the closure is evaluated lazily by
/// // `then`.
/// // However, `balance[Side::Left]` is sugar for
/// // `*balance.index_mut(Side::Left)`, since we are writing
/// // `balance[Side::Left]`.
/// assert!(b1 == b2); // <-- PANICS
/// // These two characters are visually and semantically identical;
/// // `tmp` has been moved (`write` takes ownership of its second argument),
/// // impl mentions T more than once, creating an implied lifetime dependence
/// // Hello {arg 0 ("x")} is {arg 1 (0.01) with precision specified inline (5)}
/// // unsafe { UnsafeCell::get(&*m.as_ptr()).write(5); }
/// ```
pub fn example() {}
"""
        self.file.write_text(example, encoding="utf-8", newline="")
        rows, report = extract_catalog(self.source, ("core",))
        eligible = {row["line"] for row in rows if row["kind"] == "outer" and row["eligible"]}
        self.assertEqual(
            eligible,
            {
                9,  # 注释掉的代码后面的标注 // or
                10,  # // panics
                11,  # 短标注 UB
                12,  # 带箭头的 <-- PANICS
                13,  # use .extension() instead
                14,
                16,
                17,  # 上一行没写完的续行 `then`.
                18,
                19,
                20,  # 续行，以句号结尾
                21,  # 代码后面的 <-- PANICS
                22,  # 以分号结尾的说明
                23,  # 以 ), 结尾的说明
                24,  # 以 impl 开头的说明
                25,  # 说明输出格式的记号，以 } 结尾
            },
        )
        # 2–8 是注释掉的代码、列出来的输出、反引号跨了行的注释；15 的续行只有一个代码片段，没什么可翻；
        # 26 是注释掉的代码，哪怕上一行的句子没写完也不算续行
        self.assertEqual(report["example_comment_lines"], 16)


if __name__ == "__main__":
    unittest.main()
