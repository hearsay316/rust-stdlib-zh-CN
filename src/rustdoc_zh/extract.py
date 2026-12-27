from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path
from typing import Any

from .attrdoc import AttributeDocLexer, join_doc_fragments, unescape_string
from .common import (
    SCHEMA_VERSION,
    CodeLexState,
    ToolError,
    advance_code_lex_state,
    make_line_id,
    parse_doc_line,
    split_comment,
    write_jsonl,
)

DEFAULT_CRATES = ("core", "alloc", "std")
_UNSUPPORTED_BLOCK_DOC_RE = re.compile(r"^[ \t]*/\*(?:\*|!)")
_DOC_ASSIGN_RE = re.compile(r"\bdoc\s*=")
_DOC_ATTR_STRING_RE = re.compile(r'"((?:\\.|[^"\\])*)"')
_FENCE_RE = re.compile(r"^[ \t]*(`{3,}|~{3,})(.*)$")
_FENCE_START_RE = re.compile(r"(`{3,}|~{3,})")
_PROSE_LETTERS_RE = re.compile(r"[A-Za-z]{2,}")
# 示例代码块里的注释行：// 后面是写给读者看的说明文字（整行的注释、代码后面的行尾注释），
# 示例里展示的 ///、//! 也一样。把一行拆成代码和注释见 common.split_comment。
# rustdoc 认的特殊注释（隐藏行、忽略执行、报错位置标记等）：翻译了会改变文档的行为
_DIRECTIVE_COMMENT_RE = re.compile(r"^(?:hide\b|ignore\b|no-run\b|compile_fail\b|should_panic\b|compile-flags|edition\s*:|[~^|])")
# 注释里用反引号围起来的代码
_COMMENT_CODE_RE = re.compile(r"`+[^`]*`+")
# 注释掉的代码多以这些写法开头：属性、宏调用、花括号、=> 输出标记、带行号的代码清单。英文句子不会这样开头
_CODE_START_RE = re.compile(r"^(?:#\[|#!?\[|\w+!\(|\{|\}|=>|\d+ \|)")
# 以 Rust 关键字开头的注释多半是注释掉的代码（let y = …;、unsafe impl …），除非后面跟着一整句话
_CODE_KEYWORD_RE = re.compile(r"^(?:let|use|impl|fn|pub|mod|struct|enum|trait|type|const|static|unsafe|extern|return|loop|mut|dyn|ref|move|where|crate|self|async|await)\b(?!')")
# 注释掉的代码的其它写法（去掉反引号里的代码再看）：没有分号的 let x = …、
# 以 impl/struct/enum/trait 开头并且带代码符号、以 if/for/while/match 开头并且带代码符号、单独一个函数调用
_CODE_DECL_RE = re.compile(r"^(?:let|const|static)\s+(?:mut\s+)?[\w(:&\[][^=]*=")
_CODE_LET_RE = re.compile(r"^let\s+(?:mut\s+)?\w+\s*[:=(]")
_CODE_TYPE_RE = re.compile(r"^(?:pub\s+)?(?:unsafe\s+)?(?:impl|struct|enum|trait)\s")
_CODE_CONTROL_RE = re.compile(r"^(?:if|else|for|while|loop|match)\b")
# 说明文字里不会出现的代码符号（逗号、括号、冒号在说明里也常见，不算）
_CODE_SYMBOL_RE = re.compile(r"[<>{};=|&\[\]]|::")
# 以分号、花括号结尾的语句里面会有的符号
_CODE_BODY_RE = re.compile(r"[({=:]")
_CODE_SIGNAL_RE = re.compile(r"[{};=]|==|!=|&&|\|\||\blet\b")
_CODE_CALL_RE = re.compile(r"^[\w:.]+\([^()]*\)[;)]?$")
# 列出来的程序输出：[Ok("COW"), Err("No Cs")]
_OUTPUT_LIST_RE = re.compile(r"^\[[^\]]*\(")
# 很短的标注：只有这些值得翻（panics → 会 panic、UB → 未定义行为、or → 或者）
_SHORT_NOTE_RE = re.compile(
    r"^(?:or|panics?|panicking|fails?|failed|errors?|ub|ok|synchronize|use\s+\S.*\sinstead|inside\s+[\"“][^”\"]+[\"”])$",
    re.IGNORECASE,
)
# 标注前面的箭头：<-- PANICS
_LEADING_ARROW_RE = re.compile(r"^(?:<-+|←)\s*")
# 一句话写完了的结尾：后面一行的注释不算它的续行
_SENTENCE_END_RE = re.compile(r"[.:!?。：！？)\]\"`]$")
# 续行里一个英文单词都没有时，至少得以句号结尾（`balance[Side::Left]`.）才值得翻
_CONTINUATION_END_RE = re.compile(r"[.!?)。！？]$")
_WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# 不是 Rust 代码的代码块：里面的 // 行是别的语言的注释或输出示例，不是 Rust 注释
_NON_RUST_LANGS = frozenset(
    "text txt console sh bash shell zsh powershell cmd bat c cpp cc h json toml yaml yml xml html svg css scss js "
    "javascript ts typescript jsx tsx python py ruby go java kotlin swift objc plaintext".split()
)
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


def _fence_lang(info: str) -> str:
    """围栏信息串的第一个词（语言标记或 rustdoc 属性），小写；没有就是空串。"""
    first = re.split(r"[\s,]+", info.strip(), maxsplit=1)[0]
    return first.lower()


class _Fence:
    """打开着的代码围栏：围栏字符、长度，以及信息串的第一个词（语言标记或 rustdoc 属性）。"""

    __slots__ = ("char", "length", "lang")

    def __init__(self, char: str, length: int, info: str) -> None:
        self.char = char
        self.length = length
        self.lang = _fence_lang(info)

    @property
    def rust(self) -> bool:
        """rustdoc 按 Rust 代码处理的块：没有语言标记，或者标记不是别的语言。"""
        return self.lang not in _NON_RUST_LANGS


def _fence_update(body: str, fence: _Fence | None) -> tuple[bool, _Fence | None]:
    """正文不在代码块里时返回 True；围栏标记本身和代码块里的行都返回 False。"""
    match = _FENCE_RE.match(body)
    if fence is None:
        if match:
            token = match.group(1)
            return False, _Fence(token[0], len(token), match.group(2))
        return True, None
    if (
        match
        and match.group(1)[0] == fence.char
        and len(match.group(1)) >= fence.length
        and not match.group(2).strip()
    ):
        return False, None
    return False, fence


def _prose_words(text: str) -> list[str]:
    """注释里可能是英文单词的词：不算带下划线的标识符、路径和方法调用的组成部分、不足两个字母的名字。"""
    plain = _COMMENT_CODE_RE.sub(" ", text)
    words: list[str] = []
    for match in _WORD_RE.finditer(plain):
        word = match.group(0)
        if "_" in word or sum(char.isalpha() for char in word) < 2:
            continue
        before = plain[max(0, match.start() - 2) : match.start()]
        after = plain[match.end() : match.end() + 2]
        if before.endswith(("::", ".")) or after.startswith(("::", "!(", "(")):
            continue
        words.append(word)
    return words


def _comment_part_is_prose(text: str, marker: str, continuation: bool) -> bool:
    """注释符号后面、没有再套别的注释的文字是不是说明。

    不算的情况：rustdoc 的特殊注释、注释掉的代码（以属性、宏调用、=> 开头，以分号或花括号结尾的语句，
    let x = …、impl …、单独一个函数调用，或者以 Rust 关键字开头而后面不成一整句话）、只有数字或符号的、
    列出来的程序输出、反引号跨了行的（这一行的代码片段不完整）。
    找不到两个英文单词时，带句末标点或者带数字的单个单词也算（Prints:、Node 0），这样列出来的程序输出
    （ready、92）不会被动；上一行的句子没写完时（continuation），哪怕只有一个词也算它的续行。
    很短的标注（UB、panics、<-- PANICS）按清单放行。
    示例里展示的文档注释的小节标题（# Safety）算说明。
    """
    if not text or _DIRECTIVE_COMMENT_RE.match(text):
        return False
    if marker != "//" and re.match(r"#{1,6} ", text):
        return True
    plain = _COMMENT_CODE_RE.sub("", text).strip()
    if (
        _CODE_START_RE.match(plain)
        or _OUTPUT_LIST_RE.match(plain)
        or _CODE_CALL_RE.match(plain)
        or _CODE_DECL_RE.match(plain)
        or _CODE_LET_RE.match(plain)
    ):
        return False
    if plain.endswith((";", "{", ");", "{}", "};")) and _CODE_BODY_RE.search(plain):
        return False
    if plain.endswith("}") and (
        _CODE_TYPE_RE.match(plain) or _CODE_KEYWORD_RE.match(plain) or _CODE_CONTROL_RE.match(plain)
    ):
        return False
    if _CODE_TYPE_RE.match(plain) and _CODE_SYMBOL_RE.search(plain):
        return False
    if _CODE_CONTROL_RE.match(plain) and _CODE_SIGNAL_RE.search(plain):
        return False
    if text.count("`") % 2:
        return False
    words = _prose_words(text)
    if len(words) >= 2 and not (_CODE_KEYWORD_RE.match(text) and len(words) < 3):
        return True
    if _CODE_KEYWORD_RE.match(text) and not continuation:
        return False
    if continuation:
        return bool(words) or bool(_CONTINUATION_END_RE.search(text))
    if bool(words) and (text[-1] in ".:!?" or any(char.isdigit() for char in text)):
        return True
    return bool(_SHORT_NOTE_RE.match(_LEADING_ARROW_RE.sub("", text)))


def _comment_is_prose(text: str, marker: str, continuation: bool = False) -> bool:
    """注释符号后面的文字是不是可以翻译的说明。"""
    text = text.strip()
    if not text:
        return False
    head, sep, tail = text.rpartition("//")
    if sep and head.strip() and tail.strip():
        # 注释掉的代码后面又跟了一个标注（let x = 1; // or、assert!(…); // panics）：代码不用翻，标注单独判断
        return _comment_part_is_prose(tail.strip(), marker, continuation) or _comment_part_is_prose(head.strip(), marker, False)
    return _comment_part_is_prose(text, marker, continuation)


def _code_block_line(body: str, fence: _Fence, state: CodeLexState, continuation: bool = False) -> tuple[bool, bool]:
    """示例代码块里的一行：更新块内的词法状态，返回（它是不是可以翻译的注释行，它是不是一句没写完的注释）。

    continuation 为真表示上一行是可以翻译的注释而且句子没写完，这一行的注释即使只有一两个词也算续行。
    """
    stripped = body.lstrip()
    if stripped.startswith("# "):
        # 隐藏行读者看不到，但它后面的代码是示例的一部分
        advance_code_lex_state(stripped[1:], state)
        return False, False
    neutral = state.neutral
    if not neutral or not fence.rust:
        advance_code_lex_state(body, state)
        return False, False
    comment = split_comment(body)
    advance_code_lex_state(body, state)
    if comment is None:
        return False, False
    eligible = _comment_is_prose(comment["text"], comment["marker"], continuation)
    return eligible, eligible and not _SENTENCE_END_RE.search(comment["text"].strip())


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
    fence_before: _Fence | None,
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
    fence: _Fence | None = None
    code_state: CodeLexState | None = None
    open_comment = False
    for line_number, line in enumerate(text.splitlines(), 1):
        opened = fence is None
        eligible, fence = _fence_update(line, fence)
        if opened and fence is not None:
            code_state = CodeLexState()
            open_comment = False
        extra: dict[str, Any] = {}
        if fence is None:
            # 代码块外面，或者这一行是围栏的结束标记
            eligible = eligible and bool(line.strip())
        elif opened:
            # 围栏的开始标记
            eligible = False
        else:
            # 示例代码块里的一行：注释行的说明文字可以翻译
            assert code_state is not None
            eligible, open_comment = _code_block_line(line, fence, code_state, open_comment)
            if eligible:
                extra["comment"] = True
        records.append(_record(relative, line_number, line, "md", eligible, **extra))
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
    fence: _Fence | None = None
    code_state: CodeLexState | None = None
    open_comment = False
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
                code_state = CodeLexState()
                open_comment = False
            fence_fresh = False
            extra: dict[str, Any] = {}
            if fence is not None and not opened:
                # 示例代码块里的一行：注释行的说明文字可以翻译，其余是代码
                if code_state is None:
                    code_state = CodeLexState()
                eligible, open_comment = _code_block_line(doc["body"], fence, code_state, open_comment)
                if eligible:
                    extra["comment"] = True
            else:
                eligible = eligible and bool(doc["body"].strip())
            records.append(_record(relative, line_number, line, "inner" if doc["marker"] == "//!" else "outer", eligible, **extra))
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
                    code_state = CodeLexState()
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
        "example_comment_lines": sum(1 for row in records if row.get("comment")),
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
