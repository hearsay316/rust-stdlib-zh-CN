from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from .common import SCHEMA_VERSION, ToolError, read_jsonl

MODEL_ID = "zai-api/GLM-5.4"
REASONING_EFFORT = "max"


def _context(rows: list[dict[str, Any]], index: int, context_lines: int) -> tuple[list[str], list[str]]:
    row = rows[index]
    before: list[str] = []
    after: list[str] = []
    cursor = index - 1
    while cursor >= 0 and len(before) < context_lines:
        if rows[cursor]["file"] != row["file"] or rows[cursor]["line"] < row["line"] - 1:
            break
        before.insert(0, rows[cursor]["source"])
        cursor -= 1
    cursor = index + 1
    while cursor < len(rows) and len(after) < context_lines:
        if rows[cursor]["file"] != row["file"] or rows[cursor]["line"] > row["line"] + 1:
            break
        after.append(rows[cursor]["source"])
        cursor += 1
    return before, after


def batch_payload(number: int, items: list[dict[str, Any]]) -> dict[str, Any]:
    return {
        "schema_version": SCHEMA_VERSION,
        "batch_id": f"{number:04d}",
        "model": MODEL_ID,
        "reasoning_effort": REASONING_EFFORT,
        "output_format": "JSONL，每行一个对象：{\"id\":\"原条目编号\",\"translation\":\"保留注释前缀的中文译文\"}",
        "items": items,
    }


def create_batches(
    catalog_path: Path,
    output_dir: Path,
    max_chars: int = 10_000,
    context_lines: int = 2,
    force: bool = False,
    append: bool = False,
) -> list[Path]:
    if max_chars < 1000:
        raise ToolError("--max-chars 至少要 1000，避免把译文切得过碎")
    if context_lines < 0 or context_lines > 10:
        raise ToolError("--context-lines 必须在 0 到 10 之间")
    rows = read_jsonl(catalog_path)
    if not any(row.get("eligible") for row in rows):
        raise ToolError("清单里没有可翻译的行；请先运行 extract 检查源码路径")

    output_dir.mkdir(parents=True, exist_ok=True)
    existing = sorted(output_dir.glob("batch-*.json"))
    if append:
        # 补充模式（清单里加了新的可翻译行时用）：只打包已有批次里没有的行，批次号接着已有的往后排，
        # 已有批次的编号和内容都不变。
        if force:
            raise ToolError("--append 不能和 --force 一起用：已有批次必须保持不变")
        if not existing:
            raise ToolError("--append 需要批次目录里已有批次；第一次生成批次请不要加 --append")
        packed: set[str] = set()
        for path in existing:
            payload = json.loads(path.read_text(encoding="utf-8"))
            packed.update(item["id"] for item in payload["items"])
        eligible = [index for index, row in enumerate(rows) if row.get("eligible") and row["id"] not in packed]
        if not eligible:
            raise ToolError("清单里没有已有批次之外的可翻译行")
        first_number = highest_batch_number(output_dir) + 1
    else:
        eligible = [index for index, row in enumerate(rows) if row.get("eligible")]
        if existing and not force:
            raise ToolError(f"批次文件已存在：{output_dir}；若要覆写请加 --force")
        if force:
            for path in existing:
                path.unlink()
        first_number = 1

    batches: list[list[dict[str, Any]]] = []
    current: list[dict[str, Any]] = []
    current_chars = 0
    for index in eligible:
        row = rows[index]
        before, after = _context(rows, index, context_lines)
        item = {
            "id": row["id"],
            "file": row["file"],
            "line": row["line"],
            "source": row["source"],
            "context_before": before,
            "context_after": after,
        }
        cost = len(json.dumps(item, ensure_ascii=False))
        if current and current_chars + cost > max_chars:
            batches.append(current)
            current = []
            current_chars = 0
        current.append(item)
        current_chars += cost
    if current:
        batches.append(current)

    paths: list[Path] = []
    for number, items in enumerate(batches, first_number):
        path = output_dir / f"batch-{number:04d}.json"
        path.write_text(json.dumps(batch_payload(number, items), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        paths.append(path)
    return paths


def highest_batch_number(batch_dir: Path) -> int:
    """批次目录中最大的批次号；目录里没有批次文件时为 0。"""
    numbers = [int(path.stem[6:]) for path in batch_dir.glob("batch-*.json") if path.stem[6:].isdigit()]
    return max(numbers, default=0)
