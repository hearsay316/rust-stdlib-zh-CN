"""把本地构建好的中文文档发布到 GitHub Pages。

用法（在项目目录里）：
    python tools/publish_pages.py --doc-dir <rustdoc 生成的 doc 目录> --version 1.101.0 [--push] [--force]

做法：在当前仓库里维护一个只放文档 HTML 的独立分支（默认叫 gh-pages）。每次发布都在上一版的基础上提交，
内容没变的文件不会重新上传；当前分支的工作区和暂存区都不受影响。另外补一个空的 .nojekyll，让 GitHub Pages
跳过 Jekyll，原样发布 rustdoc 生成的文件。

第一次使用前，要在仓库的 Settings → Pages 里把 Source 设为 Deploy from a branch，分支选 gh-pages、目录选 /(root)。
发布成功后，在线地址是 https://<GitHub 用户名>.github.io/<仓库名>/。
"""

import argparse
import os
import re
import subprocess
import tempfile
from collections import Counter
from datetime import date
from pathlib import Path

# 首页（--enable-index-page 生成的 index.html）的正文只有一条 crate 清单。
# 三个 crate 分三次构建时，每一次 rustdoc 都会往已有的 index.html 里再写一遍清单：
# 重新构建前不先删掉这个文件，它就会被越写越乱（页面上直接显示出 li> 这样的字）。
CRATE_LIST_RE = re.compile(
    rb'<section id="main-content"[^>]*><div class="main-heading"><h1>List of all crates</h1>'
    rb'<rustdoc-toolbar></rustdoc-toolbar></div>'
    rb'<ul class="all-items">((?:<li><a href="[^"]+/index\.html">[^<]+</a></li>)*)</ul></section>'
)
CRATE_RE = re.compile(rb'<li><a href="[^"]+/index\.html">([^<]+)</a></li>')


def check_crate_list(index: bytes) -> str | None:
    """首页的 crate 清单不对时返回说明，没问题返回 None。"""
    lists = CRATE_LIST_RE.findall(index)
    if len(lists) != 1:
        return "首页 index.html 的 crate 清单不是一条干净的列表"
    names = CRATE_RE.findall(lists[0])
    if not names or len(names) != len(set(names)):
        return "首页 index.html 里的 crate 有重复"
    return None


def git(*args: str, env: dict[str, str] | None = None, cwd: Path | None = None, stdin: bytes | None = None) -> str:
    # 不做换行符转换，不管全局的 core.autocrlf 设成了什么
    result = subprocess.run(
        ["git", "-c", "core.autocrlf=false", *args], env=env, cwd=cwd, input=stdin, capture_output=True, check=False
    )
    if result.returncode != 0:
        raise SystemExit(f"git {' '.join(args)} 失败：\n{result.stderr.decode('utf-8', 'replace')}")
    return result.stdout.decode("utf-8", "replace").strip()


def main() -> None:
    parser = argparse.ArgumentParser(description="把本地构建好的中文文档发布到 GitHub Pages")
    parser.add_argument("--doc-dir", required=True, type=Path, help="rustdoc 生成的 doc 目录（里面有 index.html）")
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parent.parent, help="项目目录，默认是本脚本的上一级")
    parser.add_argument("--branch", default="gh-pages", help="存放文档的分支，默认 gh-pages")
    parser.add_argument("--version", required=True, help="写进提交说明的版本，例如 1.101.0")
    parser.add_argument("--push", action="store_true", help="提交之后推送到 origin；不加就只在本地提交")
    parser.add_argument("--force", action="store_true", help="推送时允许覆盖远端分支上不一样的历史")
    options = parser.parse_args()

    doc_dir = options.doc_dir.resolve()
    if not (doc_dir / "index.html").is_file():
        raise SystemExit(f"{doc_dir} 里没有 index.html，不像 rustdoc 生成的 doc 目录")
    with (doc_dir / "index.html").open("rb") as stream:
        head = stream.read(400)
    if not head.startswith(b"<!DOCTYPE html>"):
        # 开头的 DOCTYPE 一旦丢了，浏览器就按怪异模式排版，<head> 里的样式和脚本也放不对位置
        raise SystemExit("index.html 开头不是 <!DOCTYPE html>，文件被改坏了：请重新构建文档、改页面语言之后再发布")
    if b'<html lang="en">' in head:
        # rustdoc 把页面语言写死成 en；中文站点应该是 zh-CN，先改再发
        raise SystemExit("文档的页面语言还是 en：先运行 python tools/set_html_lang.py --doc-dir <同一个目录>，再来发布")
    problem = check_crate_list((doc_dir / "index.html").read_bytes())
    if problem:
        raise SystemExit(
            f"{problem}：多半是重新构建前没有删掉旧的 index.html。"
            "请删除文档目录里的 index.html，重新构建文档、改页面语言之后再发布"
        )
    repository = options.repo.resolve()
    git_dir = Path(git("rev-parse", "--git-dir", cwd=repository))
    if not git_dir.is_absolute():
        git_dir = repository / git_dir
    ref = f"refs/heads/{options.branch}"
    # 索引文件放在仓库外面，不碰当前分支的暂存区；工作区直接指向 doc 目录，不用复制 700 多 MB
    handle, index = tempfile.mkstemp(prefix="publish-index-")
    os.close(handle)
    env = dict(os.environ, GIT_DIR=str(git_dir), GIT_WORK_TREE=str(doc_dir), GIT_INDEX_FILE=index)
    try:
        previous = subprocess.run(["git", "rev-parse", "--verify", "--quiet", ref], env=env, capture_output=True, check=False)
        parent = previous.stdout.decode("utf-8", "replace").strip() if previous.returncode == 0 else ""
        git("read-tree", parent if parent else "--empty", env=env)
        git("add", "-A", "-f", ".", env=env, cwd=doc_dir)
        # 空文件 .nojekyll：直接写成对象加进索引，doc 目录里不用多出文件
        blob = git("hash-object", "-w", "--stdin", env=env, stdin=b"")
        git("update-index", "--add", "--cacheinfo", f"100644,{blob},.nojekyll", env=env)
        tree = git("write-tree", env=env)
        files = len(git("ls-tree", "-r", "--name-only", tree, env=env).splitlines())
        arguments = ["commit-tree", tree, "-m", f"中文文档 {options.version}（{date.today().isoformat()}）"]
        if parent:
            arguments[1:1] = ["-p", parent]
        commit = git(*arguments, env=env)
        git("update-ref", ref, commit, env=env)
    finally:
        Path(index).unlink(missing_ok=True)

    if parent:
        # 只比对对象编号，不逐个比对文件内容：六万多个 HTML 逐个 diff 要好几分钟
        changes = Counter(line[0] for line in git("diff-tree", "-r", "--name-status", parent, commit, env=env).splitlines())
        print(
            f"分支 {options.branch} 已提交 {commit[:10]}：共 {files} 个文件，"
            f"相比上一版新增 {changes['A']} 个、内容变化 {changes['M']} 个、删除 {changes['D']} 个"
        )
    else:
        print(f"分支 {options.branch} 已提交 {commit[:10]}：首次发布，共 {files} 个文件")
    if not options.push:
        print("没有加 --push，所以还没有推送。确认无误后重新运行并加上 --push。")
        return
    push = ["push", "origin", options.branch]
    if options.force:
        push.insert(2, "--force")
    print(git(*push, cwd=repository))
    remote = git("remote", "get-url", "origin", cwd=repository)
    # 远端地址形如 https://github.com/用户名/仓库名.git 或 git@github.com:用户名/仓库名.git
    owner, name = remote.split("github.com")[-1].strip(":/").removesuffix(".git").split("/")[-2:]
    print(f"GitHub Pages 地址（发布后几分钟到十几分钟生效）：https://{owner}.github.io/{name}/")


if __name__ == "__main__":
    main()
