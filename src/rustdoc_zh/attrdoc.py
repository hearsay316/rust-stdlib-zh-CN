"""#[doc = …] 属性里的文档文字。

行文档注释（///）之外，rustdoc 还把 `#[doc = "…"]`、`#[cfg_attr(…, doc = "…")]`、
`#[doc = concat!("…", stringify!($t), "…")]` 这些属性里的字符串当作文档渲染。
这里负责逐行认出哪些字符串字面量是文档文字（而不是 feature 名、文件名之类的普通字符串），
以及把字符串里的转义还原成渲染出来的文字。
"""
from __future__ import annotations

import re
from dataclasses import dataclass

# 紧跟在 doc = 后面、括号里的字符串会拼成文档的宏。
# 其它宏（include_str!、env! …）的参数是文件名或变量名，不是文档。
_DOC_MACROS = frozenset({"concat", "if_8_bit"})

_RAW_STRING_START_RE = re.compile(r'(?:b|c)?r(#{0,255})"')
_NAME_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
_CHAR_LITERAL_RE = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F]{1,6}\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'")
_DOC_ASSIGN_RE = re.compile(r"\s*=(?!=)")
_MACRO_CALL_RE = re.compile(r"\s*!\s*(?=[(\[{])")
_SIMPLE_ESCAPES = {"n": "\n", "r": "\r", "t": "\t", "\\": "\\", '"': '"', "'": "'", "0": "\0"}
_ESCAPE_RE = re.compile(r"\\(u\{[0-9a-fA-F]{1,6}\}|x[0-9a-fA-F]{2}|\n|.)", re.S)
# concat!("…", stringify!($t), "…") 里夹在两段文字中间的宏输出（类型名等）用这个占位符表示：
# 前后两段文字各带半个行内代码时，占位符让它们不会被错当成同一对反引号。
MACRO_OUTPUT = "\x01"


def join_doc_fragments(texts: list[str]) -> str:
    """把同一行里 doc = 提供的几段文字拼成渲染出来的那一行，段与段之间留着宏输出的位置。"""
    return MACRO_OUTPUT.join(texts)


def unescape_string(content: str, raw: bool = False) -> str:
    """把 Rust 字符串字面量里的文字还原成渲染出来的样子。遇到 Rust 不认识的转义时抛出 ValueError。"""
    if raw:
        return content

    def replace(match: re.Match[str]) -> str:
        body = match.group(1)
        if body.startswith("u{"):
            return chr(int(body[2:-1], 16))
        if body.startswith("x"):
            return chr(int(body[1:], 16))
        if body == "\n":
            # 反斜杠加换行是“接着下一行写”，本身不产生字符
            return ""
        if body in _SIMPLE_ESCAPES:
            return _SIMPLE_ESCAPES[body]
        raise ValueError(f"字符串里有 Rust 不认识的转义：\\{body}")

    return _ESCAPE_RE.sub(replace, content)


@dataclass
class Literal:
    """一个字符串字面量：内容（转义还原之前）和内容在行里的起止位置（不含终点）。"""

    content: str
    start: int
    end: int
    raw: bool
    doc: bool


def _closing_quote(line: str, content_start: int) -> int | None:
    """从 content_start 开始找普通字符串的闭合引号；返回引号的位置，没闭合时返回 None。"""
    index = content_start
    while index < len(line):
        char = line[index]
        if char == "\\":
            index += 2
            continue
        if char == '"':
            return index
        index += 1
    return None


class AttributeDocLexer:
    """逐行跟踪一个（可能写成多行的）属性，判断其中每个字符串字面量是不是文档文字。

    规则：`doc =` 后面直接跟的字符串是文档；`doc = concat!(…)`、`doc = if_8_bit!(…)` 括号里的字符串
    （包括再往里一层的 `yes = […]`、`no = […]`）也是文档；夹在里面的其它宏（`stringify!(…)`、
    `include_str!(…)` 等）的参数不是文档。属性没写完时状态留到下一行。
    """

    def __init__(self) -> None:
        self.brackets: list[bool] = []  # 每个没闭合的括号：True 表示这一层里面的字符串是文档
        self.expect_value = False  # 刚读完 doc =，下一个字符串就是文档的值
        self.open_string: bool | None = None  # 上一行没写完的普通字符串是不是文档
        self.open_raw: tuple[int, bool] | None = None  # 上一行没写完的原始字符串：(# 的个数, 是不是文档)

    @property
    def in_string(self) -> bool:
        """上一行结束时还有没写完的字符串。"""
        return self.open_string is not None or self.open_raw is not None

    def _inside_doc(self) -> bool:
        return bool(self.brackets) and self.brackets[-1]

    def feed(self, line: str) -> list[Literal]:
        """返回这一行里的字符串字面量（按出现顺序）。"""
        literals: list[Literal] = []
        index = 0
        if self.open_raw is not None:
            hashes, doc = self.open_raw
            found = line.find('"' + "#" * hashes)
            stop = len(line) if found < 0 else found
            literals.append(Literal(line[:stop], 0, stop, True, doc))
            if found < 0:
                return literals
            self.open_raw = None
            index = found + hashes + 1
        if self.open_string is not None:
            closing = _closing_quote(line, 0)
            stop = len(line) if closing is None else closing
            literals.append(Literal(line[:stop], 0, stop, False, self.open_string))
            if closing is None:
                return literals
            self.open_string = None
            index = closing + 1

        while index < len(line):
            char = line[index]
            if char == '"':
                doc = self.expect_value or self._inside_doc()
                closing = _closing_quote(line, index + 1)
                stop = len(line) if closing is None else closing
                literals.append(Literal(line[index + 1 : stop], index + 1, stop, False, doc))
                if closing is None:
                    self.open_string = doc
                    return literals
                self.expect_value = False
                index = closing + 1
                continue
            raw = _RAW_STRING_START_RE.match(line, index)
            if raw and (index == 0 or not (line[index - 1].isalnum() or line[index - 1] == "_")):
                doc = self.expect_value or self._inside_doc()
                hashes = len(raw.group(1))
                found = line.find('"' + "#" * hashes, raw.end())
                stop = len(line) if found < 0 else found
                literals.append(Literal(line[raw.end() : stop], raw.end(), stop, True, doc))
                if found < 0:
                    self.open_raw = (hashes, doc)
                    return literals
                self.expect_value = False
                index = found + hashes + 1
                continue
            if char == "'":
                literal = _CHAR_LITERAL_RE.match(line, index)
                index = literal.end() if literal else index + 1
                self.expect_value = False
                continue
            if char == "/" and line.startswith("//", index):
                break
            name = _NAME_RE.match(line, index)
            if name:
                word = name.group(0)
                rest = line[name.end() :]
                if word == "doc":
                    assign = _DOC_ASSIGN_RE.match(rest)
                    if assign:
                        self.expect_value = True
                        index = name.end() + assign.end()
                        continue
                macro = _MACRO_CALL_RE.match(rest)
                if macro:
                    self.brackets.append(self.expect_value and word in _DOC_MACROS)
                    index = name.end() + macro.end() + 1
                    self.expect_value = False
                    continue
                self.expect_value = False
                index = name.end()
                continue
            if char in "([{":
                self.brackets.append(self._inside_doc())
            elif char in ")]}":
                if self.brackets:
                    self.brackets.pop()
            elif not char.isspace():
                self.expect_value = False
            index += 1
        return literals


def line_literals(line: str) -> list[Literal] | None:
    """单独一行里的全部字符串字面量（按出现顺序）；这一行里有没写完的字符串时返回 None。"""
    lexer = AttributeDocLexer()
    literals = lexer.feed(line)
    return None if lexer.in_string else literals


def attribute_doc_texts(line: str) -> list[str] | None:
    """单独一行属性里 `doc =` 提供的文档文字（转义已还原，每个字符串一项）。有没写完的字符串时返回 None。"""
    literals = line_literals(line)
    if literals is None:
        return None
    return [unescape_string(literal.content, literal.raw) for literal in literals if literal.doc]
