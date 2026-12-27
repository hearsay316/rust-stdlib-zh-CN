from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

from . import __version__
from .api_translate import (
    Codex2ApiClient,
    commit_translation_lines,
    draft_translation_lines,
    inspect_batch_range,
    inspect_batches,
    load_api_key,
    restore_batch_labels,
    translate_missing_batches,
)
from .apply import apply_translations
from .batch import create_batches, highest_batch_number
from .common import ToolError
from .extract import DEFAULT_CRATES, extract_catalog, write_catalog
from .validate import validate_translations


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="rustdoc-zh",
        description="提取、分批、校验并应用 Rust 标准库文档译文。",
    )
    parser.add_argument("--version", action="version", version=f"rustdoc-zh {__version__}")
    commands = parser.add_subparsers(dest="command", required=True)

    extract = commands.add_parser("extract", help="从 Rust 源码提取行文档注释")
    extract.add_argument("--source", required=True, type=Path, help="Rust 源码根目录")
    extract.add_argument("--rust-version", required=True, help="Rust 版本，例如 1.101.0")
    extract.add_argument("--output", required=True, type=Path, help="清单输出目录")
    extract.add_argument("--crates", nargs="+", choices=DEFAULT_CRATES, default=list(DEFAULT_CRATES))
    extract.add_argument("--force", action="store_true", help="允许覆盖已有清单文件")

    pack = commands.add_parser("pack", help="生成模型翻译用的 JSON 批次")
    pack.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    pack.add_argument("--output", required=True, type=Path, help="批次输出目录")
    pack.add_argument("--max-chars", type=int, default=10_000, help="每批最大字符数，默认 10000")
    pack.add_argument("--context-lines", type=int, default=2, help="每条附带的上下文行数，默认 2")
    pack.add_argument("--force", action="store_true", help="允许覆盖已有批次文件")
    pack.add_argument("--append", action="store_true", help="补充模式：只打包已有批次里没有的可翻译行，批次号接着往后排")

    validate = commands.add_parser("validate", help="校验模型返回的译文 JSONL")
    validate.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    validate.add_argument("--translations", required=True, type=Path, help="译文 JSONL 文件或目录")
    validate.add_argument("--allow-incomplete", action="store_true", help="允许只校验部分批次")

    apply = commands.add_parser("apply", help="把完整译文写入独立的源码副本目录")
    apply.add_argument("--source", required=True, type=Path, help="Rust 源码根目录，只读")
    apply.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    apply.add_argument("--translations", required=True, type=Path, help="译文 JSONL 文件或目录")
    apply.add_argument("--output", required=True, type=Path, help="译文源码副本输出目录")
    apply.add_argument("--force", action="store_true", help="允许覆写输出目录中的既有文件")
    apply.add_argument("--allow-missing", action="store_true", help="译文还不全时预览：没有译文的行先保留原文")

    models = commands.add_parser("models", help="列出 Codex2API 账户可用模型")
    models.add_argument("--project-root", type=Path, help="项目目录；默认使用工具所在项目目录")

    translate = commands.add_parser("translate", help="通过 Codex2API 续翻缺失或无效批次")
    translate.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    translate.add_argument("--batches", required=True, type=Path, help="翻译批次目录")
    translate.add_argument("--output", required=True, type=Path, help="译文结果目录")
    translate.add_argument("--start", type=int, default=1, help="起始批次号，默认 1")
    translate.add_argument("--end", type=int, default=377, help="结束批次号，默认 377")
    translate.add_argument("--model", help="/v1/models 返回的准确模型 ID")
    translate.add_argument("--limit", type=int, help="最多处理多少个缺失或无效批次，用于试跑")
    translate.add_argument("--execute", action="store_true", help="实际发送 API 请求；默认只做离线预检")
    translate.add_argument("--project-root", type=Path, help="查找 .env.local 的目录；默认使用工具所在项目目录")

    status = commands.add_parser("status", help="查看批次结果的状态：有效、缺失或无效")
    status.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    status.add_argument("--batches", required=True, type=Path, help="翻译批次目录")
    status.add_argument("--output", required=True, type=Path, help="译文结果目录")
    status.add_argument("--numbers", nargs="+", help="只查看这些批次号，可写成 84 或 84-91；默认查看全部批次")
    status.add_argument("--errors", action="store_true", help="列出无效批次的原因")
    status.add_argument("--json", action="store_true", help="以 JSON 输出")

    commit = commands.add_parser("commit", help="用“每行一条译文”的文本文件写入一个批次的结果")
    commit.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    commit.add_argument("--batches", required=True, type=Path, help="翻译批次目录")
    commit.add_argument("--output", required=True, type=Path, help="译文结果目录")
    commit.add_argument("--number", required=True, type=int, help="批次号")
    commit.add_argument("--file", required=True, type=Path, help="UTF-8 文本文件，第 i 行是批次第 i 条的译文")
    commit.add_argument("--force", action="store_true", help="允许替换已经校验通过的结果")

    draft = commands.add_parser("draft", help="为某个批次生成“每行一条译文”的草稿文件")
    draft.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    draft.add_argument("--batches", required=True, type=Path, help="翻译批次目录")
    draft.add_argument("--output", required=True, type=Path, help="译文结果目录")
    draft.add_argument("--number", required=True, type=int, help="批次号")
    draft.add_argument("--file", type=Path, help="草稿文件路径；默认是结果目录旁边的 drafts\\batch-NNNN.txt")
    draft.add_argument("--force", action="store_true", help="允许覆盖已有的草稿文件")

    fix_labels = commands.add_parser("fix-labels", help="把译文里被翻译的引用式链接标签改回原文标签")
    fix_labels.add_argument("--catalog", required=True, type=Path, help="catalog.jsonl 路径")
    fix_labels.add_argument("--batches", required=True, type=Path, help="翻译批次目录")
    fix_labels.add_argument("--output", required=True, type=Path, help="译文结果目录")
    fix_labels.add_argument("--start", type=int, default=1, help="起始批次号，默认 1")
    fix_labels.add_argument("--end", type=int, help="结束批次号；默认是最大的批次号")

    return parser


def _parse_batch_numbers(tokens: list[str] | None, highest: int) -> list[int]:
    """把 84、84-91 这样的写法展开成去重并升序的批次号；没有指定时为全部批次。"""
    if highest < 1:
        raise ToolError("批次目录里没有 batch-NNNN.json 文件")
    if not tokens:
        return list(range(1, highest + 1))
    numbers: set[int] = set()
    for token in tokens:
        match = re.fullmatch(r"(\d+)(?:-(\d+))?", token)
        if match is None:
            raise ToolError(f"批次号写法无效：{token}（可写成 84 或 84-91）")
        start = int(match.group(1))
        end = int(match.group(2)) if match.group(2) else start
        if end < start:
            raise ToolError(f"批次区间的结束号小于起始号：{token}")
        if start < 1 or end > highest:
            raise ToolError(f"批次号超出范围 1–{highest}：{token}")
        numbers.update(range(start, end + 1))
    return sorted(numbers)


def _join_numbers(numbers: list[int]) -> str:
    return ", ".join(f"{number:04d}" for number in numbers) or "无"


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        if args.command == "extract":
            crates = tuple(args.crates)
            records, report = extract_catalog(args.source, crates)
            write_catalog(args.output, args.rust_version, crates, records, report, force=args.force)
            print(f"已扫描 {report['files_scanned']} 个 Rust 文件")
            print(f"共提取 {report['doc_lines']} 行文档注释，其中可翻译 {report['translatable_lines']} 行")
            print(f"（里面有 {report['example_comment_lines']} 行是示例代码里的注释）")
            print(
                f"另有 {report['attribute_doc_translatable_lines']} 行 #[doc = …] 属性文档、"
                f"{report['markdown_files']} 个 Markdown 文档里的 {report['markdown_translatable_lines']} 行可翻译"
            )
            print(f"清单：{args.output / 'catalog.jsonl'}")
            print(f"覆盖报告：{args.output / 'coverage.json'}")
            problems = sum(count for key, count in report["warnings"].items() if key != "doc_attribute_lines")
            if problems:
                print("注意：有尚未支持或格式异常的文档写法，请查看 coverage.json")
            return 0

        if args.command == "pack":
            paths = create_batches(args.catalog, args.output, args.max_chars, args.context_lines, args.force, append=args.append)
            print(f"已生成 {len(paths)} 个翻译批次" + (f"，批次号 {paths[0].stem[6:]}–{paths[-1].stem[6:]}" if args.append and paths else ""))
            print(f"批次目录：{args.output}")
            return 0

        if args.command == "validate":
            translations, summary = validate_translations(
                args.catalog, args.translations, require_all=not args.allow_incomplete
            )
            print("译文校验通过")
            for line in summary:
                print(line)
            return 0

        if args.command == "models":
            api_key = load_api_key(args.project_root)
            available = Codex2ApiClient(api_key).list_models()
            print(f"可用模型（{len(available)} 个）：")
            for model_id in available:
                print(model_id)
            return 0

        if args.command == "translate":
            ready, missing, invalid = inspect_batch_range(
                args.batches, args.output, args.catalog, args.start, args.end
            )
            pending = sorted(missing + invalid)
            print(f"批次范围：{args.start:04d}–{args.end:04d}")
            print(f"已存在且校验通过：{len(ready)} 批；缺失：{len(missing)} 批；无效待重译：{len(invalid)} 批")
            if invalid:
                print("无效批次会在新译文通过校验后替换：" + ", ".join(f"{number:04d}" for number in invalid[:20]))
            if not args.execute:
                preview = pending if args.limit is None else pending[:args.limit]
                print("这是离线预检，没有发送 API 请求。")
                print("待处理示例：" + (", ".join(f"{number:04d}" for number in preview[:20]) or "无"))
                print("要实际发送请求，请再次加上 --execute，并提供准确的 --model ID。")
                return 0
            if not args.model:
                raise ToolError("实际翻译需要 --model；先运行 models 列出可用 ID")
            if not pending:
                print("范围内所有结果都已通过校验，无需请求 API。")
                return 0
            api_key = load_api_key(args.project_root)
            client = Codex2ApiClient(api_key)
            translated_batches, translated_rows, processed = translate_missing_batches(
                args.batches,
                args.output,
                args.catalog,
                args.start,
                args.end,
                args.model,
                client,
                limit=args.limit,
            )
            print(f"本次完成 {translated_batches} 批，共 {translated_rows} 条；处理批次：" + ", ".join(f"{n:04d}" for n in processed))
            return 0

        if args.command == "fix-labels":
            end = args.end if args.end is not None else highest_batch_number(args.batches)
            changed_batches, changed_lines, unresolved = restore_batch_labels(
                args.batches, args.output, args.catalog, args.start, end
            )
            print(f"已把引用标签改回原文：{changed_batches} 批，{changed_lines} 行")
            for item in unresolved[:30]:
                print("无法自动处理：" + item.replace("\n", " ")[:300])
            if len(unresolved) > 30:
                print(f"……另有 {len(unresolved) - 30} 条")
            return 0 if not unresolved else 1

        if args.command == "draft":
            lines_path = args.file or args.output.parent / "drafts" / f"batch-{args.number:04d}.txt"
            total, untranslated = draft_translation_lines(
                args.batches, args.output, args.catalog, args.number, lines_path, force=args.force
            )
            print(f"草稿已生成：{lines_path}（共 {total} 行，其中 {untranslated} 行还是英文原文）")
            return 0

        if args.command == "commit":
            count = commit_translation_lines(args.batches, args.output, args.catalog, args.number, args.file, force=args.force)
            print(f"批次 {args.number:04d} 已写入 {count} 条译文，校验通过")
            return 0

        if args.command == "status":
            numbers = _parse_batch_numbers(args.numbers, highest_batch_number(args.batches))
            states, reasons = inspect_batches(args.batches, args.output, args.catalog, numbers)
            ready = [number for number in numbers if states[number] == "ready"]
            missing = [number for number in numbers if states[number] == "missing"]
            invalid = [number for number in numbers if states[number] == "invalid"]
            if args.json:
                report = {
                    "ready": ready,
                    "missing": missing,
                    "invalid": invalid,
                    "errors": {f"{number:04d}": reasons.get(number, "") for number in invalid},
                }
                print(json.dumps(report, ensure_ascii=False))
            else:
                listed = args.numbers is not None
                print(f"有效 {len(ready)} 批；缺失 {len(missing)} 批；无效 {len(invalid)} 批")
                print("缺失：" + (_join_numbers(missing) if listed else f"共 {len(missing)} 批"))
                print("无效：" + (_join_numbers(invalid) if listed else f"共 {len(invalid)} 批"))
                if args.errors:
                    for number in invalid:
                        print(f"批次 {number:04d} 无效的原因：")
                        print("  " + reasons.get(number, "未知原因").replace("\n", "\n  "))
            return 0 if not missing and not invalid else 1

        if args.command == "apply":
            changed_files, changed_lines = apply_translations(
                args.source, args.catalog, args.translations, args.output, force=args.force, allow_missing=args.allow_missing
            )
            print(f"已生成 {changed_files} 个译文源码文件，替换 {changed_lines} 行")
            if args.allow_missing:
                print("注意：这是预览，没有译文的行仍是英文原文")
            print(f"源码目录未修改；译文副本：{args.output}")
            return 0
    except ToolError as exc:
        print(f"错误：{exc}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"文件操作失败：{exc}", file=sys.stderr)
        return 2

    return 2
