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
