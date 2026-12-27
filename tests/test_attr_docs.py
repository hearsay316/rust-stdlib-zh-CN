from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.apply import _item_keyword, _module_has_section, add_heading_anchors, apply_translations
from rustdoc_zh.attrdoc import AttributeDocLexer, line_literals, unescape_string
from rustdoc_zh.batch import create_batches
from rustdoc_zh.common import ToolError, read_jsonl, write_jsonl
from rustdoc_zh.extract import extract_catalog
from rustdoc_zh.validate import validate_translation_rows

LIB = (
    "//! Module docs.\n"
    "/// # Safety\n"
    "/// Be careful.\n"
    '#[doc = "This trait is implemented for tuples up to twelve items long."]\n'
    '#[doc = concat!("Converts from [`", stringify!($small), "`] to [`", stringify!($large), "`] losslessly.")]\n'
    '#[cfg_attr(feature = "nightly", doc = "```rust")]\n'
    '#[doc = "assert_eq!(1, 1);"]\n'
    '#[doc = "```"]\n'
    '#[doc(alias = "tuples")]\n'
    '#[doc = include_str!("docs/note.md")]\n'
    "pub trait Tuple {}\n"
)
NOTE = "# Note\n\nUse `Tuple` carefully.\n\n```\nlet x = 1;\n```\n"


class AttributeDocLexerTests(unittest.TestCase):
    def literals(self, line: str) -> list[tuple[str, bool]]:
        return [(literal.content, literal.doc) for literal in line_literals(line)]

    def test_only_doc_strings_are_documentation(self) -> None:
        self.assertEqual(self.literals('#[doc = "text"]'), [("text", True)])
        self.assertEqual(self.literals('#[doc(alias = "tuples")]'), [("tuples", False)])
        self.assertEqual(self.literals('#[doc = include_str!("note.md")]'), [("note.md", False)])
        self.assertEqual(
            self.literals('#[cfg_attr(target_os = "wasi", doc = "```rust,ignore")]'),
            [("wasi", False), ("```rust,ignore", True)],
        )
        self.assertEqual(
            self.literals('#[doc = concat!("a ", stringify!($t), " b")]'),
            [("a ", True), (" b", True)],
        )

    def test_raw_strings_and_escaped_quotes(self) -> None:
        self.assertEqual(self.literals('#[doc = "say \\"hi\\""]'), [('say \\"hi\\"', True)])
        self.assertEqual(unescape_string('say \\"hi\\"'), 'say "hi"')
        self.assertEqual(unescape_string("a\\nb\\t\\\\c\\u{41}"), "a\nb\t\\cA")
        self.assertEqual(unescape_string('raw "quoted" text', raw=True), 'raw "quoted" text')
        with self.assertRaises(ValueError):
            unescape_string("bad \\qescape")

    def test_unfinished_string_is_reported(self) -> None:
        self.assertIsNone(line_literals('#[must_use = "continues \\'))

    def test_multiline_attribute_keeps_its_state(self) -> None:
        lexer = AttributeDocLexer()
        self.assertEqual(lexer.feed("        #[doc = if_8_bit! {"), [])
        self.assertEqual(lexer.feed("            $int_type,"), [])
        self.assertEqual(lexer.feed("            no = ["), [])
        self.assertEqual([(l.content, l.doc) for l in lexer.feed('                "size, even on targets where [`", $s_int_type, "`] has a ",')],
                         [("size, even on targets where [`", True), ("`] has a ", True)])
        self.assertEqual([(l.content, l.doc) for l in lexer.feed('                stringify!($x), "lesser alignment."')],
                         [("lesser alignment.", True)])
        self.assertEqual([(l.content, l.doc) for l in lexer.feed('        }] pub fn f(s: &\'static str) {}')], [])


class AttributeDocCatalogTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.source = self.root / "rust"
        lib = self.source / "library" / "core" / "src" / "lib.rs"
        lib.parent.mkdir(parents=True)
        (lib.parent / "docs").mkdir()
        lib.write_text(LIB, encoding="utf-8", newline="")
        (lib.parent / "docs" / "note.md").write_text(NOTE, encoding="utf-8", newline="")
        (lib.parent / "docs" / "INFO.md").write_text("Not included anywhere.\n", encoding="utf-8", newline="")
        self.rows, self.report = extract_catalog(self.source, ("core",))
        self.catalog = self.root / "catalog.jsonl"
        write_jsonl(self.catalog, self.rows)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def row(self, file: str, line: int) -> dict:
        return next(row for row in self.rows if row["file"].endswith(file) and row["line"] == line)

    def test_attribute_docs_and_markdown_files_are_extracted(self) -> None:
        lib = [(row["line"], row["kind"], row["eligible"]) for row in self.rows if row["file"].endswith("lib.rs")]
        # 第 4、5 行是正文；第 6 行是围栏标记、第 7 行在围栏里、第 8 行闭合围栏；alias 没有文档字符串，不记录；
        # include_str! 那一行属于 doc = 属性，记为不可翻译的上下文行
        self.assertEqual(
            lib,
            [(1, "inner", True), (2, "outer", True), (3, "outer", True), (4, "attr", True), (5, "attr", True),
             (6, "attr", False), (7, "attr", False), (8, "attr", False), (10, "attr", False)],
        )
        # doc_literals 是文档字符串在这一行全部字符串里的序号（stringify!($small) 里没有字符串）
        self.assertEqual(self.row("lib.rs", 5)["doc_literals"], [0, 1, 2])
        self.assertEqual(self.row("lib.rs", 6)["doc_literals"], [1])
        note = [(row["line"], row["eligible"]) for row in self.rows if row["file"].endswith("note.md")]
        self.assertEqual(note, [(1, True), (2, False), (3, True), (4, False), (5, False), (6, False), (7, False)])
        self.assertFalse(any(row["file"].endswith("INFO.md") for row in self.rows))
        self.assertEqual(self.report["markdown_files"], 1)
        self.assertEqual(self.report["attribute_doc_translatable_lines"], 2)
        self.assertEqual(self.report["markdown_translatable_lines"], 2)
        self.assertEqual(self.report["doc_lines"], 3)

    def test_lines_of_a_multiline_doc_attribute_are_all_recorded(self) -> None:
        extra = self.source / "library" / "core" / "src" / "sub.rs"
        extra.write_text(
            "#[doc = concat!(\n"
            '    "Checked subtraction. Computes `self - rhs` and checks if it fits into an [`",\n'
            '    stringify!($SignedT), "`], returning `None` if overflow occurred."\n'
            ")]\n"
            "pub fn f() {}\n",
            encoding="utf-8",
            newline="",
        )
        rows, _ = extract_catalog(self.source, ("core",))
        recorded = [(row["line"], row["eligible"], row.get("doc_literals")) for row in rows if row["file"].endswith("sub.rs")]
        # 开头 #[doc = concat!( 和结尾 )] 没有文档文字，也要记成不可翻译的行
        self.assertEqual(recorded, [(1, False, []), (2, True, [0]), (3, True, [0]), (4, False, [])])
        by_id = {row["id"]: row for row in rows}
        second, third = (row["id"] for row in rows if row["file"].endswith("sub.rs") and row["eligible"])
        # 第二行打开的行内代码在第三行闭合：第三行开头那个反引号之后、下一个反引号之前的文字可以翻译
        self.assertEqual(validate_translation_rows(by_id, [
            {"id": second, "translation": '    "带检查的减法。计算 `self - rhs`，并检查结果能不能放进某个 [`",'},
            {"id": third, "translation": '    stringify!($SignedT), "`]，如果发生溢出就返回 `None`。"'},
        ])[1], [])
        self.assertTrue(validate_translation_rows(by_id, [
            {"id": second, "translation": '    "带检查的减法。计算 `self - rhs`，并检查结果能不能放进某个 [`",'},
            {"id": third, "translation": '    stringify!($SignedT), "`]，如果发生溢出就返回 `Some`。"'},
        ])[1])

    def test_markdown_included_through_a_macro_variable_is_found(self) -> None:
        ffi = self.source / "library" / "core" / "src" / "ffi.rs"
        ffi.write_text(
            "macro_rules! alias {\n"
            "    ($Docfile:tt, $Alias:ident) => {\n"
            "        #[doc = include_str!($Docfile)]\n"
            "        pub type $Alias = u8;\n"
            "    };\n"
            "}\n"
            'alias! { "c_char.md", c_char }\n',
            encoding="utf-8",
            newline="",
        )
        (ffi.parent / "c_char.md").write_text("Equivalent to C's `char`.\n", encoding="utf-8", newline="")
        rows, report = extract_catalog(self.source, ("core",))
        self.assertEqual(report["markdown_files"], 2)
        self.assertTrue(any(row["file"].endswith("c_char.md") and row["eligible"] for row in rows))


class AttributeDocValidationTests(AttributeDocCatalogTests):
    def translations(self) -> dict[str, str]:
        return {
            self.row("lib.rs", 1)["id"]: "//! 模块文档。",
            self.row("lib.rs", 2)["id"]: "/// # 安全要求",
            self.row("lib.rs", 3)["id"]: "/// 请小心。",
            self.row("lib.rs", 4)["id"]: '#[doc = "这个 trait 为最多十二个元素的元组实现。"]',
            self.row("lib.rs", 5)["id"]: '#[doc = concat!("把 [`", stringify!($small), "`] 无损地转换成 [`", stringify!($large), "`]。")]',
            self.row("note.md", 1)["id"]: "# 注意",
            self.row("note.md", 3)["id"]: "使用 `Tuple` 时要小心。",
        }

    def errors(self, changes: dict[str, str] | None = None) -> list[str]:
        translations = self.translations()
        if changes:
            translations.update(changes)
        by_id = {row["id"]: row for row in self.rows}
        return validate_translation_rows(by_id, [{"id": identifier, "translation": text} for identifier, text in translations.items()])[1]

    def test_attribute_and_markdown_translations_are_accepted(self) -> None:
        self.assertEqual(self.errors(), [])

    def test_attribute_translation_must_keep_the_rest_of_the_line(self) -> None:
        row = self.row("lib.rs", 4)
        self.assertTrue(self.errors({row["id"]: '#[doc = concat!("这个 trait 为最多十二个元素的元组实现。")]'}))
        self.assertTrue(self.errors({row["id"]: '#[doc = r#"这个 trait 为最多十二个元素的元组实现。"#]'}))
        self.assertTrue(self.errors({row["id"]: '#[doc = "这个 trait 为最多十二个元素的元组实现。"] // extra'}))
        self.assertTrue(self.errors({row["id"]: '#[doc = "这个 trait 为最多十二个元素的元组实现。"'}))
        self.assertTrue(self.errors({row["id"]: '#[doc = "这个 trait 为最多十二个元素的元组实现。\\q"]'}))

    def test_code_must_stay_inside_its_own_string_fragment(self) -> None:
        row = self.row("lib.rs", 5)
        # 把三段文字挪到一段里：渲染时 stringify!($small) 会被挤到句子的另一头
        self.assertTrue(self.errors({row["id"]: '#[doc = concat!("把 [`$small`] 无损地转换成 [`$large`]。", stringify!($small), "")]'}))
        # 文字可以在片段之间挪动，只要每个片段里的反引号不成对出现、渲染出来的整行结构不变
        self.assertEqual(self.errors({row["id"]: '#[doc = concat!("把 [`", stringify!($small), "`] 无损地转换成 [`", stringify!($large), "`]。")]'}), [])
        # 挪动之后 [名字] 这种行内链接少了一个也不行（右方括号跑到了第二个代码段后面）
        self.assertTrue(self.errors({row["id"]: '#[doc = concat!("把 [`", stringify!($small), "` 无损地转换成 [`", stringify!($large), "`]。")]'}))
        # 原文只是带方括号的普通文字时，译文不能顺手加反引号把它变成链接
        plain = {"a": {"id": "a", "file": "f", "line": 1, "source": '#[doc = concat!("Converts from [", stringify!($small), "] to [", stringify!($large), "] losslessly.")]', "eligible": True, "kind": "attr", "doc_literals": [0, 1, 2]}}
        self.assertTrue(validate_translation_rows(plain, [{"id": "a", "translation": '#[doc = concat!("把 [`", stringify!($small), "`] 无损地转换成 [`", stringify!($large), "`]。")]'}])[1])
        self.assertEqual(validate_translation_rows(plain, [{"id": "a", "translation": '#[doc = concat!("把 [", stringify!($small), "] 无损地转换成 [", stringify!($large), "]。")]'}])[1], [])
        # 链接目标 [`x`](y) 不能改
        self.assertEqual(validate_translation_rows(
            {"a": {"id": "a", "file": "f", "line": 1, "source": '#[doc = concat!("See [`x`](", stringify!($t), ").")]', "eligible": True, "kind": "attr", "doc_literals": [0, 1]}},
            [{"id": "a", "translation": '#[doc = concat!("请看 [`x`](", stringify!($t), ")。")]'}])[1], [])
        # 字符串后面的括号少了也不行
        self.assertTrue(validate_translation_rows(
            {"a": {"id": "a", "file": "f", "line": 1, "source": '#[doc = concat!("See [`x`](", stringify!($t), ").")]', "eligible": True, "kind": "attr", "doc_literals": [0, 1]}},
            [{"id": "a", "translation": '#[doc = concat!("请看 [`x`](", stringify!($t), ")。")'}])[1])

    def test_untranslated_prose_is_reported_but_link_definitions_are_fine(self) -> None:
        row = self.row("lib.rs", 4)
        self.assertTrue(self.errors({row["id"]: row["source"]}))
        definition = {"a": {"id": "a", "file": "f", "line": 1, "source": '#[doc = concat!("[`checked_add`]: ", stringify!($t), "::checked_add")]', "eligible": True, "kind": "attr", "doc_literals": [0, 1]}}
        same = [{"id": "a", "translation": definition["a"]["source"]}]
        self.assertEqual(validate_translation_rows(definition, same)[1], [])

    def test_markdown_translation_keeps_indentation_and_code(self) -> None:
        heading = self.row("note.md", 1)["id"]
        self.assertTrue(self.errors({heading: "  # 注意"}))
        self.assertTrue(self.errors({self.row("note.md", 3)["id"]: "使用 `Vec` 时要小心。"}))
        # 整行没翻译（和原文一模一样）也要报出来；少于四个英文单词的短行不算
        long_row = {"a": {"id": "a", "file": "m.md", "line": 1, "source": "Use `Tuple` carefully when you iterate.", "eligible": True, "kind": "md"}}
        self.assertTrue(validate_translation_rows(long_row, [{"id": "a", "translation": long_row["a"]["source"]}])[1])
        self.assertEqual(validate_translation_rows(long_row, [{"id": "a", "translation": "迭代时请小心使用 `Tuple`。"}])[1], [])

    def test_code_spans_pair_across_lines_of_one_multiline_attribute(self) -> None:
        rows = {
            "a": {"id": "a", "file": "f.rs", "line": 1, "source": "#[doc = concat!(", "eligible": False, "kind": "attr", "doc_literals": []},
            "b": {"id": "b", "file": "f.rs", "line": 2, "source": '"Checked subtraction. Computes `self - rhs` and checks if it fits into an [`",', "eligible": True, "kind": "attr", "doc_literals": [0]},
            "c": {"id": "c", "file": "f.rs", "line": 3, "source": 'stringify!($SignedT), "`], returning `None` if overflow occurred.")]', "eligible": True, "kind": "attr", "doc_literals": [0]},
        }
        # 第二行以反引号打开行内代码，第三行开头的反引号闭合它：中间的文字可以翻译
        self.assertEqual(validate_translation_rows(rows, [
            {"id": "b", "translation": '"带检查的减法。计算 `self - rhs`，并检查结果能不能放进某个 [`",'},
            {"id": "c", "translation": 'stringify!($SignedT), "`]，如果发生溢出就返回 `None`。")]'},
        ])[1], [])
        self.assertTrue(validate_translation_rows(rows, [
            {"id": "b", "translation": '"带检查的减法。计算 `self - rhs`，并检查结果能不能放进某个 [`",'},
            {"id": "c", "translation": 'stringify!($SignedT), "`]，如果发生溢出就返回 `Some`。")]'},
        ])[1])
        # 不在同一个多行属性里的属性行各自从头配对
        alone = {"x": {"id": "x", "file": "g.rs", "line": 9, "source": '#[doc = "returns `None`"]', "eligible": True, "kind": "attr", "doc_literals": [0]}}
        self.assertEqual(validate_translation_rows(alone, [{"id": "x", "translation": '#[doc = "返回 `None`"]'}])[1], [])

    def test_code_spans_pair_across_markdown_lines_only(self) -> None:
        rows = {
            "a": {"id": "a", "file": "m.md", "line": 1, "source": "when `rhs >=", "eligible": True, "kind": "md"},
            "b": {"id": "b", "file": "m.md", "line": 2, "source": "self.leading_ones()` i.e.", "eligible": True, "kind": "md"},
            "c": {"id": "c", "file": "f.rs", "line": 1, "source": '    #[doc = "uses `x` here"]', "eligible": True, "kind": "attr", "doc_literals": [0]},
            "d": {"id": "d", "file": "f.rs", "line": 2, "source": "    /// `].", "eligible": True},
        }
        # 属性行自成一体，不打乱前后文档行的跨行配对
        self.assertEqual(validate_translation_rows(rows, [
            {"id": "a", "translation": "当 `rhs >="},
            {"id": "b", "translation": "self.leading_ones()`，也就是"},
            {"id": "c", "translation": '    #[doc = "这里用 `x`"]'},
            {"id": "d", "translation": "    /// `]。"},
        ])[1], [])


class AttributeDocToolTests(AttributeDocCatalogTests):
    def test_pack_append_adds_batches_for_new_rows_only(self) -> None:
        doc_rows = [row for row in self.rows if row["kind"] in ("inner", "outer")]
        old_catalog = self.root / "old.jsonl"
        write_jsonl(old_catalog, doc_rows)
        batches = self.root / "batches"
        first = create_batches(old_catalog, batches, max_chars=1000)
        self.assertEqual(len(first), 1)
        before = first[0].read_bytes()
        added = create_batches(self.catalog, batches, max_chars=1000, append=True)
        self.assertEqual(added[0].name, "batch-0002.json")
        self.assertEqual([path.stem for path in added], [f"batch-{number:04d}" for number in range(2, 2 + len(added))])
        self.assertEqual(first[0].read_bytes(), before)
        items = [item for path in added for item in json.loads(path.read_text(encoding="utf-8"))["items"]]
        self.assertEqual([item["line"] for item in items if item["file"].endswith("lib.rs")], [4, 5])
        self.assertEqual(len(items), 4)
        self.assertTrue(all(row["id"] not in {item["id"] for item in items} for row in doc_rows if row["eligible"]))
        with self.assertRaisesRegex(ToolError, "不能和 --force"):
            create_batches(self.catalog, batches, max_chars=1000, append=True, force=True)
        with self.assertRaisesRegex(ToolError, "已有批次；"):
            create_batches(self.catalog, self.root / "empty", max_chars=1000, append=True)
        with self.assertRaisesRegex(ToolError, "没有已有批次之外"):
            create_batches(self.catalog, batches, max_chars=1000, append=True)

    def test_apply_writes_attribute_docs_and_markdown_files(self) -> None:
        translations = AttributeDocValidationTests.translations(self)
        results = self.root / "results.jsonl"
        write_jsonl(results, [{"id": identifier, "translation": text} for identifier, text in translations.items()])
        output = self.root / "overlay"
        files, lines = apply_translations(self.source, self.catalog, results, output)
        self.assertEqual((files, lines), (2, 7))
        lib = (output / "library" / "core" / "src" / "lib.rs").read_text(encoding="utf-8")
        self.assertIn('#[doc = "这个 trait 为最多十二个元素的元组实现。"]', lib)
        self.assertIn('#[doc = concat!("把 [`", stringify!($small), "`] 无损地转换成 [`", stringify!($large), "`]。")]', lib)
        self.assertIn('#[doc = "assert_eq!(1, 1);"]', lib)
        self.assertIn('#[doc(alias = "tuples")]', lib)
        self.assertIn("/// # <a id=\"safety\"></a>安全要求", lib)
        note = (output / "library" / "core" / "src" / "docs" / "note.md").read_text(encoding="utf-8")
        # 标题译成中文后，补上英文标题对应的锚点，页内链接 #note 仍然可用
        self.assertEqual(note, '# <a id="note"></a>注意\n\n使用 `Tuple` 时要小心。\n\n```\nlet x = 1;\n```\n')
        self.assertEqual((self.source / "library" / "core" / "src" / "docs" / "note.md").read_text(encoding="utf-8"), NOTE)

    def test_apply_allow_missing_keeps_untranslated_lines_in_english(self) -> None:
        row = self.row("lib.rs", 4)
        results = self.root / "results.jsonl"
        write_jsonl(results, [{"id": row["id"], "translation": '#[doc = "这个 trait 为最多十二个元素的元组实现。"]'}])
        with self.assertRaisesRegex(ToolError, "未提供"):
            apply_translations(self.source, self.catalog, results, self.root / "overlay")
        files, lines = apply_translations(self.source, self.catalog, results, self.root / "overlay", allow_missing=True)
        self.assertEqual((files, lines), (1, 1))

    def test_heading_anchor_for_heading_inside_an_attribute(self) -> None:
        lines = ['#[doc = "# 安全要求"]', 'pub fn f() {}']
        translated = {0: '#[doc = "# Safety"'}
        self.assertEqual(add_heading_anchors(lines, translated), 1)
        self.assertEqual(lines[0], '#[doc = "# <a id=\\"safety\\"></a>安全要求"]')
        raw = ['#[doc = r"# 安全要求"]', 'pub fn f() {}']
        self.assertEqual(add_heading_anchors(raw, {0: '#[doc = r"# Safety"'}), 1)
        self.assertEqual(raw[0], '#[doc = r"# <a id="safety"></a>安全要求"]')

    def test_comment_lines_inside_one_doc_do_not_restart_fence_or_ids(self) -> None:
        # 条目上的几段文档注释被空行和 // 注释隔开，rustdoc 仍把它们当成一份文档：
        # 示例的围栏要接着算，重复标题的编号也要接着算
        lines = [
            "/// # 示例",
            "///",
            "/// ```rust",
            "/// let a = 1;",
            "//",
            "/// let b = 2;",
            "/// ```",
            "///",
            "",
            "/// # 注意事项",
            "",
            "/* 一段普通注释",
            "   还没结束 */",
            "/// # 示例",
            "pub fn f() {}",
        ]
        translated = {0: "/// # Examples", 9: "/// # Caveats", 13: "/// # Examples"}
        self.assertEqual(add_heading_anchors(lines, translated), 3)
        self.assertEqual(lines[0], '/// # <a id="examples"></a>示例')
        self.assertEqual(lines[9], '/// # <a id="caveats"></a>注意事项')
        self.assertEqual(lines[13], '/// # <a id="examples-1"></a>示例')

    def test_module_docs_and_item_docs_are_separate_documents(self) -> None:
        lines = ["//! # 模块", "", "/// # 模块", "pub fn f() {}"]
        self.assertEqual(add_heading_anchors(lines, {0: "//! # Module", 2: "/// # Module"}), 2)
        self.assertEqual(lines[0], '//! # <a id="module"></a>模块')
        self.assertEqual(lines[2], '/// # <a id="module"></a>模块')

    def test_module_heading_named_like_a_rustdoc_section(self) -> None:
        # 英文版里模块文档的 "Functions" 标题占了 functions，rustdoc 的条目小节顺延成 functions-1，
        # 文档里的 #functions-1 链接指向那个小节。中文标题的 id 变成中文后，不带后缀的 functions 归 rustdoc 的小节
        # （侧边栏靠它跳转），标题上只补 -1，免得两个元素抢同一个 id
        lines = ["//! # 函数", "//!", "//! 见[列表](#functions-1)。", "pub fn f() {}"]
        self.assertEqual(add_heading_anchors(lines, {0: "//! # Functions"}), 1)
        self.assertEqual(lines[0], '//! # <a id="functions-1"></a>函数')
        # 模块里没有函数时 rustdoc 不会渲染 Functions 小节，按普通标题处理
        empty = ["//! # 函数", "//!", "//! 见[说明](#functions)。", "pub struct S;"]
        self.assertEqual(add_heading_anchors(empty, {0: "//! # Functions"}), 1)
        self.assertEqual(empty[0], '//! # <a id="functions"></a>函数')
        # .md 文档看不到模块里的条目，按普通标题处理
        page = ["# 函数", "", "见[说明](#functions)。"]
        self.assertEqual(add_heading_anchors(page, {0: "# Functions"}, markdown=True), 1)
        self.assertEqual(page[0], '# <a id="functions"></a>函数')
        # 条目文档没有这种小节；模块文档里别的标题也不受影响
        item = ["/// # 函数", "pub fn f() {}"]
        self.assertEqual(add_heading_anchors(item, {0: "/// # Functions"}), 1)
        self.assertEqual(item[0], '/// # <a id="functions"></a>函数')
        other = ["//! # 安全要求", "pub fn f() {}"]
        self.assertEqual(add_heading_anchors(other, {0: "//! # Safety"}), 1)
        self.assertEqual(other[0], '//! # <a id="safety"></a>安全要求')

    def test_module_items_that_make_rustdoc_render_a_section(self) -> None:
        cases = [
            ("pub fn f() {}", "fn"),
            ("pub const unsafe fn g() {}", "fn"),
            ("pub async fn h() {}", "fn"),
            ('pub extern "C" fn e() {}', "fn"),
            ("pub const X: u8 = 1;", "const"),
            ("pub static S: u8 = 0;", "static"),
            ("pub type A = u8;", "type"),
            ("macro_rules! m {} ()", "macro_rules!"),
            ("pub use foo::bar;", "use"),
            ("use crate::x;", "use"),
            ("pub mod inner {}", "mod"),
            ("impl S {}", "impl"),
        ]
        for line, keyword in cases:
            with self.subTest(line=line):
                self.assertEqual(_item_keyword(line), keyword)
        self.assertTrue(_module_has_section(["//! # Types", "pub type A = u8;"], "types"))
        self.assertFalse(_module_has_section(["//! # Types", "pub struct S;"], "types"))
        # 只看顶格的条目：缩进的是别的模块或者 impl 里面的
        self.assertFalse(_module_has_section(["//! # Types", "mod inner {", "    pub type A = u8;", "}"], "types"))
        # 转出的条目看不出种类，当作可能有
        self.assertTrue(_module_has_section(["//! # Traits", "pub use self::x::*;"], "traits"))
        # 文档里的 # 和注释不算条目
        self.assertFalse(_module_has_section(["//! # Macros", "#[cfg(test)]", "// pub fn commented() {}"], "macros"))

    def test_link_reference_definitions_must_be_copied_verbatim(self) -> None:
        source = "/// [`std`]: ../../std/index.html"
        row = {"id": "a", "file": "f", "line": 1, "source": source, "eligible": True}
        self.assertEqual(validate_translation_rows({"a": row}, [{"id": "a", "translation": source}])[1], [])
        # 地址末尾多一个逗号，或者改了提示文字，链接都会变
        for changed in ("/// [`std`]: ../../std/index.html,", '/// [`std`]: ../../std/index.html "std"'):
            self.assertTrue(validate_translation_rows({"a": row}, [{"id": "a", "translation": changed}])[1])
        # 脚注定义的正文要翻译，不在此列
        footnote = {"id": "b", "file": "f", "line": 2, "source": "/// [^note]: Explanation.", "eligible": True}
        self.assertEqual(validate_translation_rows({"b": footnote}, [{"id": "b", "translation": "/// [^note]: 解释。"}])[1], [])
        # 属性里的引用定义也一样
        attr = {
            "id": "c",
            "file": "f",
            "line": 3,
            "source": '#[doc = "[`checked_add`]: Self::checked_add"]',
            "eligible": True,
            "kind": "attr",
            "doc_literals": [0],
        }
        self.assertEqual(validate_translation_rows({"c": attr}, [{"id": "c", "translation": attr["source"]}])[1], [])
        self.assertTrue(validate_translation_rows({"c": attr}, [{"id": "c", "translation": '#[doc = "[`checked_add`]: Self::checked_add,"]'}])[1])

    def test_reference_labels_must_be_kept(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, '/// Refer to [Rust By Example] for a usage guide and the [reference] for'),
            "b": row("b", 2, "/// detailed information."),
            "c": row("c", 4, "/// [Rust By Example]: https://example.org"),
            "d": row("d", 5, "/// [reference]: https://example.org/reference"),
        }
        errors = lambda translations: validate_translation_rows(catalog, translations)[1]  # noqa: E731
        # 简写引用 [标签] 的标签就是链接文字，译掉就对不上定义了；要显示译文就写成 [译文][原标签]
        self.assertTrue(errors([{"id": "a", "translation": "/// 使用指南请看 [通过例子学 Rust]，关于"}]))
        self.assertEqual(errors([{"id": "a", "translation": "/// 使用指南请看 [Rust By Example] 和 [reference]。"}]), [])
        self.assertEqual(errors([{"id": "a", "translation": "/// 使用指南请看 [通过例子学 Rust][Rust By Example] 和 [参考手册][reference]。"}]), [])
        # 渲染时段落里的换行只是空格，链接可以挪到相邻一行：两行都在本批里时拼起来检查
        moved = [
            {"id": "a", "translation": "/// 使用指南请看 [通过例子学 Rust][Rust By Example]（教程），关于"},
            {"id": "b", "translation": "/// 详细信息请看[参考手册][reference]。"},
        ]
        self.assertEqual(errors(moved), [])
        # 相邻一行不在本批里时没法拼，只看本行
        self.assertTrue(errors([moved[0]]))
        # 转义的方括号（\[1, 2, 3\]）是普通文字，不是链接，可以翻译
        plain = {"e": row("e", 1, "/// An array like \\[1, 2, 3\\] is fine.")}
        self.assertEqual(validate_translation_rows(plain, [{"id": "e", "translation": "/// 像 \\[1、2、3\\] 这样的数组没问题。"}])[1], [])
        # 没转义也没定义的方括号，rustdoc 会当成链接去找条目：标签不能翻译，译文也不能新添
        bare = {"g": row("g", 1, "/// A [null] pointer is never valid.")}
        self.assertTrue(validate_translation_rows(bare, [{"id": "g", "translation": "/// [空]指针永远无效。"}])[1])
        self.assertEqual(validate_translation_rows(bare, [{"id": "g", "translation": "/// [空][null]指针永远无效。"}])[1], [])
        added = {"h": row("h", 1, "/// Arrays are fine.")}
        self.assertTrue(validate_translation_rows(added, [{"id": "h", "translation": "/// 像 [1, 2] 这样的数组没问题。"}])[1])


    def test_intra_doc_links_named_by_a_code_span(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, "/// `T` must be `Send` for a [`Mutex`] to be `Send` because it is possible"),
            "b": row("b", 2, "/// to acquire the owned `T` from the [`Mutex`] via [`into_inner`]."),
        }
        errors = lambda translations: validate_translation_rows(catalog, translations)[1]  # noqa: E731
        # [`名字`] 不靠文件里的引用定义，rustdoc 直接拿方括号里的名字去找条目；去掉方括号链接就没了
        self.assertTrue(errors([{"id": "a", "translation": "/// `T` 必须实现 `Send`，`Mutex` 才能实现 `Send`，因为可以通过"}]))
        self.assertEqual(errors([{"id": "a", "translation": "/// `T` 必须实现 `Send`，[`Mutex`] 才能实现 `Send`，因为可以通过"}]), [])
        # 想显示译文可以写成 [译文][`名字`]：标签还是原来的名字，目标不变；写成 [译文][名字] 则丢了代码段
        self.assertEqual(errors([{"id": "a", "translation": "/// `T` 必须实现 `Send`，[互斥锁][`Mutex`] 才能实现 `Send`，因为可以通过"}]), [])
        self.assertTrue(errors([{"id": "a", "translation": "/// `T` 必须实现 `Send`，[互斥锁][Mutex] 才能实现 `Send`，因为可以通过"}]))
        # 代码段后面挂着词尾的：[`transmute`d][标签] 的标签是后半段，译成 [`transmute`][标签] 是可以的
        inflected = {"c": row("c", 1, "/// every argument was [`transmute`d][mem::transmute] from the type")}
        self.assertEqual(validate_translation_rows(inflected, [{"id": "c", "translation": "/// 每个参数都从那个类型 [`transmute`][mem::transmute] 过来"}])[1], [])
        # [`名字`] 里有代码段，不能挪到相邻一行（行内代码是逐行比对的）；标签是普通文字的引用可以挪，见上面的测试
        moved = [
            {"id": "a", "translation": "/// `T` 必须实现 `Send`，因为可以通过"},
            {"id": "b", "translation": "/// [`into_inner`] 从 [`Mutex`] 里拿到 `T`，所以 [`Mutex`] 得是 `Send`。"},
        ]
        self.assertEqual(len(errors(moved)), 2)
        # 译文不能新添原文没有的方括号链接：rustdoc 会拿它去找条目，找不到就是一条警告
        self.assertTrue(errors([{"id": "a", "translation": "/// `T` 必须实现 `Send`，[`Mutex`] 才能实现 `Send`，见 [`lock`]"}]))


    def test_reference_definition_with_the_url_on_the_next_line(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, '/// [Reference on "break and loop values"]:'),
            "b": row("b", 2, "/// ../reference/expressions/loop-expr.html#break-and-loop-values"),
        }
        self.assertEqual(validate_translation_rows(catalog, [{"id": "a", "translation": catalog["a"]["source"]}])[1], [])
        self.assertTrue(validate_translation_rows(catalog, [{"id": "a", "translation": "/// [参考手册]:"}])[1])
        # 地址那一行同样不能动，哪怕只是想在后面加一句说明
        self.assertEqual(validate_translation_rows(catalog, [{"id": "b", "translation": catalog["b"]["source"]}])[1], [])
        self.assertTrue(validate_translation_rows(catalog, [{"id": "b", "translation": "/// ../reference/expressions/loop-expr.html#break-and-loop-values（循环值）"}])[1])
        # [`foo`]: 后面是空行时只是普通文字（上游的笔误），可以顺手把多余的方括号去掉
        typo = {"c": row("c", 1, "/// [`as_bytes()`]:"), "d": row("d", 2, "///")}
        fixed = [{"id": "c", "translation": "/// [`as_bytes()`] 得到："}]
        self.assertEqual(validate_translation_rows(typo, fixed)[1], [])

    def test_shortcut_reference_split_across_two_lines(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, '/// consult the [Reference on "break expression"] and the [Reference on "break and'),
            "b": row("b", 2, '/// loop values"].'),
            "c": row("c", 4, '/// [Reference on "break expression"]: ../reference/expressions/loop-expr.html#break-expressions'),
            "d": row("d", 5, '/// [Reference on "break and loop values"]:'),
            "e": row("e", 6, "/// ../reference/expressions/loop-expr.html#break-and-loop-values"),
        }
        errors = lambda translations: validate_translation_rows(catalog, translations)[1]  # noqa: E731
        first = '/// 更多细节请查阅 [参考手册][Reference on "break expression"]，以及 '
        # 标签原样拆在两行；或者改成 [译文][原标签]，标签照样拆在两行；或者整个标签并到上一行
        self.assertEqual(errors([{"id": "a", "translation": first + 'the [Reference on "break and'}, {"id": "b", "translation": '/// loop values"].'}]), [])
        self.assertEqual(
            errors([{"id": "a", "translation": first + '[参考手册里关于 “break 和 loop values”的部分][Reference on "break and'}, {"id": "b", "translation": '/// loop values"].'}]),
            [],
        )
        self.assertEqual(
            errors([{"id": "a", "translation": first + '[参考手册里关于 “break 和 loop values”的部分][Reference on "break and loop values"]。'}, {"id": "b", "translation": "/// 更多细节。"}]),
            [],
        )
        # 标签开头被译掉：下一行的 ] 就没了配对，链接丢失
        self.assertTrue(errors([{"id": "a", "translation": first + '[参考手册里关于 “break 和'}, {"id": "b", "translation": '/// loop values"].'}]))
        # 上一行留着拆开的标签，这一行却把标签结尾译掉，同样断开
        self.assertTrue(errors([{"id": "a", "translation": first + 'the [Reference on "break and'}, {"id": "b", "translation": "/// 循环值”。"}]))
        # 下一行不在本批里时没法拼起来，先不查
        self.assertEqual(errors([{"id": "a", "translation": first + '[参考手册里关于 “break 和'}]), [])

    def test_shortcut_reference_split_across_three_lines(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, "//! 'character' isn't a well-defined concept in Unicode, `char` is a '[Unicode"),
            "b": row("b", 2, "//! scalar value]', which is similar to, but not the same as, a '[Unicode code"),
            "c": row("c", 3, "//! point]'."),
            "d": row("d", 5, "//! [Unicode scalar value]: https://www.unicode.org/glossary/#unicode_scalar_value"),
            "e": row("e", 6, "//! [Unicode code point]: https://www.unicode.org/glossary/#code_point"),
        }
        translations = [
            {"id": "a", "translation": "//! “字符”在 Unicode 里并不是一个定义明确的概念，所以 `char` 是一个“[Unicode"},
            {"id": "b", "translation": "//! 标量值][Unicode scalar value]”（可以合法用来表示字符的编号），它和“[Unicode"},
            {"id": "c", "translation": "//! 码位][Unicode code point]”（Unicode 给每个字符分配的编号）相似，但并不相同。"},
            {"id": "d", "translation": str(catalog["d"]["source"])},
            {"id": "e", "translation": str(catalog["e"]["source"])},
        ]
        self.assertEqual(validate_translation_rows(catalog, translations)[1], [])
        # 中间那一行的两个标签丢了一个
        broken = [dict(translations[0]), dict(translations[1]), dict(translations[2])]
        broken[1]["translation"] = "//! 标量值]”（可以合法用来表示字符的编号），它和“[Unicode"
        self.assertTrue(validate_translation_rows(catalog, broken + translations[3:])[1])

    def test_links_moved_within_a_paragraph(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        errors = lambda catalog, translations: validate_translation_rows(catalog, translations)[1]  # noqa: E731
        catalog = {
            "a": row("a", 1, "/// see [x]"),
            "b": row("b", 2, "/// in"),
            "c": row("c", 3, "/// the middle"),
            "d": row("d", 4, "/// end."),
        }
        translations = [
            {"id": "a", "translation": "/// 见"},
            {"id": "b", "translation": "/// 中"},
            {"id": "c", "translation": "/// 间"},
            {"id": "d", "translation": "/// 结尾 [x]。"},
        ]
        # 链接挪到隔了两行的位置：这一行和相邻两行拼起来都对不上，整段合计对得上就算保留
        self.assertEqual(errors(catalog, translations), [])
        # 别的批次里已有的译文（context）也拿来合计
        context = {item["id"]: item["translation"] for item in translations[1:]}
        self.assertEqual(validate_translation_rows(catalog, translations[:1], context=context)[1], [])
        # 整段里真的丢了，按整段合计的结果报错
        self.assertTrue(errors(catalog, translations[:3] + [{"id": "d", "translation": "/// 结尾。"}]))
        # 段里有还没译出来的行时合计不了，按逐行的结果报错
        self.assertTrue(errors(catalog, translations[:2]))
        # 空行隔开的不是同一段：链接不能从一段挪到另一段
        split = {"a": row("a", 1, "/// see [x] here"), "b": row("b", 3, "/// more")}
        self.assertTrue(errors(split, [{"id": "a", "translation": "/// 见这里"}, {"id": "b", "translation": "/// 更多 [x]"}]))

    def test_label_with_stray_emphasis_may_be_repaired(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {
            "a": row("a", 1, '/// confused with an [*"unstable sort"*].'),
            "b": row("b", 60, '/// ["unstable sort"]: slice::sort_unmutable'),
        }
        definition = {"id": "b", "translation": str(catalog["b"]["source"])}
        # 上游把强调符号写进了标签里，和文件里的定义对不上，链接是坏的；译文改成 [译文][定义里的标签] 是把它修好
        repaired = [{"id": "a", "translation": '/// [*“不稳定排序”*]["unstable sort"]。'}, definition]
        self.assertEqual(validate_translation_rows(catalog, repaired)[1], [])
        # 只认去掉标签两端的 *；换成别的标签仍然是改了标签
        changed = [{"id": "a", "translation": "/// [*“不稳定排序”*][unstable]。"}, definition]
        self.assertTrue(validate_translation_rows(catalog, changed)[1])
        # [`*const T`] 开头的 * 不是强调符号，去掉就是改了标签
        pointer = {"c": row("c", 1, "/// a [`*const T`] pointer")}
        kept = [{"id": "c", "translation": "/// 一个 [`*const T`] 指针"}]
        self.assertEqual(validate_translation_rows(pointer, kept)[1], [])
        self.assertTrue(validate_translation_rows(pointer, [{"id": "c", "translation": "/// 一个 [`const T`] 指针"}])[1])

    def test_escaped_brackets_do_not_shift_the_label_after_them(self) -> None:
        def row(identifier: str, line: int, source: str) -> dict[str, object]:
            return {"id": identifier, "file": "f", "line": line, "source": source, "eligible": True}

        catalog = {"a": row("a", 1, "/// > The special behavior of \\[the site-local unicast\\] prefix defined in [RFC3513] must no")}
        # 转义的方括号是普通文字；后面的 [RFC3513] 是链接，标签原样保留，位置不能被前面的转义括号带偏
        kept = [{"id": "a", "translation": "/// > \\[站点本地单播\\] 前缀规定的特殊行为（见 [RFC3513]），新实现不得"}]
        self.assertEqual(validate_translation_rows(catalog, kept)[1], [])
        self.assertTrue(validate_translation_rows(catalog, [{"id": "a", "translation": "/// > \\[站点本地单播\\] 前缀规定的特殊行为，新实现不得"}])[1])
        # 译文里新添的方括号链接能报出正确的标签
        added = [{"id": "a", "translation": "/// > \\[站点本地单播\\] 前缀规定的特殊行为（见 [RFC3513] 和 [RFC 4291]），新实现不得"}]
        self.assertIn("[RFC 4291]", validate_translation_rows(catalog, added)[1][0])


if __name__ == "__main__":
    unittest.main()
