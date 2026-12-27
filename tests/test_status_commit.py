from __future__ import annotations

import contextlib
import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.api_translate import commit_translation_lines, draft_translation_lines, inspect_batches, restore_batch_labels
from rustdoc_zh.batch import highest_batch_number
from rustdoc_zh.cli import _parse_batch_numbers, main
from rustdoc_zh.common import ToolError, parse_doc_line, read_jsonl, write_jsonl
from rustdoc_zh.validate import _protected_tokens, apply_label_mapping, label_mapping, reference_labels, undefined_reference_labels, validate_translation_rows


def make_project(root: Path, count: int = 3) -> tuple[Path, Path, Path, list[dict]]:
    """每个批次两条：第 n 批对应清单里第 2n-2、2n-1 行。"""
    catalog = root / "catalog.jsonl"
    batches = root / "batches"
    results = root / "results"
    batches.mkdir()
    results.mkdir()
    rows: list[dict] = []
    for number in range(1, count + 1):
        items = []
        for offset in (0, 1):
            line = number * 10 + offset
            source = f"/// Item {line} does `thing`."
            identifier = f"library/core/src/lib.rs:{line}:{line:012x}"
            rows.append(
                {
                    "id": identifier,
                    "file": "library/core/src/lib.rs",
                    "line": line,
                    "kind": "outer",
                    "source": source,
                    "eligible": True,
                    "translation": None,
                    "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                }
            )
            items.append({"id": identifier, "source": source})
        (batches / f"batch-{number:04d}.json").write_text(
            json.dumps({"schema_version": 1, "batch_id": f"{number:04d}", "items": items}, ensure_ascii=False),
            encoding="utf-8",
        )
    write_jsonl(catalog, rows)
    return catalog, batches, results, rows


def good_lines(number: int) -> list[str]:
    line = number * 10
    return [f"/// 条目 {line} 会做 `thing`。", f"/// 条目 {line + 1} 会做 `thing`。"]


def write_draft(path: Path, lines: list[str], newline: str = "\n", bom: bool = False) -> Path:
    path.write_text(("\ufeff" if bom else "") + newline.join(lines) + newline, encoding="utf-8", newline="")
    return path


class MarkupShapeTests(unittest.TestCase):
    def errors_for(self, source: str, translation: str) -> list[str]:
        by_id = {"x": {"id": "x", "file": "f", "line": 1, "source": source, "eligible": True}}
        return validate_translation_rows(by_id, [{"id": "x", "translation": translation}])[1]

    def test_leading_markup_must_match_the_source(self) -> None:
        self.assertEqual(self.errors_for("/// # Panics", "/// # 可能引发 panic 的情况"), [])
        self.assertEqual(self.errors_for("/// ## Syntax {#syntax}", "/// ## 语法 {#syntax}"), [])
        self.assertEqual(self.errors_for("/// - first `a`", "/// - 第一个 `a`"), [])
        self.assertEqual(self.errors_for("/// * `b` then", "/// * 先 `b`，然后"), [])
        self.assertEqual(self.errors_for("/// 2) item", "/// 2) 条目"), [])
        self.assertEqual(self.errors_for("/// > quoted", "/// > 引用"), [])
        self.assertEqual(self.errors_for("/// | a | b |", "/// | 甲 | 乙 |"), [])
        self.assertEqual(self.errors_for("/// *small* nodes", "/// 少量节点"), [])
        footnote = "/// [^free]: strictly speaking, this is not always true"
        self.assertEqual(self.errors_for(footnote, "/// [^free]: 严格来说，这一点并不总是成立"), [])
        self.assertTrue(self.errors_for(footnote, "/// 严格来说，这一点并不总是成立"))
        self.assertTrue(self.errors_for(footnote, "/// [^随意]: 严格来说，这一点并不总是成立") == [])

        self.assertTrue(self.errors_for("/// # Panics", "/// 可能引发 panic 的情况"))
        self.assertTrue(self.errors_for("/// ## Syntax", "/// # 语法"))
        self.assertTrue(self.errors_for("/// - first", "/// 第一个"))
        self.assertTrue(self.errors_for("/// 2) item", "/// 2、条目"))
        self.assertTrue(self.errors_for("/// > quoted", "/// 引用"))
        self.assertTrue(self.errors_for("/// plain text", "/// > 引用"))

    def test_untranslated_line_is_reported_unless_it_is_a_link_definition(self) -> None:
        definition = "/// [`fully qualified syntax`]: https://doc.rust-lang.org/std/keyword.for.html"
        self.assertEqual(self.errors_for(definition, definition), [])
        self.assertEqual(self.errors_for("/// # Panics", "/// # Panics"), [])
        self.assertEqual(self.errors_for("/// [`a`] and [`b`]", "/// [`a`] and [`b`]"), [])
        self.assertTrue(self.errors_for("/// See the documentation for more information.", "/// See the documentation for more information."))
        self.assertEqual(self.errors_for("/// See the documentation for more information.", "/// 更多信息请看文档。"), [])
        destination = "/// ../reference/expressions/loop-expr.html#break-and-loop-values"
        self.assertEqual(self.errors_for(destination, destination), [])
        hidden_code = "///# #![allow(unused_features, dead_code, unused_variables, unused_mut)] // hide"
        self.assertEqual(self.errors_for(hidden_code, hidden_code), [])
        self.assertTrue(self.errors_for("/// # Considerations for unsafe code here", "/// # Considerations for unsafe code here"))
        table_of_links = r"/// | [push]  | [pop]         | [peek]/[peek\_mut] |"
        self.assertEqual(self.errors_for(table_of_links, table_of_links), [])

    def test_inline_link_label_with_brackets_is_not_a_link_definition(self) -> None:
        source = "/// Implementation of [`[T]::concat`](slice::concat)"
        self.assertEqual(self.errors_for(source, "/// [`[T]::concat`](slice::concat) 的实现"), [])
        definition = "/// [`[T]`]: slice"
        self.assertEqual(self.errors_for(definition, definition), [])
        self.assertTrue(self.errors_for(definition, "/// [`[T]`] 的定义"))
        link_then_sentence = "/// [concurrent memory model]: conflicting non-synchronized accesses must be done via the APIs in"
        self.assertEqual(
            self.errors_for(link_then_sentence, "/// [并发内存模型][concurrent memory model]（多线程访问内存的规则）：如果访问会冲突且没有同步，就必须使用"),
            [],
        )


class VerbatimLineTests(unittest.TestCase):
    """旧清单里由 cfg_attr(doc = "```") 开启的示例代码行：标了 verbatim 后只能原样保留。"""

    def errors_for(self, translation: str) -> list[str]:
        source = "//! use std::ffi::OsString;"
        by_id = {"x": {"id": "x", "file": "f", "line": 1, "source": source, "eligible": True, "verbatim": True}}
        return validate_translation_rows(by_id, [{"id": "x", "translation": translation}])[1]

    def test_example_code_marked_verbatim_must_be_kept_as_is(self) -> None:
        self.assertEqual(self.errors_for("//! use std::ffi::OsString;"), [])
        self.assertTrue(self.errors_for("//! use std::ffi::OsString; // 导入 OsString"))
        self.assertTrue(self.errors_for("//! 使用 std::ffi::OsString;"))
        self.assertTrue(self.errors_for("//! 另一行"))


class CrossLineCodeSpanTests(unittest.TestCase):
    def setUp(self) -> None:
        self.by_id = {
            "a": {"id": "a", "file": "f", "line": 1, "source": "/// obtained by [`Arc<U, A>::into_", "eligible": True},
            "b": {"id": "b", "file": "f", "line": 2, "source": "/// raw`][into_raw] or [`Arc::into_raw`].", "eligible": True},
            "c": {"id": "c", "file": "f", "line": 3, "source": "/// Then [`x`] and `y`.", "eligible": True},
        }

    def errors_for(self, first: str, second: str, third: str = "/// 然后是 [`x`] 和 `y`。") -> list[str]:
        rows = [{"id": "a", "translation": first}, {"id": "b", "translation": second}, {"id": "c", "translation": third}]
        return validate_translation_rows(self.by_id, rows)[1]

    def test_span_opened_on_the_previous_line_can_close_in_translation(self) -> None:
        self.assertEqual(self.errors_for("/// 通过 [`Arc<U, A>::into_", "/// raw`][into_raw] 或 [`Arc::into_raw`] 得到。"), [])

    def test_code_inside_a_reference_label_is_not_counted_twice(self) -> None:
        single = {"x": {"id": "x", "file": "f", "line": 1, "eligible": True}}
        def errors_for(source: str, translation: str) -> list[str]:
            return validate_translation_rows({**single, "x": {**single["x"], "source": source}}, [{"id": "x", "translation": translation}])[1]
        self.assertEqual(errors_for("/// an [`IPv4` address]", "/// 一个 [`IPv4` 地址][`IPv4` address]"), [])
        self.assertEqual(errors_for("/// [`IPv4` address]: Ipv4Addr", "/// [`IPv4` address]: Ipv4Addr"), [])
        self.assertTrue(errors_for("/// an [`IPv4` address]", "/// 一个 [`IPv6` 地址][`IPv4` address]"))
        self.assertTrue(errors_for("/// an [`IPv4` address] and `x`", "/// 一个 [`IPv4` 地址][`IPv4` address]"))
        # 行尾是冒号的 [x]: 不一定是链接定义，译文在冒号后面补字时两边的代码都要计数
        self.assertEqual(errors_for("/// achieved with [`as_bytes()`]:", "/// 通过 [`as_bytes()`]: 得到"), [])
        self.assertTrue(errors_for("/// achieved with [`as_bytes()`]:", "/// 通过 [`as_bytes()`] 和 `x` 得到："))

    def test_translation_must_close_and_reopen_the_spans_like_the_source(self) -> None:
        self.assertTrue(self.errors_for("/// 通过 [`Arc<U, A>::into_", "/// 得到，或 [`Arc::into_raw`]。"))
        self.assertTrue(self.errors_for("/// 通过 [`Arc<U, A>::into_", "/// raw`][into_raw] 或 [`Arc::into_rawx`] 得到。"))
        self.assertTrue(self.errors_for("/// 通过 [`Arc<U, A>::into_raw`][into_raw]", "/// raw 或 [`Arc::into_raw`] 得到。"))

    def errors_for_lines(self, sources: list[str], translations: list[str]) -> list[str]:
        names = [chr(ord("a") + number) for number in range(len(sources))]
        by_id = {name: {"id": name, "file": "f", "line": number + 1, "source": source, "eligible": True} for number, (name, source) in enumerate(zip(names, sources))}
        rows = [{"id": name, "translation": text} for name, text in zip(names, translations)]
        return validate_translation_rows(by_id, rows)[1]

    def test_backticks_continued_from_the_previous_line_are_protected(self) -> None:
        sources = ["        /// when `rhs >= self.leading_zeros() && rhs >=", "        /// self.leading_ones()` i.e. when"]
        self.assertEqual(self.errors_for_lines(sources, ["        /// 当 `rhs >= self.leading_zeros() && rhs >=", "        /// self.leading_ones()`，也就是当"]), [])
        # 续行的开头多出一个反引号，渲染时会把代码切错
        self.assertTrue(self.errors_for_lines(sources, ["        /// 当 `rhs >= self.leading_zeros() && rhs >=", "        /// `self.leading_ones()`，也就是当"]))
        # 行尾没闭合的代码后面不能再接文字：接上去的字都会被当成代码
        self.assertTrue(self.errors_for_lines(sources, ["        /// 当 `rhs >= self.leading_zeros() && rhs >= 时结果是未定义行为", "        /// self.leading_ones()`，也就是当"]))
        self.assertTrue(self.errors_for_lines(sources, ["        /// 当 `rhs >= self.leading_ones() && rhs >=", "        /// self.leading_ones()`，也就是当"]))

    def test_double_backticks_wrap_a_single_backtick_without_opening_the_next_line(self) -> None:
        sources = ["    /// - 0x5B ..= 0x60 `` [ \\ ] ^ _ ` ``, or", "    /// - 0x7B ..= 0x7E `{ | } ~`"]
        self.assertEqual(self.errors_for_lines(sources, ["    /// - 0x5B ..= 0x60 `` [ \\ ] ^ _ ` ``，或者", "    /// - 0x7B ..= 0x7E `{ | } ~`"]), [])
        # 第二行是独立的代码片段，改动它要被拦下
        self.assertTrue(self.errors_for_lines(sources, ["    /// - 0x5B ..= 0x60 `` [ \\ ] ^ _ ` ``，或者", "    /// - 0x7B ..= 0x7E `{ | }`"]))

    def test_closing_backtick_after_an_attribute_line(self) -> None:
        # 原文：/// … [`   换行是 #[doc = $s_int_type]（不在清单里）   换行 /// `].   渲染出来是 [`AtomicI32`].
        sources = ["        /// as the underlying integer type, [`", "        /// `]."]
        self.assertEqual(self.errors_for_lines(sources, ["        /// 底层整数类型为 [`", "        /// `]。"]), [])
        # 上一行不在清单里时，开头的反引号按“闭合上一行代码”理解，后面的 `].` 是普通文字，句号可以翻译；
        # 多出一个反引号在哪种理解下都是改动了代码
        single = ["        /// `]."]
        self.assertEqual(self.errors_for_lines(single, ["        /// `]。"]), [])
        self.assertTrue(self.errors_for_lines(single, ["        /// ``]。"]))

    def test_translation_may_start_with_a_bracket_only_when_the_source_line_closes_a_link(self) -> None:
        split_link = ["    /// a NaN might produce an unexpected result. See the [specification", "    /// of NaN bit patterns](f32#nan-bit-patterns) for more info."]
        moved = ["    /// 可能得到意外结果。更多信息请看 [NaN 位模式的规范", "    /// ](f32#nan-bit-patterns)。"]
        self.assertEqual(self.errors_for_lines(split_link, moved), [])
        broken = ["    /// [POSIX fork() specification]:", "    ///     https://pubs.opengroup.org/onlinepubs/9799919799/functions/fork.html"]
        self.assertTrue(self.errors_for_lines(broken, ["    /// ][POSIX fork() specification]:", "    ///     ]https://pubs.opengroup.org/onlinepubs/9799919799/functions/fork.html"]))


class ReferenceLabelTests(unittest.TestCase):
    def test_label_mapping_pairs_each_translated_label_with_its_source_label(self) -> None:
        pairs = [
            ("/// See [the book] for details.", "/// 细节请看[这本书]。"),
            ("/// [book]: https://example.org", "/// [书]: https://example.org"),
        ]
        self.assertEqual(label_mapping(pairs), {"这本书": ("这本书", "the book"), "书": ("书", "book")})

    def test_label_mapping_skips_reordered_code_labels_and_ambiguous_lines(self) -> None:
        reordered = [("/// the [`peek_mut`] method on [`BinaryHeap`]", "/// [`BinaryHeap`] 的 [`peek_mut`] 方法")]
        self.assertEqual(label_mapping(reordered), {})
        ambiguous = [("/// [a] then [b]", "/// 先[乙]后[甲]。")]
        self.assertEqual(label_mapping(ambiguous), {})
        conflicting = [("/// see [a]", "/// 见[甲]"), ("/// see [b]", "/// 见[甲]")]
        self.assertEqual(label_mapping(conflicting), {})

    def test_apply_label_mapping_restores_labels_and_keeps_chinese_display_text(self) -> None:
        mapping = {"这本书": ("这本书", "the book"), "书": ("书", "book")}
        self.assertEqual(apply_label_mapping("/// 细节请看[这本书]。", mapping), "/// 细节请看[这本书][the book]。")
        self.assertEqual(apply_label_mapping("/// 细节请看[说明][书]。", mapping), "/// 细节请看[说明][book]。")
        self.assertEqual(apply_label_mapping("    /// [书]: https://example.org", mapping), "    /// [book]: https://example.org")
        self.assertEqual(apply_label_mapping("/// [`BinaryHeap`] 的 [`peek_mut`]", mapping), "/// [`BinaryHeap`] 的 [`peek_mut`]")

    def test_undefined_reference_labels(self) -> None:
        self.assertEqual(undefined_reference_labels(["/// See [a] and [b].", "/// [a]: https://example.org"]), {"b"})
        self.assertEqual(undefined_reference_labels(["/// [`x`] and [a][`y`]", "/// [`y`]: crate::y"]), {"`x`"})
        self.assertEqual(undefined_reference_labels(["/// [`x`] and [a][`y`]", "/// [`y`]: crate::y", "/// [`x`]: crate::x"]), set())

    def test_inline_links_and_code_do_not_form_a_bogus_reference(self) -> None:
        source = "/// This is equivalent to the [`read`](Read::read) method, except that it is passed a [`BorrowedCursor`]"
        self.assertEqual(reference_labels(parse_doc_line(source)["body"]), ["`borrowedcursor`"])
        by_id = {"x": {"id": "x", "file": "f", "line": 1, "source": source, "eligible": True}}
        translated = "/// 这个方法等同于 [`read`](Read::read)，区别在于它收到的是一个 [`BorrowedCursor`]"
        self.assertEqual(validate_translation_rows(by_id, [{"id": "x", "translation": translated}])[1], [])

    def test_restore_batch_labels_rewrites_results_per_file(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "batches").mkdir()
            (root / "results").mkdir()
            rows = []
            items = []
            sources = {
                7: "/// See [the book] for details.",
                8: "/// [book]: https://example.org",
            }
            for line, source in sources.items():
                identifier = f"library/core/src/lib.rs:{line}:{line:012x}"
                rows.append(
                    {
                        "id": identifier,
                        "file": "library/core/src/lib.rs",
                        "line": line,
                        "source": source,
                        "eligible": True,
                        "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                    }
                )
                items.append({"id": identifier, "source": source})
            write_jsonl(root / "catalog.jsonl", rows)
            (root / "batches" / "batch-0001.json").write_text(
                json.dumps({"schema_version": 1, "batch_id": "0001", "items": items}), encoding="utf-8"
            )
            write_jsonl(
                root / "results" / "batch-0001.jsonl",
                [{"id": items[0]["id"], "translation": "/// 细节请看[这本书]。"}, {"id": items[1]["id"], "translation": "/// [书]: https://example.org"}],
            )
            self.assertEqual(restore_batch_labels(root / "batches", root / "results", root / "catalog.jsonl", 1, 1), (1, 2, []))
            written = [row["translation"] for row in read_jsonl(root / "results" / "batch-0001.jsonl")]
            self.assertEqual(written, ["/// 细节请看[这本书][the book]。", "/// [book]: https://example.org"])
            self.assertEqual(restore_batch_labels(root / "batches", root / "results", root / "catalog.jsonl", 1, 1), (0, 0, []))


class NumberParsingTests(unittest.TestCase):
    def test_url_ignores_surrounding_sentence_punctuation_but_not_changes(self) -> None:
        url = "https://doc.rust-lang.org/std/vec/struct.Vec.html"
        self.assertEqual(_protected_tokens(f"/// See {url}."), _protected_tokens(f"/// 见 {url}。"))
        self.assertEqual(_protected_tokens(f"/// See {url}."), _protected_tokens(f"/// 见 {url}"))
        self.assertEqual(_protected_tokens("/// (see https://doc.rust-lang.org/std/)"), _protected_tokens("/// （见 https://doc.rust-lang.org/std/）"))
        self.assertEqual(
            _protected_tokens(f"/// See {url} for more."), _protected_tokens(f"/// 更多见 {url}（英文）。")
        )
        self.assertEqual(
            _protected_tokens("/// See https://doc.rust-lang.org/std/index.html#Panics)"),
            _protected_tokens("/// 见 https://doc.rust-lang.org/std/index.html#Panics）。"),
        )
        self.assertNotEqual(_protected_tokens(f"/// See {url}."), _protected_tokens(f"/// 见 {url[:-1]}。"))

    def test_only_quoted_titles_make_an_inline_link(self) -> None:
        # [−4,23](in the 64-bit case) 不是 Markdown 链接，渲染时原样显示，所以括号里的文字可以翻译
        pseudo = "/// q ∈ [−4,23](in the 64-bit case) or"
        self.assertEqual(_protected_tokens(pseudo), _protected_tokens("/// q ∈ [−4,23]（64 位情况）或者"))
        titled = '/// see [the book](https://example.org "The Book") for'
        self.assertEqual(_protected_tokens(titled), _protected_tokens('/// 细节请看[这本书](https://example.org "The Book")。'))
        self.assertNotEqual(_protected_tokens(titled), _protected_tokens('/// 细节请看[这本书](https://example.org "书")。'))

    def test_html_code_content_is_protected(self) -> None:
        source = "///     <code>[Pin::new_unchecked](&mut fut)</code> constructor."
        self.assertEqual(_protected_tokens(source), _protected_tokens("///     <code>[Pin::new_unchecked](&mut fut)</code> 构造函数。"))
        self.assertNotEqual(_protected_tokens(source), _protected_tokens("///     <code>[Pin::new_unchecked]（&mut fut）</code> 构造函数。"))

    def test_highest_batch_number(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            self.assertEqual(highest_batch_number(root), 0)
            make_project(root, 3)
            self.assertEqual(highest_batch_number(root / "batches"), 3)

    def test_parse_batch_numbers_expands_ranges_and_sorts(self) -> None:
        self.assertEqual(_parse_batch_numbers(["7", "2-4", "3"], 10), [2, 3, 4, 7])
        self.assertEqual(_parse_batch_numbers(None, 3), [1, 2, 3])

    def test_parse_batch_numbers_rejects_bad_input(self) -> None:
        for tokens in (["abc"], ["0"], ["11"], ["5-3"], ["4-11"]):
            with self.subTest(tokens=tokens), self.assertRaises(ToolError):
                _parse_batch_numbers(tokens, 10)


class CommitTests(unittest.TestCase):
    def setUp(self) -> None:
        self._temporary = tempfile.TemporaryDirectory()
        self.root = Path(self._temporary.name)
        self.catalog, self.batches, self.results, self.rows = make_project(self.root)

    def tearDown(self) -> None:
        self._temporary.cleanup()

    def commit(self, number: int, draft: Path, force: bool = False) -> int:
        return commit_translation_lines(self.batches, self.results, self.catalog, number, draft, force=force)

    def test_commit_pairs_lines_with_items_in_order(self) -> None:
        draft = write_draft(self.root / "batch-0002.txt", good_lines(2), newline="\r\n", bom=True)
        self.assertEqual(self.commit(2, draft), 2)
        rows = read_jsonl(self.results / "batch-0002.jsonl")
        self.assertEqual([row["id"] for row in rows], [self.rows[2]["id"], self.rows[3]["id"]])
        self.assertEqual(rows[0]["translation"], "/// 条目 20 会做 `thing`。")

    def test_commit_rejects_wrong_line_count_without_writing(self) -> None:
        with self.assertRaises(ToolError):
            self.commit(1, write_draft(self.root / "short.txt", good_lines(1)[:1]))
        self.assertFalse((self.results / "batch-0001.jsonl").exists())

    def test_commit_rejects_invalid_translation_and_keeps_old_result(self) -> None:
        write_jsonl(self.results / "batch-0001.jsonl", [{"id": self.rows[0]["id"], "translation": ""}])
        with self.assertRaises(ToolError):
            self.commit(1, write_draft(self.root / "bad.txt", ["条目 10 会做 `thing`。", "/// 条目 11 会做 `thing`。"]))
        self.assertEqual(read_jsonl(self.results / "batch-0001.jsonl"), [{"id": self.rows[0]["id"], "translation": ""}])

    def test_commit_replaces_invalid_result_but_not_ready_one_without_force(self) -> None:
        write_jsonl(self.results / "batch-0001.jsonl", [{"id": self.rows[0]["id"], "translation": ""}])
        self.assertEqual(self.commit(1, write_draft(self.root / "fix.txt", good_lines(1))), 2)
        with self.assertRaises(ToolError):
            self.commit(1, write_draft(self.root / "again.txt", good_lines(1)))
        self.assertEqual(self.commit(1, write_draft(self.root / "forced.txt", good_lines(1)), force=True), 2)

    def test_commit_rejects_unknown_batch(self) -> None:
        with self.assertRaises(ToolError):
            self.commit(9, write_draft(self.root / "nine.txt", good_lines(9)))

    def test_draft_keeps_existing_lines_and_fills_the_rest_with_source(self) -> None:
        write_jsonl(
            self.results / "batch-0002.jsonl",
            [
                {"id": self.rows[2]["id"], "translation": good_lines(2)[0]},
                {"id": self.rows[3]["id"], "translation": "/// "},
            ],
        )
        draft = self.root / "drafts" / "batch-0002.txt"
        self.assertEqual(draft_translation_lines(self.batches, self.results, self.catalog, 2, draft), (2, 0))
        self.assertEqual(draft.read_text(encoding="utf-8").split("\n")[:2], [good_lines(2)[0], "/// "])
        fresh = self.root / "one.txt"
        self.assertEqual(draft_translation_lines(self.batches, self.results, self.catalog, 1, fresh), (2, 2))
        self.assertEqual(fresh.read_text(encoding="utf-8"), self.rows[0]["source"] + "\n" + self.rows[1]["source"] + "\n")
        with self.assertRaises(ToolError):
            draft_translation_lines(self.batches, self.results, self.catalog, 1, fresh)


class StatusCommandTests(unittest.TestCase):
    def setUp(self) -> None:
        self._temporary = tempfile.TemporaryDirectory()
        self.root = Path(self._temporary.name)
        self.catalog, self.batches, self.results, self.rows = make_project(self.root, 3)

    def tearDown(self) -> None:
        self._temporary.cleanup()

    def write_result(self, number: int, texts: list[str]) -> None:
        items = self.rows[2 * (number - 1) : 2 * number]
        write_jsonl(self.results / f"batch-{number:04d}.jsonl", [{"id": row["id"], "translation": text} for row, text in zip(items, texts)])

    def status(self, *extra: str) -> tuple[int, str]:
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = main(["status", "--catalog", str(self.catalog), "--batches", str(self.batches), "--output", str(self.results), *extra])
        return code, output.getvalue()

    def test_inspect_batches_reports_state_and_reason(self) -> None:
        self.write_result(2, good_lines(2)[:1])
        states, reasons = inspect_batches(self.batches, self.results, self.catalog, [1, 2, 3])
        self.assertEqual(states, {1: "missing", 2: "invalid", 3: "missing"})
        self.assertEqual(list(reasons), [2])
        self.assertIn("不完全一致", reasons[2])

    def test_status_lists_missing_and_invalid_with_exit_code(self) -> None:
        self.write_result(3, good_lines(3))
        self.write_result(2, good_lines(2)[:1])
        code, output = self.status("--numbers", "1-3")
        self.assertEqual(code, 1)
        self.assertIn("有效 1 批；缺失 1 批；无效 1 批", output)
        self.assertIn("缺失：0001", output)
        self.assertIn("无效：0002", output)

    def test_status_prints_reasons_and_json(self) -> None:
        self.write_result(1, ["/// ", good_lines(1)[1]])
        code, output = self.status("--numbers", "1", "--errors")
        self.assertEqual(code, 1)
        self.assertIn("批次 0001 无效的原因：", output)
        self.assertIn("译文不能为空", output)
        code, output = self.status("--numbers", "1-3", "--json")
        self.assertEqual(code, 1)
        report = json.loads(output)
        self.assertEqual((report["ready"], report["missing"], report["invalid"]), ([], [2, 3], [1]))
        self.assertIn("不能为空", report["errors"]["0001"])

    def test_status_exit_zero_when_all_ready(self) -> None:
        for number in (1, 3):
            self.write_result(number, good_lines(number))
        code, output = self.status("--numbers", "1", "3")
        self.assertEqual(code, 0)
        self.assertIn("有效 2 批；缺失 0 批；无效 0 批", output)
        self.assertIn("缺失：无", output)

    def test_status_whole_set_prints_counts_only(self) -> None:
        code, output = self.status()
        self.assertEqual(code, 1)
        self.assertIn("缺失：共 3 批", output)
        self.assertIn("无效：共 0 批", output)

    def test_commit_command_writes_result(self) -> None:
        draft = write_draft(self.root / "draft.txt", good_lines(2))
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = main(["commit", "--catalog", str(self.catalog), "--batches", str(self.batches), "--output", str(self.results), "--number", "2", "--file", str(draft)])
        self.assertEqual(code, 0)
        self.assertIn("批次 0002 已写入 2 条译文，校验通过", output.getvalue())
        self.assertEqual(self.status("--numbers", "2")[0], 0)


if __name__ == "__main__":
    unittest.main()
