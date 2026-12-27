# Rust 标准库中文翻译

Rust 1.101.0 标准库（`core`、`alloc`、`std`）文档的简体中文翻译，以及配套的工具：从源码提取文档注释、拆分翻译批次、校验译文、把译文套用回源码副本并重新生成文档。

## 在线阅读

- **中文文档（GitHub Pages）：<https://hearsay316.github.io/rust-stdlib-zh-CN/>**
- 官方英文文档：<https://doc.rust-lang.org/std/>

中文文档和官方文档的目录结构一样，`alloc/string/struct.String.html`、`core/primitive.u32.html` 这样的路径可以直接把域名换掉对照着看。页面上的搜索框可以用，输入条目名（例如 `Vec::push`）会列出 `core`、`alloc`、`std` 里的结果，结果里的描述是中文。rustdoc 自带的界面文字（Settings、Help、Summary、搜索页的 “In Names” 等）还是英文——这份 rustdoc 没有界面本地化的机制，只有文档正文是翻译的。

### 翻译原则

- 让初中生也能读懂：专业术语写成“术语（白话解释）”，例如“毒化（poisoning，出错的锁会被标记成不可用）”。
- 只有原文解释了设计原因时才翻译那段解释，不自己添加。
- 代码、类型名、函数名、trait 名、模块名和链接一律保持原样。
- 示例代码里写给读者看的注释也翻译（只翻不扩写）；注释掉的代码、程序输出、rustdoc 的特殊注释（`# hide`、`//~ ERROR` 等）不动。

### 当前进度

| 项目 | 数量 |
| --- | --- |
| 覆盖的源文件 | 829 个 |
| 译文 | 64,915 行（行文档 64,144，其中有 3,490 行是示例代码里的注释；另有 `#[doc = …]` 属性文档 123 行、Markdown 文件 648 行） |
| 翻译批次 | 2,015 批，全部通过校验 |
| 未提取 | 1 处 `/** … */` 块注释 |

已知问题和处理记录在 [`translations/1.101.0/qa-notes.txt`](translations/1.101.0/qa-notes.txt)。

## 仓库内容

- `src/rustdoc_zh/`：工具源码（`extract`、`pack`、`translate`、`status`、`commit`、`validate`、`apply` 等子命令）。
- `tools/`：免安装启动器 `rustdoc_zh.py`、改页面语言的 `set_html_lang.py`、发布脚本 `publish_pages.py`。
- `translations/1.101.0/`
  - `catalog.jsonl`：逐行翻译清单，带源文件、行号和稳定编号。
  - `batches/`：给模型翻译用的批次（原文）。
  - `results/`：译文结果，每批一个 `batch-NNNN.jsonl`。
  - `overlay/`：套用译文之后的源码副本，路径和 Rust 源码树一致（只含被翻译的文件）。
  - `qa-notes.txt`：质量检查记录和已知问题。
- `prompts/`、[`子智能体翻译须知.md`](子智能体翻译须知.md)：翻译规范和给子智能体的操作说明。
- `tests/`：单元测试。
- `gh-pages` 分支：生成的中文文档 HTML（在线阅读的就是它）。

## 生成中文文档

译文只是源码的覆盖层，要用 rustdoc 重新构建才能得到 HTML：

1. 复制一份 Rust 源码（至少要 `library/` 目录和根目录的 `Cargo.toml`、`Cargo.lock`），把 `translations/1.101.0/overlay/library/` 里的文件按相同路径覆盖进去。再把 `library/core`、`library/alloc`、`library/std` 三个目录里 `Cargo.toml` 的 `version = "0.0.0"` 改成 `version = "1.101.0"`：源码树里写的是占位符，官方发布时由构建工具填入真实版本号，不改的话每个页面侧栏都显示 `0.0.0`。
2. 安装和这份源码匹配的 nightly 工具链：`rustup toolchain install nightly-2026-12-26`。
3. 在 `library` 目录里**按 core → alloc → std 的顺序**构建，一个跑完再跑下一个：

```bash
rm -f target/doc/index.html
export RUSTC_BOOTSTRAP=1
export RUSTDOCFLAGS="-Zunstable-options --enable-index-page"
cargo +nightly-2026-12-26 doc --no-deps -p core
cargo +nightly-2026-12-26 doc --no-deps -p alloc
cargo +nightly-2026-12-26 doc --no-deps -p std --features std/backtrace,std/panic-unwind
```

生成的 HTML 在 `target/doc/` 里，打开其中的 `index.html` 即可。整份文档约 740 MB、6 万多个文件；三个 crate 各自重新生成一遍合计大约 1 分钟。更新译文之后先 `touch` 一下对应 crate 的 `src/lib.rs`，确保 cargo 重新运行 rustdoc。**每次重新构建之前都要先删掉站点首页 `target/doc/index.html`**（上面第一条命令）：三次构建每一次都会往这个已有的文件里再写一遍 crate 清单，不删的话首页会越写越乱（页面上直接出现 `li>` 这样的字，清单里还有重复的 crate）。删掉之后 rustdoc 会重新生成一份干净的。

4. 把页面语言改成中文：

```bash
python tools/set_html_lang.py --doc-dir <target/doc 的路径>
```

rustdoc 把每页的语言都写死成英文（`<html lang="en">`）。标成英文的话，浏览器挑中文字体、读屏软件朗读都会按英文的规则来。这个脚本只把 `<html>` 标签里的 `en` 换成 `zh-CN`，其余内容（包括开头的 `<!DOCTYPE html>`）一个字节都不动；每次重新构建之后都要再运行一遍，然后再发布。发布脚本会拒绝发布页面语言还是 `en`、开头不是 `<!DOCTYPE html>`、或者首页 `index.html` 的 crate 清单被写乱（不是一条完整的清单，或者里面有重复的 crate）的文档。

> **不要把这三个命令同时跑。** 三个 rustdoc 进程会抢同一个 `target/doc` 目录（尤其是 `core/`），互相覆盖的结果是：alloc、std 的页面里指向 core 的链接整批丢失，页面上文字还在，但点不动。

## 发布到 GitHub Pages

文档 HTML 放在独立的 `gh-pages` 分支上，主分支只放工具和译文。`tools/publish_pages.py` 会在上一版的基础上提交，内容没变的文件不会重新上传：

```powershell
python tools\publish_pages.py --doc-dir <第 3 步里 target\doc 的路径> --version 1.101.0 --push
```

不加 `--push` 只在本地提交。脚本会打印相比上一版新增、变化、删除了多少个文件；想看具体是哪些文件，用 `git diff-tree -r --name-status gh-pages~1 gh-pages`（不要用 `git show --stat`，六万多个文件要算很久）。第一次发布前要在仓库的 **Settings → Pages** 里把 Source 设为 **Deploy from a branch**，分支选 `gh-pages`、目录选 `/(root)`。脚本会自动加上空的 `.nojekyll`，GitHub Pages 就不会用 Jekyll 处理这些文件。推送之后要等几分钟到十几分钟才会在线上生效。

## 工具用法

### 环境

- Windows 10/11
- Python 3.12 或更新版本
- Rust 源码下载完成后，目录中应有 `library/core/src`、`library/alloc/src`、`library/std/src`

支持 `///`、`//!` 行文档，`#[doc = "…"]` 属性里的文档，以及被 `#[doc = include_str!(…)]` 引入的 Markdown 文件。整份源码里只有 1 处 `/** … */` 块注释没有提取。Rust 源码目录只作为输入，不会被工具直接修改。

### 安装

在 PowerShell 中进入项目目录：

```powershell
cd <项目目录>
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e .
```

检查命令：

```powershell
.\.venv\Scripts\rustdoc-zh.exe --help
```

### 工作流程

#### 1. 提取文档

```powershell
.\.venv\Scripts\rustdoc-zh.exe extract `
  --source <Rust 源码目录> `
  --rust-version 1.101.0 `
  --output translations\1.101.0
```

会生成：

- `catalog.jsonl`：逐行翻译清单，带源文件、行号、稳定编号和译文槽位。
- `manifest.json`：Rust 版本、目标 crate 和指定翻译模型。
- `coverage.json`：扫描数量及暂不支持文档写法的提醒。

源码更新后，重新 `extract` 再运行 `pack --append`，只会把新出现的可翻译行打包成新的批次，已有批次不动。

#### 2. 拆分翻译批次

```powershell
.\.venv\Scripts\rustdoc-zh.exe pack `
  --catalog translations\1.101.0\catalog.jsonl `
  --output translations\1.101.0\batches `
  --max-chars 10000
```

旧批次文件里保留了最初的 GLM 元数据；通过 Codex2API 翻译时，以 `models` 返回的模型 ID 为准。翻译风格要求写在 [`prompts/glm-5.4-max-zh.md`](prompts/glm-5.4-max-zh.md) 中，联网命令使用相同的中文规则，不会把旧的 GLM 模型参数发给新服务。

#### 3. 安全配置并通过 API 续翻

聊天中发送过的旧 API key 应先在服务端撤销并轮换。不要再把新 key 发到聊天里，也不要提交、截图或分享 `.env.local`。

在项目目录中复制示例配置并本机编辑：

```powershell
Copy-Item .env.example .env.local
notepad .env.local
```

把新 key 放在 `CODEX2API_API_KEY=` 后面，保存后关闭记事本。`.env.local` 已加入 `.gitignore`；也可以在启动工具的 PowerShell 进程里设置同名环境变量，环境变量优先于文件。

先列出服务实际提供的模型 ID：

```powershell
.\.venv\Scripts\rustdoc-zh.exe models
```

先做不联网的范围预检：

```powershell
.\.venv\Scripts\rustdoc-zh.exe translate `
  --catalog translations\1.101.0\catalog.jsonl `
  --batches translations\1.101.0\batches `
  --output translations\1.101.0\results `
  --start 1 --end 377
```

根据 `models` 返回的准确 ID 选择模型。先对一个缺批试跑（会实际发送请求并产生费用）：

```powershell
.\.venv\Scripts\rustdoc-zh.exe translate `
  --catalog translations\1.101.0\catalog.jsonl `
  --batches translations\1.101.0\batches `
  --output translations\1.101.0\results `
  --start 1 --end 377 `
  --model <模型ID> --limit 1 --execute
```

试跑通过后，去掉 `--limit 1` 再继续同一范围。工具会跳过已存在且校验通过的结果；缺失批次以及结构无效的结果会重新生成。请求按顺序执行；遇到认证错误、模型/接口不匹配或重试耗尽会停止。API 请求会把待译文档片段发到 Codex2API，并通过本机代理 `http://127.0.0.1:10808` 连接；工具不会修改系统代理设置。

#### 4. 手动或由子智能体翻译

不通过 API 时，可以由人或模型的子智能体直接翻译。不需要安装，用项目里的启动器即可，它默认指向 `translations\1.101.0`。具体做法见 [`子智能体翻译须知.md`](子智能体翻译须知.md)。

查看某些批次的状态（有效、缺失、无效及原因）：

```powershell
python tools\rustdoc_zh.py status --numbers 84-91 --errors
```

指定的批次全部有效时退出码为 0，否则为 1。提交一个批次分两步：先写一个 UTF-8 文本文件，例如 `translations\1.101.0\drafts\batch-0084.txt`，第 i 行写批次第 i 条 `source` 的译文（一行对一行，保留行首缩进和 `///`、`//!`）；再运行：

```powershell
python tools\rustdoc_zh.py commit --number 84 --file translations\1.101.0\drafts\batch-0084.txt
```

`commit` 按顺序把译文行和批次条目配对并校验，通过后写入 `results\batch-0084.jsonl`；不通过时不会改动已有结果。已经有效的结果默认不会被覆盖，除非加 `--force`。`drafts\` 目录在 `.gitignore` 里，不会进仓库。

#### 5. 校验译文

```powershell
.\.venv\Scripts\rustdoc-zh.exe validate `
  --catalog translations\1.101.0\catalog.jsonl `
  --translations translations\1.101.0\results
```

只想先检查部分批次时，加 `--allow-incomplete`。

#### 6. 生成源码副本

```powershell
.\.venv\Scripts\rustdoc-zh.exe apply `
  --source <Rust 源码目录> `
  --catalog translations\1.101.0\catalog.jsonl `
  --translations translations\1.101.0\results `
  --output translations\1.101.0\overlay
```

输出目录只包含被翻译的 `.rs` 和 `.md` 文件，路径与 Rust 源码树一致。它不会写回 `<Rust 源码目录>`。如果某个译文文件已存在，需要显式加 `--force` 才会覆盖。译文还不全时可以加 `--allow-missing` 先预览：没有译文的行保留原文。

## 校验规则

- 每个源文档行只能对应一个译文行，保留原缩进、`///`/`//!` 标记和换行格式。
- 代码围栏里的代码本身不进入翻译批次，清单里标成示例代码的行必须原样保留。示例代码里写给读者看的注释除外（整行的 `//`、代码后面的行尾 `//`，以及示例里展示的 `///`、`//!`）：它们带 `comment` 标记进入批次，译文必须原样保留 `//` 和它前面的内容（缩进、代码、注释符号），只翻译 `//` 后面的说明，这一部分只翻不扩。隐藏行（`# ` 开头）、`// hide` 这类 rustdoc 特殊注释、被注释掉的代码和程序输出不进入批次。
- 行内反引号代码、链接目标、网址和 HTML 标签受保护，译文里的必须和原文一致。`[译文][`名字`]` 这种写法里，标签内的代码段就是原文 [`名字`] 里的那个，不算多出来的。
- 链接引用定义 `[标签]: 地址` 必须原样保留；地址写在下一行时，两行都原样保留。地址和提示文字会原样写进 HTML，差一个标点链接就打不开。
- **所有方括号链接的标签都要保留。** 定义过的标签换了就找不到定义；没定义过的（包括 [`名字`]）rustdoc 会直接拿标签当条目路径去找，翻译了就对不上条目。想在链接里显示译文，写成 `[译文][原标签]`。普通文字里的方括号要转义写成 `\[…\]`，否则 rustdoc 会把它当成链接去找条目，找不到就是一条警告。
- 链接可以挪到同一段里的另一行（渲染时段落内的换行只是空格），按整段合计检查；不能跨段落挪。
- 原文有 4 个以上英文单词的行，如果译文和原文完全相同，报“疑似没有翻译”（引用定义行除外）。
- 回写前重新核对源行；源码版本或行内容变化时拒绝应用，需重新提取。
- JSONL 清单中的路径会检查，拒绝绝对路径和 `..` 路径。
- 逐批校验时会把别的批次里已有的译文拿来当上下文，因为一个段落可能被切在两个批次里。

译文里的小节标题是中文（例如 `# 安全要求`），而原文的页内链接（例如 `[Safety](#safety)`）指向的是按英文标题生成的锚点。`apply` 会给这些译过的标题补上英文锚点，写成 `# <a id="safety"></a>安全要求`；rustdoc 会把它原样输出到 HTML，所以新旧两种链接都能跳转。锚点的 id 按 rustdoc 的规则（`src/librustdoc/html/markdown.rs` 里的 `slugify` 和 `IdMap::derive`）从英文标题算出，同一文档里重复的标题依次加 `-1`、`-2`。

**已知限制：** 这里是按每个条目自己的文档编号的，而一页上可能有多个条目都有 `# Safety` 这样的标题，于是同一页里会出现重复的 `id`（约 560 页）。点击这类链接会跳到页面上第一个同名标题。要彻底解决需要改成按整页编号。

## 测试

```powershell
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
```

## 许可证

工具代码和译文都采用 `MIT OR Apache-2.0` 双许可证，见 [LICENSE-MIT](LICENSE-MIT) 和 [LICENSE-APACHE](LICENSE-APACHE)。译文派生自 [The Rust Project Developers](https://github.com/rust-lang/rust) 的标准库文档，版权归其所有；译文中的错误由译者负责，和 Rust 项目无关。
