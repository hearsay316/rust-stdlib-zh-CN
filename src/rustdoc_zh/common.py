from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path, PurePosixPath
from typing import Any, Iterable

SCHEMA_VERSION = 1
DOC_LINE_RE = re.compile(r"^(?P<indent>[ \t]*)(?P<marker>///|//!)(?!/)(?P<sep>[ \t]*)(?P<body>.*)$")


class ToolError(Exception):
    """可直接展示给使用者的错误。"""


def sha256_text(value: str) -> str:
    return hashlib.sha256(value.encode("utf-8")).hexdigest()


def make_line_id(file: str, line: int, source: str) -> str:
    digest = sha256_text(f"{file}\0{line}\0{source}")[:12]
    return f"{file}:{line}:{digest}"


def parse_doc_line(value: str) -> dict[str, str] | None:
    match = DOC_LINE_RE.match(value)
    if not match:
        return None
    return {
        "indent": match.group("indent"),
        "marker": match.group("marker"),
        "sep": match.group("sep"),
        "prefix": match.group("indent") + match.group("marker") + match.group("sep"),
        "body": match.group("body"),
    }


def write_jsonl(path: Path, rows: Iterable[dict[str, Any]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as stream:
        for row in rows:
            stream.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")))
            stream.write("\n")


# 文档示例代码块里，一行代码中的注释（整行的 //、代码后面的行尾注释、示例里展示的 /// 和 //!）
_COMMENT_MARK_RE = re.compile(r"//")
_CHAR_LITERAL_RE = re.compile(r"'(?:\\.|[^\\'\n])'")
# 以原始字符串的引号结尾的前缀：r"、br"、cr"、r#"
_CODE_RAW_STRING_RE = re.compile(r"(?<![A-Za-z0-9_])(?:b|c)?r(#{0,255})\"$")


class CodeLexState:
    """示例代码块里的词法状态：没写完的字符串、原始字符串和嵌套的块注释。"""

    def __init__(self) -> None:
        self.block_depth = 0
        self.raw_hashes: int | None = None
        self.in_string = False
        self.escaped = False

    @property
    def neutral(self) -> bool:
        return self.block_depth == 0 and self.raw_hashes is None and not self.in_string


def _is_string_start(text: str, index: int) -> bool:
    """text[index] 是引号：它是不是字符串字面量的开头。标识符中间的引号不算，
    字节字符串 b"…" 和 C 字符串 c"…" 前面的 b、c 是字面量的一部分。"""
    if index == 0:
        return True
    before = text[index - 1]
    if not (before.isalnum() or before == "_"):
        return True
    return before in "bc" and (index == 1 or not (text[index - 2].isalnum() or text[index - 2] == "_"))


def advance_code_lex_state(text: str, state: CodeLexState, line_end: bool = True) -> None:
    """示例代码的一行：走到行注释为止。跨行的字符串和块注释里的 // 不是注释。

    line_end 为假时 text 只是一行的一部分，没写完的字符串保持没写完的状态。
    """
    index = 0
    while index < len(text):
        if state.block_depth:
            if text.startswith("/*", index):
                state.block_depth += 1
                index += 2
            elif text.startswith("*/", index):
                state.block_depth -= 1
                index += 2
            else:
                index += 1
            continue

        if state.raw_hashes is not None:
            closing = '"' + ("#" * state.raw_hashes)
            found = text.find(closing, index)
            if found < 0:
                return
            index = found + len(closing)
            state.raw_hashes = None
            continue

        if state.in_string:
            char = text[index]
            if state.escaped:
                state.escaped = False
            elif char == "\\":
                state.escaped = True
            elif char == '"':
                state.in_string = False
            index += 1
            continue

        if text.startswith("//", index):
            return
        if text.startswith("/*", index):
            state.block_depth = 1
            index += 2
            continue
        char = text[index]
        if char == "'":
            # 字符字面量 'a'、'\n'；不是字符字面量的单引号是生命周期，往后找
            literal = _CHAR_LITERAL_RE.match(text, index)
            if literal:
                index = literal.end()
                continue
        elif char == '"' and (_is_string_start(text, index) or _CODE_RAW_STRING_RE.search(text[: index + 1])):
            raw = _CODE_RAW_STRING_RE.search(text[: index + 1])
            if raw:
                # 原始字符串 r"…"、r#"…"#（可以带 b、c 前缀）：引号和 # 之间没有转义
                state.raw_hashes = len(raw.group(1))
                index += 1
                continue
            # 普通字符串和 C 字符串 c"…"
            state.in_string = True
            state.escaped = False
        index += 1

    if not line_end:
        return
    # 普通字符串不能跨越未转义的换行；带行续接反斜杠时继续跟踪。
    if state.in_string and not state.escaped:
        state.in_string = False
    elif state.in_string:
        state.escaped = False


def comment_start(body: str) -> int | None:
    """示例代码的一行里注释符号 // 的位置：跳过字符串、字符字面量和块注释；没有注释时返回 None。"""
    for found in _COMMENT_MARK_RE.finditer(body):
        state = CodeLexState()
        advance_code_lex_state(body[: found.start()], state, line_end=False)
        if state.neutral:
            return found.start()
    return None


def split_comment(body: str) -> dict[str, str] | None:
    """把示例代码的一行拆成：注释前面的代码、注释符号、符号后的空白、注释文字。没有注释时返回 None。

    整行都是注释时符号可以是 //、///、//!（示例里展示的文档注释）；代码后面的行尾注释只是 //。
    prefix 是注释文字之前的全部内容，译文必须原样保留。
    """
    at = comment_start(body)
    if at is None:
        return None
    length = 3 if not body[:at].strip() and body[at + 2 : at + 3] in ("/", "!") else 2
    marker = body[at : at + length]
    rest = body[at + length :]
    sep = rest[: len(rest) - len(rest.lstrip())]
    return {"code": body[:at], "marker": marker, "sep": sep, "prefix": body[: at + length] + sep, "text": rest[len(sep) :]}


def read_jsonl(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    try:
        with path.open("r", encoding="utf-8") as stream:
            for number, line in enumerate(stream, 1):
                if not line.strip():
                    continue
                try:
                    value = json.loads(line)
                except json.JSONDecodeError as exc:
                    raise ToolError(f"{path} 第 {number} 行不是有效 JSON：{exc.msg}") from exc
                if not isinstance(value, dict):
                    raise ToolError(f"{path} 第 {number} 行必须是 JSON 对象")
                rows.append(value)
    except OSError as exc:
        raise ToolError(f"无法读取 {path}：{exc}") from exc
    return rows


def safe_relative_path(value: str) -> Path:
    """验证清单路径，避免绝对路径或 .. 跳出目标目录。"""
    if "\\" in value or "\x00" in value:
        raise ToolError(f"清单里有不安全的相对路径：{value!r}")
    posix = PurePosixPath(value)
    if posix.is_absolute() or not posix.parts or any(part in ("", ".", "..") for part in posix.parts):
        raise ToolError(f"清单里有不安全的相对路径：{value!r}")
    if re.match(r"^[A-Za-z]:", value):
        raise ToolError(f"清单里不允许盘符路径：{value!r}")
    return Path(*posix.parts)


def translation_files(path: Path) -> list[Path]:
    if path.is_file():
        return [path]
    if path.is_dir():
        return sorted(path.rglob("*.jsonl"))
    raise ToolError(f"译文文件或目录不存在：{path}")


def load_translation_rows(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for file in translation_files(path):
        rows.extend(read_jsonl(file))
    return rows
