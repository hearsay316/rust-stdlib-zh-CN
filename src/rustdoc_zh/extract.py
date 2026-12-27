from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path
from typing import Any

from .attrdoc import AttributeDocLexer, join_doc_fragments, unescape_string
from .common import SCHEMA_VERSION, ToolError, make_line_id, parse_doc_line, write_jsonl

DEFAULT_CRATES = ("core", "alloc", "std")
_UNSUPPORTED_BLOCK_DOC_RE = re.compile(r"^[ \t]*/\*(?:\*|!)")
_DOC_ASSIGN_RE = re.compile(r"\bdoc\s*=")
_DOC_ATTR_STRING_RE = re.compile(r'"((?:\\.|[^"\\])*)"')
_FENCE_RE = re.compile(r"^[ \t]*(`{3,}|~{3,})(.*)$")
_FENCE_START_RE = re.compile(r"(`{3,}|~{3,})")
_PROSE_LETTERS_RE = re.compile(r"[A-Za-z]{2,}")
# #[doc = include_str!("….md")]：引号里是相对当前源码文件的 Markdown 文档路径
_INCLUDE_STR_PATH_RE = re.compile(r"\bdoc\s*=\s*include_str!\(\s*\"([^\"\n]+)\"")
# #[doc = include_str!($Var)]：文件名由宏的调用处传入，同一个源码文件里以 .md 结尾的字符串就是候选
_INCLUDE_STR_MACRO_VAR_RE = re.compile(r"\bdoc\s*=\s*include_str!\(\s*\$")
_MARKDOWN_LITERAL_RE = re.compile(r"\"([^\"\n]+\.md)\"")


class LexState:
    def __init__(self) -> None:
        self.block_depth = 0
        self.raw_hashes: int | None = None
        self.in_string = False
        self.escaped = False

    @property
    def neutral(self) -> bool:
        return self.block_depth == 0 and self.raw_hashes is None and not self.in_string


def _advance_lex_state(line: str, state: LexState) -> None:
    """跟踪跨行字符串和嵌套块注释，避免把字符串里的 /// 误认成文档。"""
    index = 0
    while index < len(line):
        if state.block_depth:
            if line.startswith("/*", index):
                state.block_depth += 1
                index += 2
            elif line.startswith("*/", index):
                state.block_depth -= 1
                index += 2
            else:
                index += 1
            continue

        if state.raw_hashes is not None:
            closing = '"' + ("#" * state.raw_hashes)
            found = line.find(closing, index)
            if found < 0:
                return
            index = found + len(closing)
            state.raw_hashes = None
            continue

        if state.in_string:
            char = line[index]
            if state.escaped:
                state.escaped = False
            elif char == "\\":
                state.escaped = True
            elif char == '"':
                state.in_string = False
            index += 1
            continue

        if line.startswith("//", index):
            return
        if line.startswith("/*", index):
            state.block_depth = 1
            index += 2
            continue

        # Rust 原始字符串：r#"..."#、br#"..."#、cr#"..."#。
        if index == 0 or not (line[index - 1].isalnum() or line[index - 1] == "_"):
            raw = re.match(r"(?:br|cr|r)(#{0,255})\"", line[index:])
            if raw:
                state.raw_hashes = len(raw.group(1))
                index += raw.end()
                continue

        char = line[index]
        if char == '"':
            state.in_string = True
            state.escaped = False
        index += 1

    # 普通字符串不能跨越未转义的换行；带行续接反斜杠时继续跟踪。
    if state.in_string and not state.escaped:
        state.in_string = False
    elif state.in_string:
        state.escaped = False


def _doc_attribute_values(line: str) -> list[str]:
    match = _DOC_ASSIGN_RE.search(line)
    if not match:
        return []
    return [part.group(1) for part in _DOC_ATTR_STRING_RE.finditer(line[match.end() :])]


_RAW_STRING_PREFIX_RE = re.compile(r"(?:^|[^A-Za-z0-9_])(?:br|r)(#{0,255})$")
_CHAR_LITERAL_RE = re.compile(r"'(?:\\.|[^\\'])'")
# 行首的属性起点；前面允许裹着宏的重复/可选语法，例如 $(#[doc = …])?
_ATTRIBUTE_START_RE = re.compile(r"^[$()?*;,\s:]*#!?\[")


def _attribute_bracket_delta(text: str, in_string: bool) -> tuple[int, bool]:
    """属性行里位于字符串字面量之外的方括号数量差（[ 计 +1，] 计 -1）。

    in_string 为真表示本行开头还在上一行没有闭合的字符串里；
    返回 (数量差, 本行结束时是否仍在字符串里)。
    """
    delta = 0
    index = 0
    while index < len(text):
        char = text[index]
        if in_string:
            if char == "\\":
                index += 2
                continue
            if char == '"':
                in_string = False
            index += 1
            continue
        if char == '"':
            raw = _RAW_STRING_PREFIX_RE.search(text[:index])
            if raw:
                closing = text.find('"' + raw.group(1), index + 1)
                if closing < 0:
                    return delta, True
                index = closing + 1 + len(raw.group(1))
                continue
            in_string = True
        elif char == "[":
            delta += 1
        elif char == "]":
            delta -= 1
        elif char == "'":
            literal = _CHAR_LITERAL_RE.match(text, index)
            if literal:
                index = literal.end()
                continue
        index += 1
    return delta, in_string


def _is_bare_fence(body: str) -> bool:
    match = _FENCE_RE.match(body)
    return bool(match) and not match.group(2).strip()


def _fence_update(body: str, fence: tuple[str, int] | None) -> tuple[bool, tuple[str, int] | None]:
    match = _FENCE_RE.match(body)
    if fence is None:
        if match:
            token = match.group(1)
            return False, (token[0], len(token))
        return True, None
    if (
        match
        and match.group(1)[0] == fence[0]
        and len(match.group(1)) >= fence[1]
        and not match.group(2).strip()
    ):
        return False, None
    return False, fence


def _record(relative: str, line_number: int, line: str, kind: str, eligible: bool, **extra: Any) -> dict[str, Any]:
    record = {
        "id": make_line_id(relative, line_number, line),
        "file": relative,
        "line": line_number,
        "kind": kind,
        "source": line,
        "eligible": eligible,
        "translation": None,
        "source_sha256": hashlib.sha256(line.encode("utf-8")).hexdigest(),
    }
    record.update(extra)
    return record


def _attribute_doc_record(
    relative: str,
    line_number: int,
    line: str,
    literals: list,
    lexer: AttributeDocLexer,
    unfinished_before: bool,
    fence_before: tuple[str, int] | None,
    record_always: bool = False,
) -> dict[str, Any] | None:
    """属性行里有 doc = 提供的文档文字时，生成一条清单记录；否则返回 None。

    示例代码围栏里的行、围栏标记本身和几乎没有文字的行记为不可翻译（留作上下文）。
    record_always 为真时（这一行属于 doc = 属性），没有文档文字的行也记为不可翻译：
    多行 concat!(…) 的开头 `#[doc = concat!(` 和结尾 `)]` 要留在大清单里，
    校验器才知道行内代码可以在哪几行之间跨行配对。
    """
    doc_literals = [number for number, literal in enumerate(literals) if literal.doc]
    if not doc_literals or unfinished_before or lexer.in_string:
        if record_always:
            return _record(relative, line_number, line, "attr", False, doc_literals=[])
        return None
    try:
        text = join_doc_fragments([unescape_string(literals[number].content, literals[number].raw) for number in doc_literals])
    except ValueError:
        text = ""
    stripped = text.strip()
    eligible = (
        fence_before is None
        and bool(stripped)
        and not _FENCE_START_RE.match(stripped)
        and _PROSE_LETTERS_RE.search(text) is not None
    )
    return _record(relative, line_number, line, "attr", eligible, doc_literals=doc_literals)


def _referenced_markdown_files(source_root: Path, crate_dirs: list[Path]) -> tuple[list[Path], int]:
    """找出被 `#[doc = include_str!(…)]` 引入的 Markdown 文档；返回（文件列表，源码目录之外的个数）。"""
    found: set[Path] = set()
    outside = 0
    for src_dir in crate_dirs:
        for path in sorted(src_dir.rglob("*.rs")):
            data = path.read_bytes()
            if b"include_str!" not in data or b".md" not in data:
                continue
            text = data.decode("utf-8", errors="replace")
            candidates = [match.group(1) for match in _INCLUDE_STR_PATH_RE.finditer(text)]
            if _INCLUDE_STR_MACRO_VAR_RE.search(text):
                candidates.extend(match.group(1) for match in _MARKDOWN_LITERAL_RE.finditer(text))
            for candidate in candidates:
                target = (path.parent / candidate).resolve()
                if not target.is_file():
                    continue
                try:
                    target.relative_to(source_root)
                except ValueError:
                    outside += 1
                    continue
                found.add(target)
    return sorted(found), outside


def _markdown_rows(path: Path, source_root: Path) -> list[dict[str, Any]]:
    try:
        text = path.read_bytes().decode("utf-8")
    except UnicodeDecodeError as exc:
        raise ToolError(f"文档不是 UTF-8：{path}（字节位置 {exc.start}）") from exc
    relative = path.relative_to(source_root).as_posix()
    records: list[dict[str, Any]] = []
    fence: tuple[str, int] | None = None
    for line_number, line in enumerate(text.splitlines(), 1):
        eligible, fence = _fence_update(line, fence)
        eligible = eligible and bool(line.strip())
        records.append(_record(relative, line_number, line, "md", eligible))
    return records


def _scan_file(path: Path, source_root: Path, crate: str) -> tuple[list[dict[str, Any]], dict[str, int]]:
    try:
        text = path.read_bytes().decode("utf-8")
    except UnicodeDecodeError as exc:
        raise ToolError(f"源码不是 UTF-8：{path}（字节位置 {exc.start}）") from exc
    except OSError as exc:
        raise ToolError(f"无法读取源码 {path}：{exc}") from exc

    relative = path.relative_to(source_root).as_posix()
    lines = text.splitlines()
    state = LexState()
    fence: tuple[str, int] | None = None
    fence_from_attribute = False
    fence_fresh = False
    attribute_depth = 0
    attribute_in_string = False
    doc_attribute = False
    attribute_lines = 0
    doc_lexer: AttributeDocLexer | None = None
    records: list[dict[str, Any]] = []
    warnings = {"unsupported_block_doc_starts": 0, "doc_attribute_lines": 0, "unclosed_doc_fences": 0}

    for line_number, line in enumerate(lines, 1):
        doc = parse_doc_line(line) if state.neutral else None
        if doc is not None:
            opened = fence is None
            eligible, fence = _fence_update(doc["body"], fence)
            if opened and fence is not None:
                fence_from_attribute = False
            fence_fresh = False
            eligible = eligible and bool(doc["body"].strip())
            records.append(_record(relative, line_number, line, "inner" if doc["marker"] == "//!" else "outer", eligible))
            # 行文档注释会吞掉本行剩余内容，不改变 Rust 词法状态。
            continue

        stripped = line.lstrip()
        attribute_start = _ATTRIBUTE_START_RE.match(stripped)
        # 续行开头可能还在上一行没写完的字符串里，所以只要还在属性内部就按属性处理；
        # 属性自己的字符串和方括号由 _attribute_bracket_delta 跟踪。
        if (attribute_depth and state.block_depth == 0 and state.raw_hashes is None) or (state.neutral and attribute_start):
            # 属性可能分成多行书写（例如跨行的 #![cfg_attr(…, doc = "```")]），
            # 也可能裹在宏的 $(…) 里或出现在示例代码中间（#[doc = concat!(…)]）。
            # 这些行既不是代码也不是注释；
            # 围栏由属性或 doc 属性打开时，不据此判定示例围栏没有闭合。
            fence_before = fence
            if attribute_depth == 0 or doc_lexer is None:
                delta, attribute_in_string = _attribute_bracket_delta(stripped[attribute_start.end() :], False)
                attribute_depth = 1 + delta
                doc_attribute = False
                attribute_lines = 0
                doc_lexer = AttributeDocLexer()
            else:
                delta, attribute_in_string = _attribute_bracket_delta(line, attribute_in_string)
                attribute_depth += delta
            attribute_lines += 1
            # doc = 提供的文档文字也算文档：单独记一条，类型是 attr
            unfinished_before = doc_lexer.in_string
            literals = doc_lexer.feed(line)
            has_doc_assign = _DOC_ASSIGN_RE.search(line) is not None
            is_doc_attribute = doc_attribute or has_doc_assign
            attribute_record = _attribute_doc_record(
                relative, line_number, line, literals, doc_lexer, unfinished_before, fence_before, record_always=is_doc_attribute
            )
            if attribute_record is not None:
                records.append(attribute_record)
            if has_doc_assign:
                if not doc_attribute:
                    # 警告按属性个数算：多行属性只在第一次见到 doc = 时计一次
                    warnings["doc_attribute_lines"] += 1
                doc_attribute = True
                # 文档宏也可能通过 doc = "..." 提供示例围栏或代码行。
                opened = fence is None
                for value in _doc_attribute_values(line):
                    for value_line in value.splitlines() or [value]:
                        if fence is not None and fence_fresh and _is_bare_fence(value_line):
                            # 成对出现的互斥 cfg_attr 各自带一个开头的围栏
                            # （例如 cfg_attr(windows, …) 与 cfg_attr(not(windows), …)），
                            # 后一个不是代码块的结束。
                            continue
                        _, fence = _fence_update(value_line, fence)
                if opened and fence is not None:
                    fence_from_attribute = True
                    fence_fresh = True
            if fence is None:
                fence_from_attribute = False
                fence_fresh = False
            elif not (doc_attribute or fence_from_attribute):
                warnings["unclosed_doc_fences"] += 1
                fence = None
                fence_from_attribute = False
                fence_fresh = False
            if attribute_depth <= 0 or attribute_lines > 200:
                attribute_depth = 0
                doc_attribute = False
                attribute_in_string = False
                doc_lexer = None
            _advance_lex_state(line, state)
            continue

        if fence is not None:
            stripped = line.lstrip()
            if not stripped or stripped.startswith(("//", "/*", "*/")) or state.block_depth:
                # 普通注释有时会插在文档示例中，不应因此判定代码围栏未闭合。
                _advance_lex_state(line, state)
                continue
            warnings["unclosed_doc_fences"] += 1
            fence = None
            fence_from_attribute = False
            fence_fresh = False

        if state.neutral and _UNSUPPORTED_BLOCK_DOC_RE.match(line):
            warnings["unsupported_block_doc_starts"] += 1
        _advance_lex_state(line, state)

    if fence is not None:
        warnings["unclosed_doc_fences"] += 1
    return records, warnings


def extract_catalog(source_root: Path, crates: tuple[str, ...]) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    source_root = source_root.resolve()
    if not source_root.is_dir():
        raise ToolError(f"源码目录不存在或尚未下载完成：{source_root}")

    records: list[dict[str, Any]] = []
    warnings: dict[str, int] = {
        "unsupported_block_doc_starts": 0,
        "doc_attribute_lines": 0,
        "unclosed_doc_fences": 0,
        "markdown_outside_source": 0,
    }
    file_count = 0
    crate_dirs: list[Path] = []
    for crate in crates:
        if crate not in DEFAULT_CRATES:
            raise ToolError(f"不支持的 crate：{crate}（可选：core、alloc、std）")
        src_dir = source_root / "library" / crate / "src"
        if not src_dir.is_dir():
            raise ToolError(f"找不到源码目录：{src_dir}；请确认下载已完成，并且版本是 Rust 1.101.0")
        crate_dirs.append(src_dir)
        for path in sorted(src_dir.rglob("*.rs")):
            file_records, file_warnings = _scan_file(path, source_root, crate)
            file_count += 1
            records.extend(file_records)
            for key, count in file_warnings.items():
                warnings[key] += count

    # #[doc = include_str!("….md")] 引入的 Markdown 文档：整个文件都是文档
    markdown_files, outside = _referenced_markdown_files(source_root, crate_dirs)
    warnings["markdown_outside_source"] += outside
    for path in markdown_files:
        records.extend(_markdown_rows(path, source_root))

    records.sort(key=lambda row: (row["file"], row["line"]))

    def count(kind: str, eligible: bool) -> int:
        return sum(1 for row in records if row["kind"] == kind and row["eligible"] == eligible)

    report = {
        "schema_version": SCHEMA_VERSION,
        "crates": list(crates),
        "files_scanned": file_count,
        "doc_lines": count("inner", True) + count("inner", False) + count("outer", True) + count("outer", False),
        "translatable_lines": count("inner", True) + count("outer", True),
        "protected_lines": count("inner", False) + count("outer", False),
        "attribute_doc_lines": count("attr", True) + count("attr", False),
        "attribute_doc_translatable_lines": count("attr", True),
        "markdown_files": len(markdown_files),
        "markdown_lines": count("md", True) + count("md", False),
        "markdown_translatable_lines": count("md", True),
        "warnings": warnings,
    }
    return records, report


def write_catalog(output_dir: Path, version: str, crates: tuple[str, ...], records: list[dict[str, Any]], report: dict[str, Any], force: bool = False) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    expected = [output_dir / "catalog.jsonl", output_dir / "manifest.json", output_dir / "coverage.json"]
    if not force and any(path.exists() for path in expected):
        raise ToolError(f"輸出檔案已存在：{output_dir}；若要覆寫請加 --force")
    write_jsonl(expected[0], records)
    manifest = {
        "schema_version": SCHEMA_VERSION,
        "rust_version": version,
        "crates": list(crates),
        "model": "zai-api/GLM-5.4",
        "reasoning_effort": "max",
        "catalog_file": "catalog.jsonl",
    }
    expected[1].write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    expected[2].write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
