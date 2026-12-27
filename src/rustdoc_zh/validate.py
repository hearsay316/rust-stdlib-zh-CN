from __future__ import annotations

import re
from collections import Counter
from pathlib import Path
from typing import Any

from .attrdoc import AttributeDocLexer, join_doc_fragments, line_literals, unescape_string
from .common import ToolError, load_translation_rows, parse_doc_line, read_jsonl, split_comment

_INLINE_CODE_RE = re.compile(r"(?<!`)`+[^`\n]*?`+(?!`)")
# 网址只取 ASCII 字符：中文标点和文字紧跟在网址后面时不算网址的一部分
_URL_RE = re.compile(r"https?://[^\s<>\"`\]\u0080-\U0010ffff]+")
_HTML_TAG_RE = re.compile(r"</?[A-Za-z][^>]*?>")
# <code>…</code> 里面的内容是代码，和反引号里的内容一样不能翻译
_HTML_CODE_RE = re.compile(r"<code>(?:(?!</code>).)*</code>")
# 行内链接 [文字](地址 可选的"标题")。标题必须是带引号的（"…"、'…' 或 (…)，前后可以换行）才算链接；
# 像 [−4,23](in the 64-bit case) 这种写法 Markdown 不会当成链接，而是原样显示的文字，所以可以翻译。
_LINK_DEST_RE = re.compile(r"""\]\((?:<[^>]+>|[^)\s]+)(?:[ \t]+(?:"[^"]*"|'[^']*'|\([^)]*\)))?[ \t]*\)""")
_SENTENCE_PUNCTUATION = ".,;:!?"


def _trim_url(url: str) -> str:
    """去掉网址末尾属于句子的标点：.,;:!?，以及没有配对的右括号。"""
    while url and (
        url[-1] in _SENTENCE_PUNCTUATION or (url.endswith(")") and url.count("(") < url.count(")"))
    ):
        url = url[:-1]
    return url


_BACKTICK_RUN_RE = re.compile(r"`+")


def _starts_with_backtick(value: str) -> bool:
    parts = parse_doc_line(value)
    return (parts["body"] if parts else value).lstrip().startswith("`")


def _match_backticks(value: str, runs: list[re.Match[str]], open_len: int | None) -> tuple[list[tuple[int, int]], int | None]:
    """按 Markdown 的规则给反引号配对：用几个反引号打开，就要用同样多的反引号来闭合。

    返回（行内代码片段的 (起点, 终点)，这一行结束时还没闭合的反引号个数）。open_len 是这一行开头时
    没闭合的个数（None 表示没有）。跨行的片段两头也算受保护：行首接上一行代码的那一截，
    以及行尾打开后还没闭合的那一截。
    """
    spans: list[tuple[int, int]] = []
    index = 0
    if open_len is not None:
        while index < len(runs) and len(runs[index].group(0)) != open_len:
            index += 1
        if index == len(runs):
            return [(0, len(value))], open_len
        spans.append((0, runs[index].end()))
        index += 1
    while index < len(runs):
        length = len(runs[index].group(0))
        closer = index + 1
        while closer < len(runs) and len(runs[closer].group(0)) != length:
            closer += 1
        if closer == len(runs):
            spans.append((runs[index].start(), len(value)))
            return spans, length
        spans.append((runs[index].start(), runs[closer].end()))
        index = closer + 1
    return spans, None


def _code_spans(value: str, open_len: int | None = None) -> list[tuple[int, int]]:
    """取出行内代码的 (起点, 终点)；open_len 是这一行开头时上一行没闭合的反引号个数。"""
    return _match_backticks(value, list(_BACKTICK_RUN_RE.finditer(value)), open_len)[0]


def _open_after(value: str, open_len: int | None) -> int | None:
    """这一行结束时还没闭合的反引号个数。"""
    return _match_backticks(value, list(_BACKTICK_RUN_RE.finditer(value)), open_len)[1]


def _open_before(index: dict[tuple[str, int], dict[str, Any]]) -> dict[tuple[str, int], tuple[int | None, bool]]:
    """算出清单里每一行开头处的状态：(上一行没闭合的反引号个数, 上一行是否不在清单里)。

    中间隔着不在清单里的行（代码、围栏、属性）时按重新开始算；示例代码行（verbatim）在围栏里，不影响外面的配对。
    """
    result: dict[tuple[str, int], tuple[int | None, bool]] = {}
    previous: tuple[str, int] | None = None
    state: int | None = None
    for file, line in sorted(index):
        gap = previous is None or previous[0] != file or previous[1] != line - 1
        if gap:
            state = None
        result[(file, line)] = (state, gap)
        if not index[(file, line)].get("verbatim"):
            state = _open_after(str(index[(file, line)].get("source", "")), state)
        previous = (file, line)
    return result


def _protected_tokens(value: str, open_len: int | None = None) -> list[str]:
    parts = parse_doc_line(value)
    body = parts["body"] if parts else value
    offset = len(value) - len(body)
    code_spans = _code_spans(value, open_len)
    # [文字][`IPv4` address] 后半段标签里的代码和前半段重复，不重复计数；
    # 前半段没有代码的（[译文][`名字`]）标签里的代码照常计，它就是原文 [`名字`] 里那个代码段
    label_spans = []
    for match in _FULL_REFERENCE_RE.finditer(_masked_body(body)):
        label_start, label_end = match.span(1)[0] + offset, match.span(1)[1] + offset
        text_start, text_end = match.start() + offset, label_start - 2
        if any(text_start <= start and end <= text_end for start, end in code_spans):
            label_spans.append((label_start, label_end))
    tokens = [
        value[start:end].rstrip()
        for start, end in code_spans
        if not any(label_start <= start and end <= label_end for label_start, label_end in label_spans)
    ]
    for pattern in (_HTML_CODE_RE, _HTML_TAG_RE, _LINK_DEST_RE):
        tokens.extend(match.group(0) for match in pattern.finditer(value))
    tokens.extend(_trim_url(match.group(0)) for match in _URL_RE.finditer(value))
    return sorted(tokens)


_LEADING_MARK_PATTERNS: tuple[tuple[re.Pattern[str], str], ...] = (
    (re.compile(r"#{1,6}(?=[ \t]|$)"), "heading"),
    (re.compile(r"[-*+](?=[ \t]|$)"), "bullet"),
    (re.compile(r"\d{1,9}[.)](?=[ \t]|$)"), "ordered"),
)
# 链接引用定义：[标签]: 地址 可选的"标题"，并且到此行尾；[链接]: 后面还跟着整句话的不算
_REFDEF_RE = re.compile(
    r"""\[(?:`+[^`]*`+|[^\]])*\]:[ \t]*(?:<[^>]*>|[^\s]+)(?:[ \t]+(?:"[^"]*"|'[^']*'|\([^)]*\)))?[ \t]*$"""
)
# 方括号标签：[label] 或 [文字][label]，后面不是 ( 或 [ 的才是引用式链接，而不是行内链接
_REFERENCE_LABEL_RE = re.compile(r"\[[^\]]*\](?![\[(])")
# 文档测试的隐藏代码：# 后面没有空格的 ///#code，以及 ///#![...]、///#[...]（宏里拼出来的，不在围栏内）
_HIDDEN_CODE_RE = re.compile(r"#(?=\S)|#\!?\[")
_UNTRANSLATED_WORD_LIMIT = 4


_FOOTNOTE_DEFINITION_RE = re.compile(r"\[\^[^\]]*\]:")
# 引用定义的地址可以写在下一行，这一行就只有 [标签]:；但 [`foo`]: 后面跟空行或代码块时只是普通文字（上游有这种笔误），
# 所以要结合下一行判断，见 validate_translation_rows
_DEFINITION_AT_END_RE = re.compile(r"\[[^\]]*\]:[ \t]*$")
# 单独占一行、没有空白的地址：<地址> 或者一串连续字符
_DESTINATION_LINE_RE = re.compile(r"^(?:<[^>\s]*>|\S+)$")


def _markup_shape(body: str) -> tuple[str, ...]:
    """行首决定渲染结构的标记：标题层级、列表符号和序号、引用层级、表格行、脚注和链接引用定义。"""
    if _FOOTNOTE_DEFINITION_RE.match(body):
        # 脚注定义 [^名字]: 正文。正文要翻译，而中文正文没有空格，别让它看起来像链接定义
        return ("footnote",)
    for pattern, kind in _LEADING_MARK_PATTERNS:
        match = pattern.match(body)
        if match:
            return (kind, match.group(0))
    if body.startswith(">"):
        return ("quote", len(body) - len(body.lstrip(">")))
    if body.startswith("|"):
        return ("table",)
    if _REFDEF_RE.match(body):
        return ("refdef",)
    return ("text",)


# 定义行行首的 [标签]:。标签里的代码段可以夹着方括号（[`[T]`]: slice），这时代码段内部允许出现方括号
_DEFINITION_LABEL_RE = re.compile(r"^\[((?:`+[^`]*`+|[^\]])*)\]:(?=[ \t]|$)")
_CODE_ONLY_RE = re.compile(r"`+[^`]*`+")
# 反斜杠转义的方括号（\[T\]）是普通文字，不是链接；换成同样长度的占位符，算出来的位置才不变
_ESCAPED_BRACKET_RE = re.compile(r"\\[\[\]]")
_MASK = "\x00"
# 在遮住了行内代码和转义括号的文本上找方括号，所以括号里除了 ] 什么都不会有
_FULL_REFERENCE_RE = re.compile(r"\[[^\]]*\]\[([^\]]*)\]")
# [标签] 后面不是 ( 或 [ 的才是简写引用，而不是行内链接或 [文字][标签] 的前半段
_SHORTCUT_REFERENCE_RE = re.compile(r"\[([^\]]*)\](?![\[(])")


def _normalize_label(label: str) -> str:
    return " ".join(label.split()).casefold()


def _masked_body(body: str) -> str:
    """把行内代码和转义的方括号换成等长的占位符。

    代码里的方括号（`a[0]`）和 \[T\] 都不是链接语法，不遮住的话 [slices (`[T]`)] 会在代码里的那个 ] 处被截断。
    位置不变，所以找到标签的范围后可以拿回原文里取标签文字。
    """
    # 转义的方括号是两个字符，占位符也得是两个，否则后面标签的位置会往前错
    masked = list(_ESCAPED_BRACKET_RE.sub(lambda match: _MASK * (match.end() - match.start()), body))
    for start, end in _code_spans(body):
        masked[start:end] = [_MASK] * (end - start)
    return "".join(masked)


def _references(body: str) -> list[tuple[str, str, int, int]]:
    """按出现顺序列出引用式链接：(写法, 标签, 标签起点, 标签终点)。简写 [标签] 的起点和终点都是插入点。

    只有 [标签]: 地址 写全的才是定义行。只有 [标签]: 的行（地址可能在下一行，也可能只是普通文字）和
    [标签]: 后面还跟着一句话的行，在 markdown 里都不算定义，方括号里的标签照样是个链接。
    """
    definition = _REFDEF_RE.match(body)
    if definition:
        label = _DEFINITION_LABEL_RE.match(body)
        assert label is not None
        return [("definition", label.group(1), *label.span(1))]
    masked = _masked_body(body)
    found: list[tuple[str, str, int, int]] = []
    taken: list[tuple[int, int]] = []
    for match in _FULL_REFERENCE_RE.finditer(masked):
        found.append(("full", body[match.start(1) : match.end(1)], *match.span(1)))
        taken.append(match.span(0))
    for match in _SHORTCUT_REFERENCE_RE.finditer(masked):
        if any(start < match.end() and match.start() < end for start, end in taken):
            continue
        found.append(("shortcut", body[match.start(1) : match.end(1)], match.end(), match.end()))
    return sorted(found, key=lambda item: item[2])



def reference_labels(body: str) -> list[str]:
    """一行里的引用式链接标签，按出现顺序，大小写和空白已归一。"""
    return [_normalize_label(label) for _, label, _, _ in _references(body)]


def _plain_reference_labels(body: str) -> list[tuple[str, str]]:
    """含有普通文字的引用标签：(归一化标签, 标签原文)。只有行内代码的标签已由代码保护规则负责。"""
    return [
        (_normalize_label(label), label)
        for _, label, _, _ in _references(body)
        if not _CODE_ONLY_RE.fullmatch(label)
    ]


def label_mapping(pairs: list[tuple[str, str]]) -> dict[str, tuple[str, str]]:
    """从逐行对应的（原文行, 译文行）里找出被翻译的引用标签：归一化后的译文标签 -> (译文标签, 原文标签)。

    只采用能一一对应的行：原文和译文各差一个标签。同一译文标签对应到不同原文标签时弃用。
    """
    mapping: dict[str, tuple[str, str]] = {}
    conflicts: set[str] = set()
    for source, translation in pairs:
        source_parts = parse_doc_line(source)
        translated_parts = parse_doc_line(translation)
        if source_parts is None or translated_parts is None:
            continue
        expected = _plain_reference_labels(source_parts["body"])
        found = _plain_reference_labels(translated_parts["body"])
        missing = Counter(norm for norm, _ in expected) - Counter(norm for norm, _ in found)
        extra = Counter(norm for norm, _ in found) - Counter(norm for norm, _ in expected)
        if sum(missing.values()) != 1 or sum(extra.values()) != 1:
            continue
        source_label = next(text for norm, text in expected if norm in missing)
        translated_norm = next(iter(extra))
        translated_label = next(text for norm, text in found if norm == translated_norm)
        if translated_norm in mapping and mapping[translated_norm][1] != source_label:
            conflicts.add(translated_norm)
        else:
            mapping[translated_norm] = (translated_label, source_label)
    return {norm: labels for norm, labels in mapping.items() if norm not in conflicts}


def apply_label_mapping(translation: str, mapping: dict[str, tuple[str, str]]) -> str:
    """按对照表把译文里的引用标签换回原文标签；简写 [标签] 变成 [译文][原标签]。"""
    parts = parse_doc_line(translation)
    if parts is None:
        return translation
    body = parts["body"]
    pieces: list[str] = []
    last = 0
    for kind, label, start, end in _references(body):
        pieces.append(body[last:start])
        target = mapping.get(_normalize_label(label))
        if target is None:
            pieces.append(body[start:end] if kind != "shortcut" else "")
        elif kind == "shortcut":
            pieces.append(f"[{target[1]}]")
        else:
            pieces.append(target[1])
        last = end
    pieces.append(body[last:])
    return parts["prefix"] + "".join(pieces)


def undefined_reference_labels(lines: list[str]) -> set[str]:
    """一组文档行里被引用却没有定义的引用标签（已归一）。"""
    defined: set[str] = set()
    used: set[str] = set()
    for line in lines:
        parts = parse_doc_line(line)
        if parts is None:
            continue
        for kind, label, _, _ in _references(parts["body"]):
            (defined if kind == "definition" else used).add(_normalize_label(label))
    return used - defined


def _row_body(row: dict[str, Any] | None) -> str | None:
    """清单条目的文档正文（去掉 ///、//! 或者 .md 的缩进）；不是文档行时返回 None。"""
    if row is None or not isinstance(row.get("source"), str):
        return None
    parts = _markdown_parts(row["source"]) if row.get("kind") == "md" else parse_doc_line(row["source"])
    return parts["body"] if parts is not None else None


def _translation_body(translation: str | None, kind: str | None) -> str | None:
    """译文的正文；译文不在本批里时返回 None。"""
    if translation is None:
        return None
    parts = _markdown_parts(translation) if kind == "md" else parse_doc_line(translation)
    return parts["body"] if parts is not None else None


def _neighbor_rows(prose_lines: dict[tuple[str, int], dict[str, Any]], row: dict[str, Any]) -> tuple[dict[str, Any] | None, dict[str, Any] | None]:
    """同一文件里紧挨着的上一行、下一行文档条目（写法相同：都是 ///、//! 或 .md）。"""
    line, file = row.get("line"), row.get("file")
    if not isinstance(line, int) or not isinstance(file, str):
        return None, None
    neighbors = []
    for other in (line - 1, line + 1):
        neighbor = prose_lines.get((file, other))
        neighbors.append(neighbor if neighbor and neighbor.get("kind") == row.get("kind") else None)
    return neighbors[0], neighbors[1]


def _strip_label_backticks(label: str) -> str:
    return label.strip("`") if _CODE_ONLY_RE.fullmatch(label) else label


def _link_labels(body: str) -> tuple[Counter[str], dict[str, str]]:
    """正文里引用式链接的标签：归一化后的计数，以及每个标签拿来显示用的原文。不算定义行和脚注。

    整个标签就是一个代码段的（[`名字`]）去掉反引号再算：rustdoc 取反引号之间的文字当条目路径去找，
    [`名字`]、[名字]、[译文][`名字`] 指向的是同一个地方。
    """
    labels: Counter[str] = Counter()
    displays: dict[str, str] = {}
    for kind, label, _, _ in _references(body):
        if kind == "definition" or label.startswith("^"):
            continue
        norm = _normalize_label(_strip_label_backticks(label))
        labels[norm] += 1
        displays.setdefault(norm, label)
    return labels, displays


def _reference_label_error(
    source_body: str,
    translated_body: str,
    source_neighbors: tuple[str | None, str | None],
    neighbor_translations: tuple[str | None, str | None],
) -> str | None:
    """原文这一行里引用式链接的标签，译文里都得还在用：少了是链接丢了，多出来的是译文新加的链接。

    标签在文件里定义过的（[标签]: 地址），换了标签就找不到定义；没定义过的（包括 [`名字`]）rustdoc 会把标签
    直接当作条目的路径去找，翻译了就对不上条目。所以要显示译文得写成 [译文][原标签]。
    渲染时段落内的换行只是空格，译文可以把链接挪到相邻一行：相邻行的译文在本批里时，两行拼起来对得上就算过。
    挪得再远的（隔了一行）由 _paragraph_label_error 按整段合计来放行。
    source_neighbors 是相邻两行的原文正文；neighbor_translations 是它们的译文正文，不在本批里时为 None。
    """
    source_windows = [(source_body, translated_body)]
    before_source, after_source = source_neighbors
    before_translation, after_translation = neighbor_translations
    has_before = before_source is not None and before_translation is not None
    has_after = after_source is not None and after_translation is not None
    if has_before:
        source_windows.append((before_source + " " + source_body, before_translation + " " + translated_body))
    if has_after:
        source_windows.append((source_body + " " + after_source, translated_body + " " + after_translation))
    if has_before and has_after:
        # 链接的文字可以拆在三行里，标签落在中间那一行的开头或结尾
        source_windows.append(
            (
                before_source + " " + source_body + " " + after_source,
                before_translation + " " + translated_body + " " + after_translation,
            )
        )
    # 相邻行的译文在本批里时只看拼起来的行：单看一行的话，拆在两行里的标签看不出来
    windows = source_windows[1:] or source_windows
    best: tuple[Counter[str], Counter[str], dict[str, str], dict[str, str]] | None = None
    for source_text, translated_text in windows:
        difference = _label_difference(source_text, translated_text)
        if difference is None:
            return None
        missing, extra = difference
        if best is None or len(missing) + len(extra) < len(best[0]) + len(best[1]):
            best = (missing, extra, _link_labels(source_text)[1], _link_labels(translated_text)[1])
    assert best is not None
    return _label_error_message(*best)


def _label_difference(source_text: str, translated_text: str) -> tuple[Counter[str], Counter[str]] | None:
    """原文比译文多出来的标签，和译文比原文多出来的标签；两边的标签一样时返回 None。"""
    expected, _ = _link_labels(source_text)
    found, _ = _link_labels(translated_text)
    if expected == found:
        return None
    repaired: Counter[str] = Counter()
    for label, count in expected.items():
        repaired[_deemphasized(label)] += count
    if repaired != expected and repaired == found:
        # 上游把强调符号写进了标签里（[*"unstable sort"*] 和文件里的定义 ["unstable sort"] 对不上，链接是坏的）。
        # 译文把标签两端的 * 去掉是修正，不算改了标签
        return None
    return expected - found, found - expected


def _deemphasized(label: str) -> str:
    if len(label) > 2 and label.startswith("*") and label.endswith("*"):
        return label[1:-1]
    return label


def _label_error_message(
    missing: Counter[str], extra: Counter[str], source_displays: dict[str, str], translated_displays: dict[str, str]
) -> str | None:
    if missing:
        label = source_displays.get(next(iter(missing)), "")
        return f"引用式链接的标签必须保留，要显示译文就写成 [译文][{label}]"
    label = translated_displays.get(next(iter(extra)), "")
    return f"译文多出了原文没有的方括号链接 [{label}]：rustdoc 会把它当成链接去找条目，普通文字里的方括号要写成 \\[…\\]"


def _paragraph_rows(prose_lines: dict[tuple[str, int], dict[str, Any]], row: dict[str, Any]) -> list[dict[str, Any]]:
    """同一段里的全部文档条目（含本行）：同一文件、写法相同、行号连续，到空行或代码为止。"""
    line, file = row.get("line"), row.get("file")
    if not isinstance(line, int) or not isinstance(file, str):
        return [row]
    kind = row.get("kind")
    paragraph = [row]
    for step in (-1, 1):
        current = line + step
        while True:
            other = prose_lines.get((file, current))
            if not other or other.get("kind") != kind:
                break
            paragraph.append(other)
            current += step
    paragraph.sort(key=lambda member: member.get("line"))
    return paragraph


def _paragraph_label_error(
    prose_lines: dict[tuple[str, int], dict[str, Any]], row: dict[str, Any], translations: dict[str, str]
) -> tuple[bool, str | None]:
    """整段合计：原文这一段里引用式链接的标签，译文的同一段里都得还在，挪到段内别的行也算保留。

    返回（能不能合计， 不一致时的说明）。段里有还没译出来的行时合计不了，这时按逐行的结果办。
    """
    paragraph = _paragraph_rows(prose_lines, row)
    translated_bodies = []
    for member in paragraph:
        body = _translation_body(translations.get(member.get("id")), member.get("kind"))
        if body is None:
            return False, None
        translated_bodies.append(body)
    source_text = " ".join(_row_body(member) or "" for member in paragraph)
    translated_text = " ".join(translated_bodies)
    difference = _label_difference(source_text, translated_text)
    if difference is None:
        return True, None
    _, source_displays = _link_labels(source_text)
    _, translated_displays = _link_labels(translated_text)
    return True, _label_error_message(*difference, source_displays, translated_displays)


def _plain_words(value: str) -> list[str]:
    """去掉受保护片段和引用式链接标签后，长度至少为 3 的英文单词。"""
    plain = value
    for pattern in (_INLINE_CODE_RE, _HTML_CODE_RE, _URL_RE, _HTML_TAG_RE, _LINK_DEST_RE, _REFERENCE_LABEL_RE):
        plain = pattern.sub(" ", plain)
    return re.findall(r"[A-Za-z]{3,}", plain)


def _markdown_parts(value: str) -> dict[str, str]:
    """Markdown 文档行（include_str! 引入的 .md 文件）：行首空白是缩进，属于列表、代码块的结构，其余是正文。"""
    indent = re.match(r"[ \t]*", value).group(0)
    return {"prefix": indent, "body": value[len(indent) :]}


# 注释里不带反引号的代码：带下划线的名字（size_of）和路径（mem::swap）
_COMMENT_IDENTIFIER_RE = re.compile(r"\b[A-Za-z_][A-Za-z0-9_]*(?:_[A-Za-z0-9_]+|::[A-Za-z_][A-Za-z0-9_]*)")


def _comment_tokens(text: str) -> list[str]:
    """注释文字里必须原样保留的部分：行内代码、网址、尖括号里的类型、带下划线的名字和路径。"""
    return _protected_tokens(text) + _COMMENT_IDENTIFIER_RE.findall(text)


def _comment_errors(source_body: str, translated_body: str, identifier: str) -> list[str]:
    """示例代码里注释行的译文：注释符号和它前面的代码、缩进都必须原样保留，只能翻译注释文字。"""
    source_comment = split_comment(source_body)
    translated_comment = split_comment(translated_body)
    if source_comment is None or translated_comment is None or translated_comment["prefix"] != source_comment["prefix"]:
        return [f"译文改动了示例注释：注释符号、它前面的代码和缩进必须原样保留，只翻译注释文字：{identifier}"]
    source_text = source_comment["text"].strip()
    translated_text = translated_comment["text"].strip()
    if not translated_text:
        return [f"译文不能为空：{identifier}"]
    if Counter(_comment_tokens(source_text)) != Counter(_comment_tokens(translated_text)):
        return [f"译文改动了注释里的代码、网址或类型名：{identifier}"]
    if translated_text == source_text and len(_plain_words(source_text)) >= _UNTRANSLATED_WORD_LIMIT:
        return [f"译文与原文完全相同，疑似没有翻译：{identifier}"]
    return []


def _attr_parts(line: str) -> tuple[str, list[str]] | None:
    """把属性行拆成（骨架, 各字符串还原转义后的文字）。

    骨架是去掉字符串内容之后的样子，所以译文必须保持属性的结构、字符串的个数和写法不变。
    字符串里有 Rust 不认识的转义时抛出 ValueError；有没写完的字符串时返回 None。
    """
    literals = line_literals(line)
    if literals is None:
        return None
    pieces: list[str] = []
    texts: list[str] = []
    last = 0
    for literal in literals:
        pieces.append(line[last : literal.start])
        pieces.append("\x00")
        last = literal.end
        texts.append(unescape_string(literal.content, literal.raw))
    # 最后一个字符串之后的部分（闭合的括号、行尾注释）也属于骨架
    return "".join(pieces) + line[last:], texts


def _attr_open_before(attr_rows: dict[tuple[str, int], dict[str, Any]]) -> dict[tuple[str, int], int | None]:
    """多行属性（concat!(…) 换行写）里，每一行文档文字开头处，同一属性前面各行还没闭合的反引号个数。

    不在多行属性里的属性行开头处总是 None。字符串没写完的行不参与配对。
    """
    result: dict[tuple[str, int], int | None] = {}
    state: int | None = None
    unfinished = False  # 上一行结束时，这个属性还没写完
    previous: tuple[str, int] | None = None
    lexer: AttributeDocLexer | None = None
    for file, line in sorted(attr_rows):
        row = attr_rows[(file, line)]
        if not unfinished or previous != (file, line - 1):
            state = None
            lexer = AttributeDocLexer()
        result[(file, line)] = state
        source = str(row.get("source", ""))
        parts = _attr_parts(source)
        if parts is not None and unfinished:
            literals = parts[1]
            numbers = row.get("doc_literals")
            if not isinstance(numbers, list):
                numbers = [number for number, literal in enumerate(line_literals(source) or []) if literal.doc]
            state = _open_after(join_doc_fragments([literals[number] for number in numbers]), state)
        assert lexer is not None
        lexer.feed(source)
        unfinished = bool(lexer.brackets) or lexer.in_string
        previous = (file, line)
    return result


def _validate_attr_row(
    source: str, translation: str, doc_literals: Any, identifier: str, open_len: int | None = None
) -> tuple[list[str], bool]:
    """校验 #[doc = …] 属性行的译文。返回（错误列表, 译文是否可用）。

    只允许改动 doc = 提供的文档字符串；feature 名、文件名这些普通字符串，以及字符串以外的部分都必须原样保留。
    文档文字还要满足 /// 行的规则：行内代码、链接、HTML 标记不变，标题和列表标记不变。
    open_len 是同一个多行属性里，前面各行还没闭合的反引号个数。
    """
    if "\n" in translation or "\r" in translation:
        return [f"一个源行只能对应一个译文行：{identifier}"], False
    source_parts = _attr_parts(source)
    if source_parts is None:
        return [f"原文里有跨行的字符串，不能翻译这一行：{identifier}"], False
    source_skeleton, source_texts = source_parts
    try:
        translated_parts = _attr_parts(translation)
    except ValueError as exc:
        return [f"{exc}：{identifier}"], False
    if translated_parts is None:
        return ["译文里的字符串没有写完：" + identifier], False
    translated_skeleton, translated_texts = translated_parts
    if translated_skeleton != source_skeleton or len(translated_texts) != len(source_texts):
        return [f"译文改动了属性里字符串以外的部分，或者增减了字符串：{identifier}"], False
    if not isinstance(doc_literals, list):
        doc_literals = [number for number, literal in enumerate(line_literals(source) or []) if literal.doc]
    errors: list[str] = []
    for number, (expected, found) in enumerate(zip(source_texts, translated_texts)):
        if number not in doc_literals and expected != found:
            errors.append(f"译文改动了不属于文档的字符串（feature 名、文件名等）：{identifier}")
    source_fragments = [source_texts[number] for number in doc_literals]
    translated_fragments = [translated_texts[number] for number in doc_literals]
    for expected, found in zip(source_fragments, translated_fragments):
        # 片段之间夹着 stringify!($t) 这样的宏，行内代码和换行不能跨过去
        if _BACKTICK_RUN_RE.findall(expected) != _BACKTICK_RUN_RE.findall(found) or expected.count("\n") != found.count("\n"):
            errors.append(f"译文把行内代码或换行挪到了别的字符串片段里：{identifier}")
            break
        if any(
            Counter(match.group(0) for match in pattern.finditer(expected)) != Counter(match.group(0) for match in pattern.finditer(found))
            for pattern in (_HTML_CODE_RE, _HTML_TAG_RE, _LINK_DEST_RE)
        ):
            errors.append(f"译文改动了行内代码、链接、网址或 HTML 标记：{identifier}")
            break
    if errors:
        return errors, False
    source_text = join_doc_fragments(source_fragments)
    translated_text = join_doc_fragments(translated_fragments)
    if not translated_text.strip():
        return [f"译文不能为空：{identifier}"], False
    if any(
        _markup_shape(expected.strip()) != _markup_shape(found.strip())
        for expected, found in zip(source_text.split("\n"), translated_text.split("\n"))
    ):
        return [f"译文改动了行首的标题、列表、引用或链接定义标记：{identifier}"], False
    if any(
        _markup_shape(expected.strip()) == ("refdef",) and expected.strip() != found.strip()
        for expected, found in zip(source_text.split("\n"), translated_text.split("\n"))
    ):
        return [f"链接引用定义必须原样保留：{identifier}"], False
    if _protected_tokens(source_text, open_len) != _protected_tokens(translated_text, open_len):
        return [f"译文改动了行内代码、链接、网址或 HTML 标记：{identifier}"], False
    label_error = _reference_label_error(source_text, translated_text, (None, None), (None, None))
    if label_error:
        return [f"{label_error}：{identifier}"], False

    if translated_text == source_text and len(_plain_words(source_text)) >= _UNTRANSLATED_WORD_LIMIT:
        return [f"译文与原文完全相同，疑似没有翻译：{identifier}"], False
    return [], True


def validate_translation_rows(
    by_id: dict[str, dict[str, Any]],
    rows: list[dict[str, Any]],
    expected_ids: list[str] | None = None,
    context: dict[str, str] | None = None,
) -> tuple[dict[str, str], list[str]]:
    """校验一批译文。context 是别的批次里已有译文的对照表（编号 -> 译文），只用来把相邻行的译文拼起来看
    （一个段落可能被切在两个批次里）；本批的译文优先，context 里的条目不算已提供。"""
    supplied: dict[str, str] = {}
    errors: list[str] = []
    seen_ids: list[str] = []
    eligible_lines = {
        (row.get("file"), row.get("line")): row
        for row in by_id.values()
        if row.get("eligible") and isinstance(row.get("file"), str) and isinstance(row.get("line"), int)
    }
    # 跨行的行内代码只在连续的文档行之间配对；属性行自成一体，不打乱前后的配对；
    # 示例代码里的注释行在代码块里面，也不参与
    prose_lines = {
        key: row for key, row in eligible_lines.items() if row.get("kind") != "attr" and not row.get("comment")
    }
    open_before = _open_before(prose_lines)
    # 多行属性内部，行内代码可以跨行
    attr_open = _attr_open_before(
        {
            (row["file"], row["line"]): row
            for row in by_id.values()
            if row.get("kind") == "attr" and isinstance(row.get("file"), str) and isinstance(row.get("line"), int)
        }
    )
    # 相邻行的译文：链接可以挪到相邻一行，检查引用标签时要把相邻两行拼起来看
    translations_by_id: dict[str, str] = {}
    for row in rows:
        if isinstance(row.get("id"), str) and isinstance(row.get("translation"), str) and row["id"] not in translations_by_id:
            translations_by_id[row["id"]] = row["translation"]
    neighbors_translations = {**(context or {}), **translations_by_id}
    for row in rows:
        identifier = row.get("id")
        translation = row.get("translation")
        if not isinstance(identifier, str) or not isinstance(translation, str):
            errors.append("译文行必须包含字符串 id 和 translation")
            continue
        seen_ids.append(identifier)
        if set(row) != {"id", "translation"}:
            errors.append(f"译文条目只能包含 id 和 translation：{identifier}")
            continue
        if identifier not in by_id:
            errors.append(f"未知条目编号：{identifier}")
            continue
        if identifier in supplied:
            errors.append(f"重复译文编号：{identifier}")
            continue
        source_row = by_id[identifier]
        if not source_row.get("eligible"):
            errors.append(f"条目不应翻译（代码或空行）：{identifier}")
            continue
        source = source_row.get("source", "")
        if source_row.get("kind") == "attr":
            attr_errors, accepted = _validate_attr_row(
                source,
                translation,
                source_row.get("doc_literals"),
                identifier,
                attr_open.get((source_row.get("file"), source_row.get("line"))),
            )
            errors.extend(attr_errors)
            if accepted:
                supplied[identifier] = translation
            continue
        if source_row.get("kind") == "md":
            source_parts = _markdown_parts(source)
            translated_parts = _markdown_parts(translation)
            if translated_parts["prefix"] != source_parts["prefix"]:
                errors.append(f"译文改动了行首的缩进：{identifier}")
                continue
        else:
            source_parts = parse_doc_line(source)
            translated_parts = parse_doc_line(translation)
            if source_parts is None or translated_parts is None:
                errors.append(f"译文必须保留 /// 或 //! 注释形式：{identifier}")
                continue
            if translated_parts["prefix"] != source_parts["prefix"]:
                errors.append(f"译文改动了注释标记或缩进：{identifier}")
                continue
        if "\n" in translation or "\r" in translation:
            errors.append(f"一个源行只能对应一个译文行：{identifier}")
            continue
        if not translated_parts["body"].strip():
            errors.append(f"译文不能为空：{identifier}")
            continue
        if source_row.get("verbatim"):
            # 旧清单生成时，由 cfg_attr(doc = "```") 开启的示例里的代码行被误算成可翻译文本；
            # 批次已定稿，所以这些行只能原样保留，也不再按“疑似没有翻译”处理。
            if translated_parts["body"].strip() != source_parts["body"].strip():
                errors.append(f"这一行是示例代码，必须原样保留：{identifier}")
            else:
                supplied[identifier] = translation
            continue
        if source_row.get("comment"):
            # 示例代码里的注释行：只能翻译注释文字，注释符号和前面的代码原样保留
            comment_errors = _comment_errors(source_parts["body"], translated_parts["body"], identifier)
            errors.extend(comment_errors)
            if not comment_errors:
                supplied[identifier] = translation
            continue
        shape = _markup_shape(source_parts["body"])
        if shape != _markup_shape(translated_parts["body"]):
            errors.append(f"译文改动了行首的标题、列表、引用或链接定义标记：{identifier}")
            continue
        if shape == ("refdef",) and translated_parts["body"].strip() != source_parts["body"].strip():
            # 链接引用定义的地址和提示文字会原样写进 HTML，多一个逗号链接就打不开了；标签要和使用处一致，也不能翻译
            errors.append(f"链接引用定义必须原样保留：{identifier}")
            continue
        if (
            shape != ("refdef",)
            and not _HIDDEN_CODE_RE.match(source_parts["body"])
            and re.search(r"\s", source_parts["body"].strip())
            and translated_parts["body"].strip() == source_parts["body"].strip()
            and len(_plain_words(source_parts["body"])) >= _UNTRANSLATED_WORD_LIMIT
        ):
            errors.append(f"译文与原文完全相同，疑似没有翻译：{identifier}")
            continue
        # 以 ] 开头的行只在接续上一行拆开的链接时才说得通，所以原文这一行自己也得有接上的右方括号
        if translated_parts["body"].lstrip().startswith("]") and not re.search(r"\][(\[]", source_parts["body"]):
            errors.append(f"译文以没有配对的 ] 开头：{identifier}")
            continue
        neighbors = _neighbor_rows(prose_lines, source_row)
        # 链接引用定义可以把地址写在下一行，这时这一行只有 [标签]:、下一行只有地址；两行都得原样保留
        definition_at_end = shape == ("text",) and _DEFINITION_AT_END_RE.fullmatch(source_parts["body"])
        destination_line = shape == ("text",) and _DESTINATION_LINE_RE.fullmatch(source_parts["body"].strip())
        if definition_at_end and _row_body(neighbors[1]) is not None and _DESTINATION_LINE_RE.match(_row_body(neighbors[1]).strip()):
            definition_line = True
        elif destination_line and _row_body(neighbors[0]) is not None and _DEFINITION_AT_END_RE.fullmatch(_row_body(neighbors[0])):
            definition_line = True
        else:
            definition_line = False
        if definition_line and translated_parts["body"] != source_parts["body"]:
            errors.append(f"链接引用定义必须原样保留：{identifier}")
            continue
        neighbor_translations = tuple(
            _translation_body(neighbors_translations.get(neighbor["id"]) if neighbor else None, source_row.get("kind"))
            for neighbor in neighbors
        )
        label_error = _reference_label_error(
            source_parts["body"],
            translated_parts["body"],
            tuple(_row_body(neighbor) for neighbor in neighbors),
            neighbor_translations,
        )
        if label_error:
            # 链接挪到段落里隔了一行的位置也算保留：整段合计对得上就行
            checked, paragraph_error = _paragraph_label_error(prose_lines, source_row, neighbors_translations)
            if not checked:
                errors.append(f"{label_error}：{identifier}")
                continue
            if paragraph_error:
                errors.append(f"{paragraph_error}（按整段合计）：{identifier}")
                continue

        open_len, gap = open_before.get((source_row.get("file"), source_row.get("line")), (None, False))
        source_tokens = [_protected_tokens(source, open_len)]
        translated_tokens = [_protected_tokens(translation, open_len)]
        source_runs = _BACKTICK_RUN_RE.findall(source)
        if open_len is None and gap and len(source_runs) % 2 == 1 and _starts_with_backtick(source):
            # 上一行不在清单里（多半是 #[doc = …] 属性行），本行开头的反引号也可能是在闭合属性行里的代码。
            # 两种理解各算一遍，原文和译文在其中有同一种理解下对得上就行。
            source_tokens.append(_protected_tokens(source, len(source_runs[0])))
            translated_tokens.append(_protected_tokens(translation, len(source_runs[0])))
        if not any(Counter(expected) == Counter(found) for expected, found in zip(source_tokens, translated_tokens)):
            errors.append(f"译文改动了行内代码、链接、网址或 HTML 标记：{identifier}")
            continue
        if source_row.get("source_sha256"):
            import hashlib

            digest = hashlib.sha256(source.encode("utf-8")).hexdigest()
            if digest != source_row["source_sha256"]:
                errors.append(f"清单源文指纹不一致：{identifier}")
                continue
        supplied[identifier] = translation

    if expected_ids is not None and seen_ids != expected_ids:
        errors.append("译文 ID 与输入批次不完全一致（缺漏、重复或顺序变化）")
    return supplied, errors


def validate_translations(catalog_path: Path, translation_path: Path, require_all: bool = True) -> tuple[dict[str, str], list[str]]:
    catalog = read_jsonl(catalog_path)
    by_id = {row.get("id"): row for row in catalog}
    if len(by_id) != len(catalog):
        raise ToolError("翻译清单有重复编号，请重新运行 extract")

    supplied, errors = validate_translation_rows(by_id, load_translation_rows(translation_path))
    eligible = {row["id"] for row in catalog if row.get("eligible")}
    missing = sorted(eligible - supplied.keys())
    if require_all and missing:
        errors.append(f"还有 {len(missing)} 条译文未提供（例如：{missing[0]}）")
    if errors:
        raise ToolError("译文校验未通过：\n- " + "\n- ".join(errors[:50]))
    return supplied, [f"可翻译条目：{len(eligible)}", f"已提供译文：{len(supplied)}"]
