from __future__ import annotations

import re
from collections import defaultdict
from pathlib import Path
from typing import Any

from .attrdoc import attribute_doc_texts
from .common import ToolError, read_jsonl, safe_relative_path
from .validate import validate_translations

# rustdoc 给文档小节标题生成 id 的规则（见 rustc 源码 src/librustdoc/html/markdown.rs 里的
# slugify、IdMap::derive 和 is_default_id）：字母、数字、`-`、`_` 保留（ASCII 字母转小写），
# ASCII 空白变成 `-`，其余字符去掉；同一个页面里重复的 id 依次变成 -1、-2；
# 和 rustdoc 自己生成的页面元素重名的 id 第一次出现就加 -1。
_DEFAULT_IDS = frozenset(
    """help settings not-displayed alternative-display search crate-search crate-search-div
    themeStyle settings-menu help-button sidebar-button main-content toggle-all-docs all-types
    default-settings sidebar-vars copy-path rustdoc-toc rustdoc-modnav fields variants
    implementors-list synthetic-implementors-list foreign-impls implementations
    trait-implementations synthetic-implementations blanket-implementations required-associated-types
    provided-associated-types provided-associated-consts required-associated-consts required-methods
    provided-methods dyn-compatibility implementors synthetic-implementors implementations-list
    trait-implementations-list synthetic-implementations-list blanket-implementations-list
    deref-methods layout aliased-type""".split()
)
# rustdoc 在模块页面的条目列表前生成的小节标题的 id（html/render/mod.rs 里 Section::id）。
# 模块文档里若有同名标题：英文版里标题拿走不带后缀的 id，小节顺延成 -1，文档里写的 #functions-1 这类链接指向小节；
# 中文标题的 id 变成中文后，小节拿回不带后缀的 id，这时若再给标题补上不带后缀的锚点，侧边栏的小节链接会跳到标题上。
_MODULE_SECTIONS = frozenset(
    """reexports modules structs unions enums functions types statics constants traits macros
    primitives foreign-types keywords attribute-docs attributes derives trait-aliases""".split()
)
# 模块源文件里顶格的条目以这些关键字开头；有这一类条目（或者有原样转出的条目）时，rustdoc 才会渲染同名小节
_SECTION_KEYWORDS = {
    "reexports": (),
    "modules": ("mod",),
    "structs": ("struct",),
    "unions": ("union",),
    "enums": ("enum",),
    "functions": ("fn",),
    "types": ("type",),
    "statics": ("static",),
    "constants": ("const",),
    "traits": ("trait",),
    "macros": ("macro_rules!",),
}
_ITEM_TOKEN_RE = re.compile(r"[A-Za-z_]\w*!?")
_ITEM_MODIFIERS = frozenset("pub unsafe async default extern".split())
_TOKEN_SKIP = frozenset("crate super self in".split())


def _item_keyword(stripped: str) -> str | None:
    """条目行开头的种类关键字（fn、struct、use、macro_rules!……），跳过 pub、unsafe 这类修饰符。"""
    tokens = _ITEM_TOKEN_RE.findall(stripped[:80])
    skip_next = False
    for index, token in enumerate(tokens):
        if skip_next:
            skip_next = False
            continue
        if token in _TOKEN_SKIP or token in _ITEM_MODIFIERS:
            # extern "C" fn：extern 后面的调用约定字符串也跳过
            skip_next = token == "extern"
            continue
        # const fn、const unsafe fn、const extern "C" fn 里的 const 是修饰符，不是常量
        if token == "const" and "fn" in tokens[index + 1 : index + 4]:
            continue
        return token
    return None


def _module_has_section(lines: list[str], identifier: str) -> bool:
    """模块源文件里有没有可能让 rustdoc 渲染出同名小节的条目：只看顶格条目的种类，转出（use）算不确定。"""
    keywords = _SECTION_KEYWORDS.get(identifier, ())
    for line in lines:
        stripped = line.strip()
        if not stripped or line[:1] in (" ", "\t") or stripped.startswith(("#", "/", "}", ")", "!", "*")):
            continue
        keyword = _item_keyword(stripped)
        if keyword == "use" or keyword in keywords:
            return True
    return False
_DOC_LINE_RE = re.compile(r"^(\s*(?://[/!]))\s?(.*)$")
_HEADING_RE = re.compile(r"^(#{1,6}) (.*?)\s*$")
_FENCE_RE = re.compile(r"^(`{3,}|~{3,})")
# `#[doc = "…"]`、`#[cfg_attr(…, doc = "…")]` 这类属性行也是文档的一部分，不算文档块的结束
_ATTR_LINE_RE = re.compile(r"^\s*#\[")
# 写成多行的属性里带 doc = 的续行
_DOC_ATTR_RE = re.compile(r'doc\s*=\s*"')


def _doc_literal_pairs(attr_body: str, source_line: str | None) -> list[tuple[str, str | None]]:
    """属性行里 doc = 提供的文档文字，按行拆开：(译文行, 对应的原文行或 None)。

    原文行用来算标题的英文 id；译文和原文的字符串片段对不上时，退回到不带原文。
    """
    texts = attribute_doc_texts(attr_body) or []
    source_texts = attribute_doc_texts(source_line) if source_line is not None else None
    pairs: list[tuple[str, str | None]] = []
    for number, text in enumerate(texts):
        lines = text.split("\n")
        source_lines = source_texts[number].split("\n") if source_texts and len(source_texts) == len(texts) else None
        if source_lines is not None and len(source_lines) == len(lines):
            pairs.extend(zip(lines, source_lines))
        else:
            pairs.extend((line, None) for line in lines)
    return pairs


def _slugify(text: str) -> str:
    out: list[str] = []
    for ch in text:
        if ch.isalnum() or ch in "-_":
            out.append(ch.lower() if ch.isascii() else ch)
        elif ch.isascii() and ch.isspace():
            out.append("-")
    return "".join(out)


class _IdMap:
    """和 rustdoc 的 IdMap::derive 一样给重复的 id 编号。"""

    def __init__(self) -> None:
        self.map: dict[str, int] = {}

    def derive(self, candidate: str) -> str:
        count = self.map.get(candidate)
        if count is None:
            identifier = f"{candidate}-1" if candidate in _DEFAULT_IDS else candidate
            if candidate in _DEFAULT_IDS:
                self.map[candidate] = 2
        else:
            identifier = f"{candidate}-{count}"
            self.map[candidate] = count + 1
        self.map[identifier] = 1
        return identifier


def add_heading_anchors(lines: list[str], translated: dict[int, str], markdown: bool = False) -> int:
    """给译文里改过文字的小节标题补上英文标题对应的显式锚点，例如 `<a id="safety"></a>`。

    原文里 `[Safety](#safety)` 这类页内链接的目标是按英文标题生成的 id；标题译成中文后 id 也变了，
    链接会失效。rustdoc 会把 `<a id="…"></a>` 原样输出到 HTML，所以把它放在标题文字前面，
    新旧两种链接都能用。`translated` 是“行号（从 0 开始）→ 原文行”。返回补了锚点的标题数。

    markdown 为真时，lines 是 include_str! 引入的整个 .md 文档：每一行都是文档，不分文档块。
    """
    added = 0
    id_map = _IdMap()
    fence: tuple[str, int] | None = None
    # 当前文档块是 //! 模块文档（"!"）还是 /// 条目文档（"/"）
    doc_kind: str | None = None
    in_block_comment = False
    index = 0
    while index < len(lines):
        ending, body = _split_ending(lines[index])
        if markdown:
            fragments: list[tuple[str, str | None, tuple[int, str, str, str]]] = [
                (body.strip(), _stripped(translated.get(index), True), (index, body, ending, "md"))
            ]
        else:
            match = _DOC_LINE_RE.match(body)
            if match is not None:
                if doc_kind != match.group(1)[-1]:
                    # 模块文档（//!）和紧随其后的条目文档（///）是两份文档
                    id_map, fence, doc_kind = _IdMap(), None, match.group(1)[-1]
                # 文档注释行：第一段文字可能就是译文
                fragments = [(match.group(2).strip(), _stripped(translated.get(index), False), (index, body, ending, "doc"))]
            elif _ATTR_LINE_RE.match(body) or _DOC_ATTR_RE.search(body):
                # 连续几行属性里的 doc = "…" 属于同一份文档。cfg_attr 常成对出现、只会生效一个，
                # 例如一行写 "```ignore"、另一行写 "```"，所以这段属性里的围栏标记只按一次开或关算。
                fragments = []
                fence_markers: list[str] = []
                while index < len(lines):
                    attr_ending, attr_body = _split_ending(lines[index])
                    if not (_ATTR_LINE_RE.match(attr_body) or _DOC_ATTR_RE.search(attr_body)):
                        break
                    for text, source in _doc_literal_pairs(attr_body, translated.get(index)):
                        text = text.strip()
                        if _FENCE_RE.match(text):
                            fence_markers.append(text)
                        else:
                            fragments.append((text, source.strip() if source is not None else None, (index, attr_body, attr_ending, "attr")))
                    index += 1
                if fence_markers:
                    if fence is None:
                        marker = _FENCE_RE.match(fence_markers[0]).group(1)
                        fence = (marker[0], len(marker))
                    else:
                        fence = None
                index -= 1
            else:
                stripped = body.strip()
                if in_block_comment:
                    in_block_comment = "*/" not in body
                elif stripped.startswith("/*"):
                    in_block_comment = "*/" not in stripped[2:]
                elif not stripped or stripped.startswith("//"):
                    pass
                else:
                    # 真正的代码行：换了一个条目的文档，围栏和 id 计数都从头开始
                    id_map = _IdMap()
                    fence = None
                    doc_kind = None
                # 空行、// 注释和 /* */ 注释不产生文档属性：同一个条目前被它们隔开的几段文档注释
                # 仍是一份文档（rustdoc 会把条目上的全部 doc 属性拼在一起），示例的围栏和 id 计数要接着算
                index += 1
                continue
        for number, (text, source, (at, line_body, line_ending, form)) in enumerate(fragments):
            if fence is not None:
                if text.startswith(fence[0] * fence[1]) and set(text) == {fence[0]}:
                    fence = None
                continue
            fence_match = _FENCE_RE.match(text)
            if fence_match:
                fence = (fence_match.group(1)[0], len(fence_match.group(1)))
                continue
            heading = _HEADING_RE.match(text)
            if heading is None:
                continue
            source_heading = _HEADING_RE.match(source) if source is not None else None
            source_text = source_heading.group(2) if source_heading else ""
            identifier = id_map.derive(_slugify(source_text))
            if source_heading is None or _slugify(heading.group(2)) == _slugify(source_text):
                continue
            if form == "md":
                position = re.match(r"^(\s*#{1,6}) ", line_body)
            elif form == "doc":
                position = re.match(r"^(\s*(?://[/!])\s*#{1,6}) ", line_body)
            else:
                # 属性里的标题在字符串里面；锚点里的引号在普通字符串里要写成 \"
                position = re.match(r"""^(.*?"(?:[^"\\]|\\.)*?#{1,6}) """, line_body)
                # 原始字符串 r"…"、r#"…"# 里的引号不用转义
                if position and not re.search(r'(?:^|[^A-Za-z0-9_])(?:b|c)?r#*"$', position.group(1)[: position.group(1).index('"') + 1]):
                    lines[at] = line_body[: position.end()] + f'<a id=\\"{identifier}\\"></a>' + line_body[position.end() :] + line_ending
                    added += 1
                    continue
            anchors = f'<a id="{identifier}"></a>'
            if form == "doc" and doc_kind == "!" and identifier in _MODULE_SECTIONS and _module_has_section(lines, identifier):
                # 模块文档里的标题和 rustdoc 的小节同名，而模块里确实有这一类条目：中文版里不带后缀的 id 归
                # rustdoc 的小节（侧边栏靠它跳转），英文版文档里写的 #functions-1 指向小节，这里只补 -1 让它能解析。
                # .md 文档看不到模块里的条目，按没有这个小节处理
                anchors = f'<a id="{identifier}-1"></a>'
            if position:
                lines[at] = line_body[: position.end()] + anchors + line_body[position.end() :] + line_ending
                added += 1
        index += 1
    return added


def _stripped(source_line: str | None, markdown: bool) -> str | None:
    """原文行去掉注释标记（或 .md 行的缩进）后的文字。"""
    if source_line is None:
        return None
    if markdown:
        return source_line.strip()
    match = _DOC_LINE_RE.match(source_line)
    return match.group(2).strip() if match else source_line.strip()


def _split_ending(raw_line: str) -> tuple[str, str]:
    """把一行拆成（行尾换行符, 内容）。"""
    if raw_line.endswith("\r\n"):
        return "\r\n", raw_line[:-2]
    if raw_line.endswith("\n") or raw_line.endswith("\r"):
        return raw_line[-1], raw_line[:-1]
    return "", raw_line


def _translated_file(source_path: Path, relative: str, rows_to_change: list[dict[str, Any]], translations: dict[str, str]) -> tuple[list[str], dict[int, str]]:
    """读入源码（或 Markdown 文档），把有译文的行换成译文。返回（新的行, 被替换的行号 → 原文行）。"""
    try:
        data = source_path.read_bytes()
        text = data.decode("utf-8")
    except OSError as exc:
        raise ToolError(f"无法读取源码 {source_path}：{exc}") from exc
    except UnicodeDecodeError as exc:
        raise ToolError(f"源码不是 UTF-8：{source_path}") from exc

    raw_lines = text.splitlines(keepends=True)
    if text and not raw_lines:
        raw_lines = [text]
    translated: dict[int, str] = {}
    for row in rows_to_change:
        index = int(row["line"]) - 1
        if index < 0 or index >= len(raw_lines):
            raise ToolError(f"源码行号已变化，请重新运行 extract：{relative}:{row['line']}")
        ending, body = _split_ending(raw_lines[index])
        if body != row["source"]:
            raise ToolError(f"源码和清单不一致，请重新运行 extract：{relative}:{row['line']}")
        raw_lines[index] = translations[row["id"]] + ending
        translated[index] = row["source"]
    return raw_lines, translated


def apply_translations(
    source_root: Path,
    catalog_path: Path,
    translation_path: Path,
    output_root: Path,
    force: bool = False,
    allow_missing: bool = False,
) -> tuple[int, int]:
    source_root = source_root.resolve()
    output_root = output_root.resolve()
    if not source_root.is_dir():
        raise ToolError(f"源码目录不存在：{source_root}")
    if output_root == source_root or source_root in output_root.parents:
        raise ToolError("输出目录不能位于 Rust 源码目录内；请将译文写到独立目录")

    # allow_missing 用于译文还不全时预览：没有译文的行先保留原文
    translations, _ = validate_translations(catalog_path, translation_path, require_all=not allow_missing)
    catalog = read_jsonl(catalog_path)
    by_file: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for row in catalog:
        if row.get("eligible"):
            by_file[row["file"]].append(row)

    changed_files = 0
    changed_lines = 0
    for relative, rows in sorted(by_file.items()):
        rows_to_change = [row for row in rows if row["id"] in translations]
        if not rows_to_change:
            continue
        is_markdown = rows_to_change[0].get("kind") == "md"
        rel_path = safe_relative_path(relative)
        output_path = output_root / rel_path
        raw_lines, translated = _translated_file(source_root / rel_path, relative, rows_to_change, translations)
        add_heading_anchors(raw_lines, translated, markdown=is_markdown)

        output_path.parent.mkdir(parents=True, exist_ok=True)
        if output_path.exists() and not force:
            raise ToolError(f"输出文件已存在：{output_path}；若要覆写请加 --force")
        output_path.write_bytes("".join(raw_lines).encode("utf-8"))
        changed_files += 1
        changed_lines += len(translated)
    return changed_files, changed_lines
