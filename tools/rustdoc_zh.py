"""免安装启动器：直接运行源码，并默认使用本项目的 translations/1.101.0 目录。

    python tools/rustdoc_zh.py status --numbers 84-91 --errors
    python tools/rustdoc_zh.py commit --number 84 --file translations/1.101.0/drafts/batch-0084.txt
"""
from __future__ import annotations

import sys
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parents[1]
TRANSLATIONS = PROJECT_ROOT / "translations" / "1.101.0"
DEFAULT_PATHS = {
    "--catalog": TRANSLATIONS / "catalog.jsonl",
    "--batches": TRANSLATIONS / "batches",
    "--output": TRANSLATIONS / "results",
}


def main(argv: list[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    if args and args[0] in {"status", "commit", "draft", "fix-labels", "validate", "translate"}:
        for flag, path in DEFAULT_PATHS.items():
            if flag not in args:
                args += [flag, str(path)]
    sys.path.insert(0, str(PROJECT_ROOT / "src"))
    from rustdoc_zh.cli import main as cli_main

    return cli_main(args)


if __name__ == "__main__":
    raise SystemExit(main())
