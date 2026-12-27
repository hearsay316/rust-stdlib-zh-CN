from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from rustdoc_zh.api_translate import (
    API_KEY_ENV,
    PROXY_URL,
    ApiRequestError,
    Codex2ApiClient,
    inspect_batch_range,
    load_api_key,
    parse_translation_jsonl,
    parse_translation_values,
    translate_missing_batches,
)
from rustdoc_zh.common import ToolError, write_jsonl


class FakeResponse:
    def __init__(self, value: dict, url: str = "https://www.codex2api.com/v1/models") -> None:
        self.data = json.dumps(value).encode("utf-8")
        self.url = url

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        return None

    def read(self, _size: int = -1) -> bytes:
        return self.data

    def geturl(self) -> str:
        return self.url


class FakeOpener:
    def __init__(self, *responses) -> None:
        self.responses = list(responses)
        self.requests = []

    def open(self, request, timeout):
        self.requests.append((request, timeout))
        value = self.responses.pop(0)
        if isinstance(value, Exception):
            raise value
        return value


class ApiTranslateTests(unittest.TestCase):
    def test_load_key_prefers_environment_without_displaying_it(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / ".env.local").write_text(f"{API_KEY_ENV}=local-value\n", encoding="utf-8")
            with mock.patch.dict(os.environ, {API_KEY_ENV: "env-value"}):
                self.assertEqual(load_api_key(root), "env-value")

    def test_load_key_reads_local_file_and_rejects_duplicate(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            local = root / ".env.local"
            local.write_text(f"{API_KEY_ENV}=new-local-value\n", encoding="utf-8")
            with mock.patch.dict(os.environ, {}, clear=True):
                self.assertEqual(load_api_key(root), "new-local-value")
                local.write_text(f"{API_KEY_ENV}=one\n{API_KEY_ENV}=two\n", encoding="utf-8")
                with self.assertRaisesRegex(ToolError, "只能设置一行"):
                    load_api_key(root)

    def test_models_uses_fixed_https_host_and_bearer_header(self) -> None:
        opener = FakeOpener(FakeResponse({"data": [{"id": "model-a"}, {"id": "model-b"}]}))
        client = Codex2ApiClient("local-secret", opener=opener)
        self.assertEqual(client.list_models(), ["model-a", "model-b"])
        request, timeout = opener.requests[0]
        self.assertEqual(request.full_url, "https://www.codex2api.com/v1/models")
        self.assertEqual(request.get_header("Authorization"), "Bearer local-secret")
        self.assertGreater(timeout, 0)

    def test_client_uses_the_requested_local_proxy(self) -> None:
        with mock.patch("rustdoc_zh.api_translate.urllib.request.build_opener") as build_opener:
            Codex2ApiClient("local-secret")
        proxy_handler = build_opener.call_args.args[0]
        self.assertEqual(proxy_handler.proxies, {"http": PROXY_URL, "https": PROXY_URL})

    def test_unauthorized_error_does_not_echo_server_body_or_key(self) -> None:
        error = urllib.error.HTTPError(
            "https://www.codex2api.com/v1/models",
            401,
            "Unauthorized",
            {},
            None,
        )
        opener = FakeOpener(error)
        client = Codex2ApiClient("do-not-show-this", opener=opener, max_retries=0)
        with self.assertRaises(ApiRequestError) as caught:
            client.list_models()
        self.assertNotIn("do-not-show-this", str(caught.exception))
        self.assertNotIn("https://", str(caught.exception))

    def test_redirect_is_rejected_without_following_it(self) -> None:
        error = urllib.error.HTTPError(
            "https://www.codex2api.com/v1/models",
            302,
            "Found",
            {"Location": "https://elsewhere.example/v1/models"},
            None,
        )
        opener = FakeOpener(error)
        client = Codex2ApiClient("local-secret", opener=opener, max_retries=0)
        with self.assertRaisesRegex(ApiRequestError, "不会跟随重定向"):
            client.list_models()
        self.assertEqual(len(opener.requests), 1)

    def test_upstream_timeout_is_not_retried(self) -> None:
        error = urllib.error.HTTPError("https://www.codex2api.com/v1/chat/completions", 524, "Timeout", {}, None)
        opener = FakeOpener(error)
        client = Codex2ApiClient("local-secret", opener=opener, max_retries=4)
        with self.assertRaisesRegex(ApiRequestError, "不自动重试"):
            client.list_models()
        self.assertEqual(len(opener.requests), 1)

    def test_parse_jsonl_requires_exact_fields(self) -> None:
        rows = parse_translation_jsonl(
            '```jsonl\n{"id":"a","translation":"/// 中文"}\n```'
        )
        self.assertEqual(rows, [{"id": "a", "translation": "/// 中文"}])
        with self.assertRaisesRegex(ToolError, "只能包含"):
            parse_translation_jsonl('{"id":"a","translation":"/// 中文","extra":1}')

    def test_parse_translation_values_maps_order_without_model_ids(self) -> None:
        self.assertEqual(
            parse_translation_values('{"translation":"/// 中文一"}\n{"translation":"/// 中文二"}'),
            ["/// 中文一", "/// 中文二"],
        )

    def test_chat_completion_splits_large_batch_and_keeps_order(self) -> None:
        opener = FakeOpener(
            FakeResponse(
                {"choices": [{"message": {"content": '{"translation":"/// 中文一"}'}}]},
                url="https://www.codex2api.com/v1/chat/completions",
            ),
            FakeResponse(
                {"choices": [{"message": {"content": '{"translation":"/// 中文二"}'}}]},
                url="https://www.codex2api.com/v1/chat/completions",
            ),
        )
        client = Codex2ApiClient("local-secret", opener=opener)
        batch = {
            "batch_id": "0001",
            "items": [{"id": "a", "source": "/// English 1"}, {"id": "b", "source": "/// English 2"}],
        }
        self.assertEqual(
            client.translate_batch(batch, "model-a", items_per_request=1),
            [{"id": "a", "translation": "/// 中文一"}, {"id": "b", "translation": "/// 中文二"}],
        )
        self.assertEqual(len(opener.requests), 2)
        request, _ = opener.requests[0]
        self.assertEqual(request.full_url, "https://www.codex2api.com/v1/chat/completions")
        payload = json.loads(request.data.decode("utf-8"))
        self.assertEqual(payload["model"], "model-a")
        self.assertFalse(payload["stream"])
        self.assertNotIn('"id"', payload["messages"][1]["content"])

    def test_chat_completion_rejects_wrong_chunk_line_count(self) -> None:
        opener = FakeOpener(
            FakeResponse(
                {
                    "choices": [
                        {
                            "message": {
                                "content": '{"translation":"/// 中文一"}\n{"translation":"/// 中文二"}'
                            }
                        }
                    ]
                },
                url="https://www.codex2api.com/v1/chat/completions",
            )
        )
        client = Codex2ApiClient("local-secret", opener=opener)
        batch = {"batch_id": "0001", "items": [{"id": "expected", "source": "/// English"}]}
        with self.assertRaisesRegex(ToolError, "输入有 1 行"):
            client.translate_batch(batch, "model-a")
        self.assertEqual(len(opener.requests), 1)

    def test_retry_after_429_then_success(self) -> None:
        headers = {"Retry-After": "0"}
        error = urllib.error.HTTPError("https://www.codex2api.com/v1/models", 429, "rate", headers, None)
        opener = FakeOpener(error, FakeResponse({"data": [{"id": "model-a"}]}))
        sleeps = []
        client = Codex2ApiClient("local-secret", opener=opener, sleep=sleeps.append, max_retries=1)
        self.assertEqual(client.list_models(), ["model-a"])
        self.assertEqual(sleeps, [0.0])

    def test_resume_skips_valid_files_and_replaces_invalid_file(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            batches = root / "batches"
            results = root / "results"
            batches.mkdir()
            results.mkdir()
            catalog = root / "catalog.jsonl"
            catalog_rows = []
            for number in (1, 2, 3):
                identifier = f"library/core/src/lib.rs:{number}:abcdef123456"
                source = f"/// Item {number}."
                catalog_rows.append(
                    {
                        "id": identifier,
                        "file": "library/core/src/lib.rs",
                        "line": number,
                        "kind": "outer",
                        "source": source,
                        "eligible": True,
                        "translation": None,
                        "source_sha256": __import__("hashlib").sha256(source.encode()).hexdigest(),
                    }
                )
                (batches / f"batch-{number:04d}.json").write_text(
                    json.dumps(
                        {
                            "schema_version": 1,
                            "batch_id": f"{number:04d}",
                            "items": [{"id": identifier, "source": source}],
                        },
                        ensure_ascii=False,
                    ),
                    encoding="utf-8",
                )
            write_jsonl(catalog, catalog_rows)
            write_jsonl(results / "batch-0001.jsonl", [{"id": catalog_rows[0]["id"], "translation": "/// 条目一。"}])
            write_jsonl(results / "batch-0002.jsonl", [{"id": catalog_rows[1]["id"], "translation": ""}])

            ready, missing, invalid = inspect_batch_range(batches, results, catalog, 1, 3)
            self.assertEqual(ready, [1])
            self.assertEqual(missing, [3])
            self.assertEqual(invalid, [2])

            class FakeClient:
                def __init__(self):
                    self.calls = []

                def translate_batch(self, batch, model):
                    self.calls.append((batch["batch_id"], model))
                    item = batch["items"][0]
                    return [{"id": item["id"], "translation": f"/// 中文 {batch['batch_id']}。"}]

            client = FakeClient()
            translated_batches, translated_rows, processed = translate_missing_batches(
                batches, results, catalog, 1, 3, "model-a", client
            )
            self.assertEqual((translated_batches, translated_rows, processed), (2, 2, [2, 3]))
            self.assertEqual(client.calls, [("0002", "model-a"), ("0003", "model-a")])
            self.assertEqual(
                json.loads((results / "batch-0001.jsonl").read_text(encoding="utf-8")),
                {"id": catalog_rows[0]["id"], "translation": "/// 条目一。"},
            )
            self.assertFalse((results / ".translate.lock").exists())

    def test_batch_response_must_match_exact_input_ids(self) -> None:
        class FakeClient:
            def translate_batch(self, batch, model):
                return [{"id": "wrong-id", "translation": "/// 不对"}]

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            batches = root / "batches"
            results = root / "results"
            batches.mkdir()
            catalog = root / "catalog.jsonl"
            identifier = "library/core/src/lib.rs:1:abcdef123456"
            source = "/// Example."
            row = {
                "id": identifier,
                "file": "library/core/src/lib.rs",
                "line": 1,
                "kind": "outer",
                "source": source,
                "eligible": True,
                "translation": None,
                "source_sha256": __import__("hashlib").sha256(source.encode()).hexdigest(),
            }
            write_jsonl(catalog, [row])
            (batches / "batch-0001.json").write_text(
                json.dumps({"schema_version": 1, "batch_id": "0001", "items": [{"id": identifier, "source": source}]}),
                encoding="utf-8",
            )
            with self.assertRaisesRegex(ToolError, "ID 与输入批次"):
                translate_missing_batches(batches, results, catalog, 1, 1, "model-a", FakeClient())
            self.assertFalse((results / "batch-0001.jsonl").exists())
            self.assertFalse((results / ".translate.lock").exists())


if __name__ == "__main__":
    unittest.main()
