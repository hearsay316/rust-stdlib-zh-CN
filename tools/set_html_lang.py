"""把生成的文档 HTML 里的 <html lang="en"> 改成 <html lang="zh-CN">。

用法（在项目目录里）：
    python tools/set_html_lang.py --doc-dir <rustdoc 生成的 doc 目录>

rustdoc 把页面语言写死成 en。中文页面标成英文，浏览器挑中文字体、读屏软件朗读都会按英文的规则来。
每次重新构建文档之后都要再运行一遍（rustdoc 每次都会重新生成全部 HTML），然后再发布。
只改 <html> 这一个标签，其它内容原样不动；已经是 zh-CN 的文件不会重写。
"""

import argparse
from pathlib import Path

OLD = b'<html lang="en">'
NEW = b'<html lang="zh-CN">'


def main() -> None:
    parser = argparse.ArgumentParser(description="把文档 HTML 的页面语言改成 zh-CN")
    parser.add_argument("--doc-dir", required=True, type=Path, help="rustdoc 生成的 doc 目录（里面有 index.html）")
    options = parser.parse_args()
    doc_dir = options.doc_dir.resolve()
    if not (doc_dir / "index.html").is_file():
        raise SystemExit(f"{doc_dir} 里没有 index.html，不像 rustdoc 生成的 doc 目录")
    checked = changed = other = 0
    for path in sorted(doc_dir.rglob("*.html")):
        with path.open("rb") as stream:
            head = stream.read(400)
        checked += 1
        if NEW in head:
            continue
        if OLD not in head:
            other += 1
            continue
        data = path.read_bytes()
        path.write_bytes(NEW + data[len(OLD) :])
        changed += 1
    print(f"检查了 {checked} 个 HTML，改成 zh-CN 的 {changed} 个，开头既不是 en 也不是 zh-CN 的 {other} 个")
    if other:
        print("这些文件不是 rustdoc 的普通页面（多半是 404 之类的特殊页），没有改动。")


if __name__ == "__main__":
    main()
