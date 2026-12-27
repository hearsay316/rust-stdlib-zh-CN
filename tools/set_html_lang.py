"""把生成的文档 HTML 里的 <html lang="en"> 改成 <html lang="zh-CN">。

用法（在项目目录里）：
    python tools/set_html_lang.py --doc-dir <rustdoc 生成的 doc 目录>

rustdoc 把页面语言写死成 en。中文页面标成英文，浏览器挑中文字体、读屏软件朗读都会按英文的规则来。
每次重新构建文档之后都要再运行一遍（rustdoc 每次都会重新生成全部 HTML），然后再发布。
只把 <html> 这一个标签里的 en 换成 zh-CN，其它内容（包括开头的 <!DOCTYPE html>）一个字节都不动；
已经是 zh-CN 的文件不会重写。
"""

import argparse
import re
from pathlib import Path

# <html lang="en"> 或者 <html lang="en" 其它属性>；只认 <html 这个标签
ENGLISH_HTML = re.compile(rb'<html lang="en"(?=[\s>/])')
CHINESE_HTML = b'<html lang="zh-CN"'
DOCTYPE = b"<!DOCTYPE html>"


def convert(data: bytes) -> bytes | None:
    """返回改好页面语言的文件内容；文件里没有 <html lang="en"> 时返回 None（调用方不重写）。"""
    match = ENGLISH_HTML.search(data)
    if match is None:
        return None
    # 就地替换这一个标签。不能按“文件以 <html lang="en"> 开头”去切片：rustdoc 的文件开头是 <!DOCTYPE html>，
    # 和它恰好一样长，按长度切会把 DOCTYPE 吃掉，浏览器就会按怪异模式排版
    return data[: match.start()] + CHINESE_HTML + data[match.end() :]


def main() -> None:
    parser = argparse.ArgumentParser(description="把文档 HTML 的页面语言改成 zh-CN")
    parser.add_argument("--doc-dir", required=True, type=Path, help="rustdoc 生成的 doc 目录（里面有 index.html）")
    options = parser.parse_args()
    doc_dir = options.doc_dir.resolve()
    if not (doc_dir / "index.html").is_file():
        raise SystemExit(f"{doc_dir} 里没有 index.html，不像 rustdoc 生成的 doc 目录")
    checked = changed = already = other = broken = 0
    broken_example = None
    for path in sorted(doc_dir.rglob("*.html")):
        data = path.read_bytes()
        checked += 1
        # 普通页面都以 DOCTYPE 开头；改完之后的文件也必须还是这样
        if data.startswith(DOCTYPE):
            converted = convert(data)
            if converted is None:
                if CHINESE_HTML in data[:500]:
                    already += 1
                else:
                    other += 1
            else:
                if not converted.startswith(DOCTYPE):
                    broken += 1
                    broken_example = broken_example or str(path)
                else:
                    path.write_bytes(converted)
                    changed += 1
        else:
            other += 1
    print(f"检查了 {checked} 个 HTML，改成 zh-CN 的 {changed} 个，本来就是 zh-CN 的 {already} 个，没有改动的 {other} 个")
    if other:
        print("没有改动的文件不是以 <!DOCTYPE html> 开头的 rustdoc 普通页面（多半是 404 之类的特殊页）。")
    if broken:
        raise SystemExit(f"有 {broken} 个文件改完之后开头不是 DOCTYPE，例如 {broken_example}，这些文件没有写入，请检查")


if __name__ == "__main__":
    main()
