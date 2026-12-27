from __future__ import annotations

import json
import os
import random
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any, Callable

from .common import ToolError, read_jsonl, write_jsonl
from .validate import apply_label_mapping, label_mapping, undefined_reference_labels, validate_translation_rows

BASE_URL = "https://www.codex2api.com"
PROXY_URL = "http://127.0.0.1:10808"
API_KEY_ENV = "CODEX2API_API_KEY"
MAX_RESPONSE_BYTES = 16 * 1024 * 1024
DEFAULT_TIMEOUT = 90
MAX_RETRIES = 4
ITEMS_PER_REQUEST = 8

SYSTEM_PROMPT = """你是 Rust 标准库文档翻译员。把输入条目里的 source 翻译成简体中文，目标读者是初中生。

翻译规则：
- 用常见词和短句，技术含义必须准确。
- 专业名词第一次出现时写成“术语（白话解释）”，例如“递归（反复调用自己）”；后面不重复解释。
- 原文说明了设计原因时，用白话说清为什么这样设计；原文没说的原因不要编造。
- 只翻译 source，不翻译 context_before 和 context_after。
- 保留每行开头的空格和 /// 或 //! 标记。每个 source 只输出一行译文，不合并或拆行。
- 示例代码里的注释行（整行的 //、代码后面的 //，以及示例里展示的 ///、//!）：// 和它前面的代码、缩进必须一字不差地保留，只翻译 // 后面的英文说明，不另外加句子；注释里的代码和名字照抄。
- 保留所有 Rust 名称、属性、代码、反引号内容、网址、HTML 标签和链接目标。链接文字可以翻译，但要保留链接语法；引用标签与定义标签必须一致。
- 不要擅自增加原文没有的行为、原因或保证。

只输出 JSONL。每行一个 JSON 对象，字段必须且只能是 translation。每个输入条目对应一行，顺序必须和输入完全一致。不要输出 ID，不要合并或漏掉条目，不要输出解释、Markdown 围栏或其他文字。"""


class ApiRequestError(ToolError):
    """不带请求头或原始响应内容的服务错误。"""


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, new_url):
        return None


def load_api_key(project_root: Path | None = None) -> str:
    value = os.environ.get(API_KEY_ENV, "").strip()
    if value:
        return value

    root = project_root or Path(__file__).resolve().parents[2]
    local_file = root / ".env.local"
    if not local_file.is_file():
        raise ToolError(
            "没有找到轮换后的 API key。请先撤销已发到聊天里的旧 key，再把新 key 私下写入项目根目录的 .env.local"
        )
    try:
        lines = local_file.read_text(encoding="utf-8").splitlines()
    except OSError as exc:
        raise ToolError(f"无法读取本机凭证文件 {local_file}：{exc}") from exc

    values: list[str] = []
    for line in lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if "=" not in stripped:
            raise ToolError(".env.local 格式错误；请使用 CODEX2API_API_KEY=新密钥 这一行")
        name, raw_value = stripped.split("=", 1)
        if name.strip() != API_KEY_ENV:
            continue
        raw_value = raw_value.strip()
        if len(raw_value) >= 2 and raw_value[0] == raw_value[-1] and raw_value[0] in ('"', "'"):
            raw_value = raw_value[1:-1]
        if raw_value:
            values.append(raw_value)
    if len(values) != 1:
        raise ToolError(".env.local 中必须且只能设置一行非空的 CODEX2API_API_KEY")
    return values[0]


class Codex2ApiClient:
    def __init__(
        self,
        api_key: str,
        timeout: int = DEFAULT_TIMEOUT,
        max_retries: int = MAX_RETRIES,
        opener: Any | None = None,
        sleep: Callable[[float], None] = time.sleep,
        jitter: Callable[[], float] = random.random,
    ) -> None:
        if not api_key.strip():
            raise ToolError("API key 不能为空")
        self._api_key = api_key.strip()
        self._timeout = timeout
        self._max_retries = max_retries
        self._opener = opener or urllib.request.build_opener(
            urllib.request.ProxyHandler({"http": PROXY_URL, "https": PROXY_URL}),
            _NoRedirectHandler(),
        )
        self._sleep = sleep
        self._jitter = jitter

    @staticmethod
    def _retry_delay(attempt: int, retry_after: str | None, jitter: Callable[[], float]) -> float:
        if retry_after:
            try:
                return min(60.0, max(0.0, float(retry_after)))
            except ValueError:
                pass
        return min(30.0, 2.0**attempt) + min(1.0, max(0.0, jitter()))

    def _request(self, path: str, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        url = f"{BASE_URL}{path}"
        body = None if payload is None else json.dumps(payload, ensure_ascii=False).encode("utf-8")
        headers = {
            "Accept": "application/json",
            "Authorization": f"Bearer {self._api_key}",
            "User-Agent": "rustdoc-zh-tool/0.1.0",
        }
        if body is not None:
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(url, data=body, headers=headers, method="GET" if body is None else "POST")

        for attempt in range(self._max_retries + 1):
            try:
                with self._opener.open(request, timeout=self._timeout) as response:
                    if response.geturl() != url:
                        raise ApiRequestError("API 响应地址发生变化，已拒绝读取")
                    raw = response.read(MAX_RESPONSE_BYTES + 1)
                    if len(raw) > MAX_RESPONSE_BYTES:
                        raise ApiRequestError("API 响应过大，已停止读取")
                try:
                    value = json.loads(raw.decode("utf-8"))
                except (UnicodeDecodeError, json.JSONDecodeError) as exc:
                    raise ApiRequestError("API 返回的内容不是有效 JSON") from exc
                if not isinstance(value, dict):
                    raise ApiRequestError("API 返回的 JSON 顶层必须是对象")
                return value
            except urllib.error.HTTPError as exc:
                status = exc.code
                retry_after = exc.headers.get("Retry-After") if exc.headers else None
                if status == 429 and attempt < self._max_retries:
                    self._sleep(self._retry_delay(attempt, retry_after, self._jitter))
                    continue
                if status in (504, 524):
                    raise ApiRequestError(
                        f"API 上游等待超时（HTTP {status}），服务可能已收到请求；为避免重复计费，不自动重试"
                    ) from None
                if 500 <= status <= 599 and attempt < self._max_retries:
                    self._sleep(self._retry_delay(attempt, retry_after, self._jitter))
                    continue
                if status in (401, 403):
                    raise ApiRequestError(f"API 鉴权失败（HTTP {status}）；请检查轮换后的凭证和账户权限") from None
                if status in (301, 302, 303, 307, 308):
                    raise ApiRequestError("API 要求重定向；为保护凭证，工具不会跟随重定向") from None
                raise ApiRequestError(f"API 请求失败（HTTP {status}）；未显示服务端响应内容") from None
            except (urllib.error.URLError, TimeoutError, OSError) as exc:
                if attempt < self._max_retries:
                    self._sleep(self._retry_delay(attempt, None, self._jitter))
                    continue
                raise ApiRequestError("连接 API 失败或超时；可稍后重试，工具不会显示请求凭证") from None
        raise ApiRequestError("API 重试次数已用完")

    def list_models(self) -> list[str]:
        value = self._request("/v1/models")
        data = value.get("data")
        if not isinstance(data, list):
            raise ApiRequestError("模型列表格式不符合预期，缺少 data 数组")
        models = sorted({item["id"] for item in data if isinstance(item, dict) and isinstance(item.get("id"), str)})
        if not models:
            raise ApiRequestError("服务没有返回可用模型 ID")
        return models

    def translate_batch(
        self,
        batch: dict[str, Any],
        model: str,
        items_per_request: int = ITEMS_PER_REQUEST,
    ) -> list[dict[str, str]]:
        if not model.strip() or "\n" in model or "\r" in model:
            raise ToolError("模型 ID 不能为空或包含换行")
        if items_per_request < 1:
            raise ToolError("每次请求的条目数必须大于 0")
        translated: list[dict[str, str]] = []
        items = batch.get("items")
        if not isinstance(items, list) or not items:
            raise ToolError("批次没有可翻译条目")
        for offset in range(0, len(items), items_per_request):
            chunk_items = items[offset : offset + items_per_request]
            request_data = {
                "batch_id": batch.get("batch_id"),
                "items": [
                    {
                        "source": item["source"],
                        "context_before": item.get("context_before", []),
                        "context_after": item.get("context_after", []),
                    }
                    for item in chunk_items
                ],
            }
            response = self._request(
                "/v1/chat/completions",
                {
                    "model": model,
                    "messages": [
                        {"role": "system", "content": SYSTEM_PROMPT},
                        {
                            "role": "user",
                            "content": json.dumps(request_data, ensure_ascii=False, separators=(",", ":")),
                        },
                    ],
                    "stream": False,
                },
            )
            try:
                content = response["choices"][0]["message"]["content"]
            except (KeyError, IndexError, TypeError) as exc:
                raise ApiRequestError("API 返回格式不符合 chat completions 约定") from exc
            if isinstance(content, list):
                content = "".join(part.get("text", "") for part in content if isinstance(part, dict))
            if not isinstance(content, str):
                raise ApiRequestError("API 没有返回文本译文")
            values = parse_translation_values(content)
            if len(values) != len(chunk_items):
                raise ToolError(
                    f"模型本次返回 {len(values)} 行，但输入有 {len(chunk_items)} 行；该批次不会写入结果"
                )
            translated.extend(
                {"id": item["id"], "translation": value}
                for item, value in zip(chunk_items, values, strict=True)
            )
        return translated


def parse_translation_jsonl(content: str) -> list[dict[str, str]]:
    text = content.strip()
    if text.startswith("```"):
        parts = text.splitlines()
        if len(parts) >= 3 and parts[-1].strip() == "```":
            text = "\n".join(parts[1:-1]).strip()
    rows: list[dict[str, str]] = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip():
            continue
        try:
            value = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ToolError(f"模型返回的第 {number} 行不是有效 JSON；没有写入该批次") from exc
        if not isinstance(value, dict) or set(value) != {"id", "translation"}:
            raise ToolError(f"模型返回的第 {number} 行必须且只能包含 id 和 translation；没有写入该批次")
        if not isinstance(value["id"], str) or not isinstance(value["translation"], str):
            raise ToolError(f"模型返回的第 {number} 行字段类型错误；没有写入该批次")
        rows.append({"id": value["id"], "translation": value["translation"]})
    if not rows:
        raise ToolError("模型没有返回译文条目；没有写入该批次")
    return rows


def parse_translation_values(content: str) -> list[str]:
    text = content.strip()
    if text.startswith("```"):
        parts = text.splitlines()
        if len(parts) >= 3 and parts[-1].strip() == "```":
            text = "\n".join(parts[1:-1]).strip()
    values: list[str] = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip():
            continue
        try:
            value = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ToolError(f"模型返回的第 {number} 行不是有效 JSON；没有写入该批次") from exc
        if not isinstance(value, dict) or set(value) != {"translation"}:
            raise ToolError(f"模型返回的第 {number} 行必须且只能包含 translation；没有写入该批次")
        if not isinstance(value["translation"], str) or not value["translation"].strip():
            raise ToolError(f"模型返回的第 {number} 行译文为空或字段类型错误；没有写入该批次")
        values.append(value["translation"])
    if not values:
        raise ToolError("模型没有返回译文条目；没有写入该批次")
    return values


def _load_batch(path: Path, expected_number: int, catalog_by_id: dict[str, dict[str, Any]]) -> dict[str, Any]:
    try:
        batch = json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise ToolError(f"无法读取批次文件 {path}：{exc}") from exc
    except json.JSONDecodeError as exc:
        raise ToolError(f"批次文件不是有效 JSON：{path}") from exc
    if not isinstance(batch, dict) or batch.get("schema_version") != 1:
        raise ToolError(f"批次格式或版本不受支持：{path.name}")
    if batch.get("batch_id") != f"{expected_number:04d}" or not isinstance(batch.get("items"), list):
        raise ToolError(f"批次编号或 items 字段无效：{path.name}")
    ids: list[str] = []
    for item in batch["items"]:
        if not isinstance(item, dict) or not isinstance(item.get("id"), str) or not isinstance(item.get("source"), str):
            raise ToolError(f"批次条目格式无效：{path.name}")
        identifier = item["id"]
        if identifier in ids:
            raise ToolError(f"批次含重复 ID：{path.name}")
        ids.append(identifier)
        source_row = catalog_by_id.get(identifier)
        if source_row is None or not source_row.get("eligible") or source_row.get("source") != item["source"]:
            raise ToolError(f"批次和翻译清单不匹配：{path.name}（{identifier}）")
    if not ids:
        raise ToolError(f"批次没有可翻译条目：{path.name}")
    return batch


def _validate_batch_rows(
    rows: list[dict[str, Any]],
    expected_ids: list[str],
    catalog_by_id: dict[str, dict[str, Any]],
    context: dict[str, str] | None = None,
) -> None:
    ids = [row.get("id") for row in rows]
    if ids != expected_ids:
        raise ToolError("译文 ID 与输入批次不完全一致（缺漏、重复或顺序变化）")
    _, errors = validate_translation_rows(catalog_by_id, rows, expected_ids=expected_ids, context=context)
    if errors:
        raise ToolError("译文校验未通过：\n- " + "\n- ".join(errors[:20]))


def all_translations(output_dir: Path) -> dict[str, str]:
    """结果目录里所有批次已有的译文（编号 -> 译文）。逐批校验时用它提供相邻行的译文：
    一个段落可能被切在两个批次里，译文把链接挪到了相邻一行时，单看一个批次会对不上。"""
    translations: dict[str, str] = {}
    if not output_dir.is_dir():
        return translations
    for path in sorted(output_dir.glob("batch-*.jsonl")):
        try:
            for row in read_jsonl(path):
                if isinstance(row.get("id"), str) and isinstance(row.get("translation"), str):
                    translations.setdefault(row["id"], row["translation"])
        except (ToolError, OSError):
            continue
    return translations


def result_state(
    path: Path,
    expected_ids: list[str],
    catalog_by_id: dict[str, dict[str, Any]],
    context: dict[str, str] | None = None,
) -> tuple[str, str | None]:
    """返回某个批次结果的状态：ready（校验通过）、missing（没有文件）或 invalid，以及无效的原因。"""
    if not path.exists():
        return "missing", None
    try:
        _validate_batch_rows(read_jsonl(path), expected_ids, catalog_by_id, context)
    except ToolError as exc:
        return "invalid", str(exc)
    return "ready", None


def _catalog_by_id(catalog_path: Path) -> dict[str, dict[str, Any]]:
    catalog_rows = read_jsonl(catalog_path)
    by_id: dict[str, dict[str, Any]] = {row.get("id"): row for row in catalog_rows}
    if None in by_id or len(by_id) != len(catalog_rows):
        raise ToolError("翻译清单缺少 ID 或包含重复 ID")
    return by_id


def inspect_batches(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    numbers: list[int],
) -> tuple[dict[int, str], dict[int, str]]:
    """逐个批次返回状态；第二个返回值只包含无效批次及其原因。"""
    catalog_by_id = _catalog_by_id(catalog_path)
    context = all_translations(output_dir)
    states: dict[int, str] = {}
    reasons: dict[int, str] = {}
    for number in numbers:
        batch_path = batch_dir / f"batch-{number:04d}.json"
        if not batch_path.is_file():
            raise ToolError(f"找不到批次文件：{batch_path}")
        batch = _load_batch(batch_path, number, catalog_by_id)
        state, reason = result_state(
            output_dir / f"batch-{number:04d}.jsonl", [item["id"] for item in batch["items"]], catalog_by_id, context
        )
        states[number] = state
        if reason:
            reasons[number] = reason
    return states, reasons


def inspect_batch_range(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    start: int,
    end: int,
) -> tuple[list[int], list[int], list[int]]:
    if start < 1 or end < start:
        raise ToolError("批次范围必须满足 1 <= start <= end")
    catalog_by_id = _catalog_by_id(catalog_path)
    context = all_translations(output_dir)
    numbers_by_state: dict[str, list[int]] = {"ready": [], "missing": [], "invalid": []}
    for number in range(start, end + 1):
        batch_path = batch_dir / f"batch-{number:04d}.json"
        if not batch_path.is_file():
            raise ToolError(f"找不到批次文件：{batch_path}")
        batch = _load_batch(batch_path, number, catalog_by_id)
        state, _ = result_state(
            output_dir / f"batch-{number:04d}.jsonl", [item["id"] for item in batch["items"]], catalog_by_id, context
        )
        numbers_by_state[state].append(number)
    return numbers_by_state["ready"], numbers_by_state["missing"], numbers_by_state["invalid"]


def restore_batch_labels(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    start: int,
    end: int,
) -> tuple[int, int, list[str]]:
    """按文件把已有结果里被翻译的引用式链接标签改回原文标签。

    返回（改动的批次数，改动的行数，仍有问题的条目）；只对已经整份译完的文件检查断链。
    """
    if start < 1 or end < start:
        raise ToolError("批次范围必须满足 1 <= start <= end")
    catalog_by_id = _catalog_by_id(catalog_path)
    # 示例代码里的注释行不参与：注释里的方括号不是链接
    eligible_by_file: dict[str, list[dict[str, Any]]] = {}
    for row in catalog_by_id.values():
        if row.get("eligible") and not row.get("comment") and isinstance(row.get("file"), str):
            eligible_by_file.setdefault(row["file"], []).append(row)

    results: dict[int, list[dict[str, Any]]] = {}
    location: dict[str, tuple[int, int]] = {}
    for number in range(start, end + 1):
        result_path = output_dir / f"batch-{number:04d}.jsonl"
        if not result_path.is_file():
            continue
        rows = read_jsonl(result_path)
        if not all(isinstance(row.get("id"), str) and isinstance(row.get("translation"), str) for row in rows):
            continue
        results[number] = rows
        for index, row in enumerate(rows):
            location.setdefault(row["id"], (number, index))

    translated_by_file: dict[str, list[tuple[dict[str, Any], dict[str, Any]]]] = {}
    for identifier, (number, index) in location.items():
        source_row = catalog_by_id.get(identifier)
        if source_row is not None and source_row.get("eligible") and not source_row.get("comment"):
            translated_by_file.setdefault(source_row["file"], []).append((source_row, results[number][index]))

    changed_batches: set[int] = set()
    changed_lines = 0
    unresolved: list[str] = []
    for file, pairs in translated_by_file.items():
        mapping = label_mapping([(source_row["source"], row["translation"]) for source_row, row in pairs])
        if mapping:
            for source_row, row in pairs:
                fixed = apply_label_mapping(row["translation"], mapping)
                if fixed != row["translation"]:
                    row["translation"] = fixed
                    changed_lines += 1
                    changed_batches.add(location[row["id"]][0])
        source_rows = eligible_by_file.get(file, [])
        if len(pairs) != len(source_rows):
            continue
        broken = undefined_reference_labels([row["translation"] for _, row in pairs]) - undefined_reference_labels(
            [source_row["source"] for source_row in source_rows]
        )
        unresolved.extend(f"{file}：译文中引用了没有定义的标签 [{label}]" for label in sorted(broken))

    written = 0
    context = {row["id"]: row["translation"] for rows in results.values() for row in rows}
    for number in sorted(changed_batches):
        batch = _load_batch(batch_dir / f"batch-{number:04d}.json", number, catalog_by_id)
        try:
            _validate_batch_rows(results[number], [item["id"] for item in batch["items"]], catalog_by_id, context)
        except ToolError as exc:
            unresolved.append(f"批次 {number:04d} 改回标签后未通过校验：{exc}")
            continue
        _write_result_atomically(output_dir / f"batch-{number:04d}.jsonl", results[number])
        written += 1
    return written, changed_lines, unresolved


def read_translation_lines(path: Path) -> list[str]:
    """读取“每行一条译文”的 UTF-8 文本文件；行数应对应批次条目数。"""
    try:
        text = path.read_text(encoding="utf-8-sig")
    except OSError as exc:
        raise ToolError(f"无法读取译文文件 {path}：{exc}") from exc
    except UnicodeDecodeError as exc:
        raise ToolError(f"译文文件不是 UTF-8 编码：{path}") from exc
    lines = text.replace("\r\n", "\n").split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    return lines


def draft_translation_lines(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    number: int,
    lines_path: Path,
    force: bool = False,
) -> tuple[int, int]:
    """用已有结果（按 id 对齐）和原文生成逐行草稿文件；返回（条数，仍是原文的行数）。"""
    if lines_path.exists() and not force:
        raise ToolError(f"草稿文件已存在：{lines_path}；若要重新生成请加 --force")
    catalog_by_id = _catalog_by_id(catalog_path)
    batch_path = batch_dir / f"batch-{number:04d}.json"
    if not batch_path.is_file():
        raise ToolError(f"找不到批次文件：{batch_path}")
    items = _load_batch(batch_path, number, catalog_by_id)["items"]
    existing: dict[str, str] = {}
    result_path = output_dir / f"batch-{number:04d}.jsonl"
    if result_path.exists():
        for row in read_jsonl(result_path):
            identifier = row.get("id")
            if isinstance(identifier, str) and isinstance(row.get("translation"), str) and identifier not in existing:
                existing[identifier] = row["translation"]
    lines = [existing.get(item["id"]) or item["source"] for item in items]
    lines_path.parent.mkdir(parents=True, exist_ok=True)
    lines_path.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return len(lines), sum(1 for item, line in zip(items, lines) if line == item["source"])


def commit_translation_lines(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    number: int,
    lines_path: Path,
    force: bool = False,
) -> int:
    """用逐行译文文件写入某个批次的结果；校验不通过时保留原有结果不动。返回写入的条数。"""
    if number < 1:
        raise ToolError("批次号必须是正整数")
    catalog_by_id = _catalog_by_id(catalog_path)
    batch_path = batch_dir / f"batch-{number:04d}.json"
    if not batch_path.is_file():
        raise ToolError(f"找不到批次文件：{batch_path}")
    batch = _load_batch(batch_path, number, catalog_by_id)
    items = batch["items"]
    result_path = output_dir / f"batch-{number:04d}.jsonl"
    context = all_translations(output_dir)
    state, _ = result_state(result_path, [item["id"] for item in items], catalog_by_id, context)
    if state == "ready" and not force:
        raise ToolError(f"批次 {number:04d} 已有校验通过的结果；要替换它请加 --force")
    lines = read_translation_lines(lines_path)
    if len(lines) != len(items):
        raise ToolError(f"译文行数与批次条目数不一致：{lines_path.name} 有 {len(lines)} 行，批次 {number:04d} 有 {len(items)} 条")
    rows = [{"id": item["id"], "translation": line} for item, line in zip(items, lines)]
    _validate_batch_rows(rows, [item["id"] for item in items], catalog_by_id, context)
    _write_result_atomically(result_path, rows)
    return len(rows)


def _write_result_atomically(path: Path, rows: list[dict[str, str]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", newline="\n", prefix=f".{path.stem}.", suffix=".tmp", dir=path.parent, delete=False
        ) as stream:
            temporary = Path(stream.name)
            for row in rows:
                stream.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")
        os.replace(temporary, path)
    finally:
        if temporary is not None:
            try:
                temporary.unlink(missing_ok=True)
            except OSError:
                pass


def translate_missing_batches(
    batch_dir: Path,
    output_dir: Path,
    catalog_path: Path,
    start: int,
    end: int,
    model: str,
    client: Codex2ApiClient,
    limit: int | None = None,
) -> tuple[int, int, list[int]]:
    if limit is not None and limit < 1:
        raise ToolError("--limit 必须是正整数")
    output_dir.mkdir(parents=True, exist_ok=True)
    lock_path = output_dir / ".translate.lock"
    try:
        lock = lock_path.open("x", encoding="utf-8")
    except FileExistsError as exc:
        raise ToolError(f"发现翻译锁 {lock_path}；可能已有翻译任务运行，请确认后再处理") from exc

    translated_batches = 0
    translated_rows = 0
    pending: list[int] = []
    try:
        lock.write(f"pid={os.getpid()}\n")
        lock.flush()
        _, missing, invalid = inspect_batch_range(batch_dir, output_dir, catalog_path, start, end)
        pending = sorted(missing + invalid)
        if limit is not None:
            pending = pending[:limit]
        if not pending:
            return 0, 0, []

        catalog_by_id = _catalog_by_id(catalog_path)
        context = all_translations(output_dir)
        for number in pending:
            batch_path = batch_dir / f"batch-{number:04d}.json"
            batch = _load_batch(batch_path, number, catalog_by_id)
            result = client.translate_batch(batch, model)
            expected_ids = [item["id"] for item in batch["items"]]
            _validate_batch_rows(result, expected_ids, catalog_by_id, context)
            _write_result_atomically(output_dir / f"batch-{number:04d}.jsonl", result)
            context.update({row["id"]: row["translation"] for row in result if isinstance(row.get("id"), str)})
            translated_batches += 1
            translated_rows += len(result)
            print(f"批次 {number:04d} 已完成：{len(result)} 条")
    finally:
        lock.close()
        try:
            lock_path.unlink(missing_ok=True)
        except OSError:
            pass
    return translated_batches, translated_rows, pending
