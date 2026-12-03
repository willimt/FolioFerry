<div align="center">
  <img src="assets/icons/PaperSail.png" alt="PaperSail 图标" width="72" />
  <h1>PaperSail</h1>
  <p>面向 Windows x64 的原生 PDF 阅读器与 Markdown 排版工作台，基于 Rust、GPUI 与 PDFium 构建。<br />轻量低内存、秒级启动，专注多文档对照阅读、离线查词、可逆原文档批注与 Markdown → Typst/PDF 出版级导出。</p>
  <p>
    <strong>简体中文</strong> ·
    <a href="README.en.md">English</a> ·
    <a href="#安装与下载">安装与下载</a> ·
    <a href="https://github.com/willimt/PaperSail/releases/latest">最新发行版</a> ·
    <a href="https://github.com/willimt/PaperSail/issues">反馈问题</a>
  </p>
</div>

---

[特性一览](#特性一览) · [安装与下载](#安装与下载) · [快捷键与鼠标操作](#快捷键与鼠标操作) · [设置、安全与增量更新](#设置安全与增量更新) · [从源码构建](#从源码构建) · [作者与第三方许可](#作者与第三方许可)

## 特性一览

### 阅读体验与多文档对照

![PaperSail 分栏参考页对照视图：左侧阅读第 2 页正文，右侧固定第 1 页图解与河道示意图，支持独立缩放与右侧滚动条拖拽](docs/design/reference-reading.png)

- **多标签与四种阅读布局**：支持连续滚动、单页浏览、双页并排与双页含封面布局；提供高对比度文字增强、全屏（`F11`）与专注模式（`Ctrl+Shift+J`）。
- **右侧可拖拽进度条与导航历史**：阅读区右侧提供平滑可拖拽的垂直进度滚动条，实时映射阅读进度；支持目录大纲、个人书签、页面缩略图，以及通过 `Alt+←` / `Alt+→` 或**鼠标侧键（前进 / 后退）**在跳转历史间快速往返。
- **固定参考页对照**：在目录项上右键「在参考页打开」，或通过工具栏与搜索结果将任意页面或章节固定至分栏一侧，两侧独立缩放与滚动，适合论文图表核对、公式对照与跨章节阅读。
- **优先级调度与高倍分块缓存**：PDF 工作线程按「可见页与交互 > 后台缩略图与全文搜索」三级优先级异步调度；高倍率缩放采用有界分块缓存按需渲染，保持低内存占用与流畅滚动。

### 文本选择、检索与离线查词

![PaperSail 柔圆角文本选区高亮与离线英汉词典原地查词浮窗](docs/design/offline-lookup.png)

- **自然统一的文本选区高亮**：同行字符与中英文标点保持统一行高与平滑无缝合并渲染，支持柔和圆角高亮显示。
- **全文检索与透明框选截图**：`Ctrl+F` 即时高亮并列出命中上下文；区域截图工具采用外部柔和压暗、选区内完全透明清晰的视野设计，支持高分辨率导出 PNG 或直接复制到剪贴板。
- **离线外文查词与自定义词表**：选中英文单词或短语按 `Ctrl+Shift+D`（或在「设置 → 词典与查词」开启双击查词）即可原地弹出释义。内置随包分发的 `dictionaries/sumatra-text-v1.pack.gz`（支持 `PAPERSAIL_DICTIONARY_PACK` 覆盖），并可导入优先命中的 UTF-8 TSV 个人/团队术语表。[词典来源说明](assets/dictionary/SumatraDict-NOTICE.txt)

### 批注编辑与文档工具

![PaperSail 深色 Zed 工作区：多标签阅读、左侧页面缩略图导航与右侧批注工具及签名面板|1000](docs/design/reader-workspace.png)

- **完整批注与自由排版文本框**：支持多色荧光高亮、下划线/删除线/波浪线、附注、手绘笔迹与几何图形；页内文本框支持独立选择字体与字号、预设色块与系统拾色器改色，以及左右拖拽边缘自由拉伸宽度与自动重排。
- **手写签名、加密解锁与修改保存**：支持在设置中预存 3 个手写签名位并一键插入页面；支持受密码保护 PDF 的解锁阅读，以及批注副本（`Ctrl+S`）与原文件写回保存。
- **页面整理与非阻塞系统打印**：内置页面旋转、删除、重排、合并等文档工具；打印对话框在独立系统线程打开，提交打印作业时不阻塞当前阅读窗口。

### Markdown 转 Typst / PDF 排版输出

![PaperSail 原生 Markdown 转 Typst / PDF 转换窗口：左侧支持多文件队列，右侧提供模板切换、YAML Frontmatter 元数据编辑、输出设置与 Typst 引擎状态检测](docs/design/markdown-converter.png)

- **多入口呼出与原地无感刷新**：直接将 `.md` / `.markdown` 文件拖入窗口，或从欢迎页、文档工具面板与命令面板（`Ctrl+Shift+P`）打开独立转换窗口；支持多文件批量队列，转换完成后自动在 PaperSail 打开或保留当前阅读位置原地刷新目标 PDF（若该标签页有未保存批注会自动拦截保护）。
- **三套双语内置模板与自定义模板库**：内置 **正式规格书 / 手册**、**现代技术文档** 与 **简洁汇报 / 纪要**（中英文界面自适应）；支持导入单文件 `.typ` 或 `.zip` 模板包（自动校验防 Zip Slip 与路径穿越，并向 Typst 注入模板目录 `--font-path` 以加载自带字体），支持复制定制、导出 `.zip` 分享，以及占位符模式与通用 Typst 模板兼容模式。
- **YAML Frontmatter 可视化编辑与无损写回**：自动解析文档头与首个一级标题生成封面、目录、副标题、作者与日期；支持将调整后的排版参数写回 Markdown Frontmatter，按块原样保留多行列表（如 `tags`）、嵌套字段、注释及 CRLF/LF 换行格式。
- **富文本、Mermaid 图表与图文链接完整还原**：
  - **离线 Mermaid 渲染**：随包内置 `tools/mermaid.min.js.gz`，在批量转换中复用单实例无头 Edge / Chrome（CDP）按 `2x` / `3x` 分辨率截图并用固定宽高比适配版心，支持超时保护与随时取消回退。
  - **复杂 Markdown 排版**：支持 CJK 自适应列宽三线表/斑马纹表格（超长表格支持跨页续排）、任务清单、脚注、GFM Callout 提示框（`NOTE`/`TIP`/`IMPORTANT`/`WARNING`/`CAUTION`）以及常见 LaTeX 数学公式映射。
  - **全场景图片处理**：支持相对路径、`file:///` 本地图片、内嵌 `data:image/`（Base64 位图与 SVG），并自动并发下载 Markdown 中的远程 `http(s)://` 图片（按文件魔数识别格式并基于 URL 哈希复用缓存，失败时安全降级为链接）；自动将段落中的大图拆分为居中防截断块避免两端对齐拉伸文字，同时兼容 Obsidian `|宽度` 写法。
  - **页内章节锚点跳转**：自动为标题生成 `<md-h-N>` 标签，使 `[章节名](#流程图)`、URL 编码锚点及同名 `-1`/`-2` 锚点导出 PDF 后可点击直达对应章节；无效相对站内路径则安全退回普通文本。
- **轻量引擎发现与一键下载**：主安装包不捆绑 `typst.exe` 以保持体积极简；按「环境变量 `PAPERSAIL_TYPST_BIN` / 手动指定 → 便携 `tools\` 目录 → `%LOCALAPPDATA%\PaperSail\tools\` → 系统 `PATH`」自动探测，缺失时支持应用内通过 WinHTTP 一键下载官方发行包并校验 SHA-256。

## 安装与下载

适用于 **64 位 Windows 10 / 11**，无需预先安装任何运行时环境。

| 获取方式 | 下载地址与说明 |
| --- | --- |
| 安装版（推荐） | [下载 `PaperSail-windows-x64-setup.exe`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64-setup.exe)<br />支持自定义安装目录、开始菜单/桌面快捷方式与 Windows「已安装的应用」卸载，亦支持 `/VERYSILENT` 静默部署。 |
| 便携版 ZIP | [下载 `PaperSail-windows-x64.zip`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64.zip)<br />完整解压后直接运行 `PaperSail.exe`（请保持同目录下的 `pdfium.dll`、`dictionaries\`、`tools\` 与 `licenses\` 完整）。 |

> 历史版本的完整变更日志与校验包可在 [GitHub Releases](https://github.com/willimt/PaperSail/releases) 查看。

## 快捷键与鼠标操作

可在 **设置（`Ctrl+,`）→ 快捷键** 中按功能名称或按键组合实时检索全部快捷键；常用操作如下：

| 操作 | 快捷键 / 鼠标 |
| --- | --- |
| 打开 PDF / 关闭当前标签 / 恢复刚关闭标签 | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| 切换下一个 / 上一个标签页 | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| 页内查找 / 跳转到指定页 | `Ctrl+F` / `Ctrl+G` |
| 跳转历史后退 / 前进 | `Alt+←` / `Alt+→` 或 鼠标左侧后退 / 前进键 |
| 添加书签 / 查询选中词释义 | `Ctrl+D` / `Ctrl+Shift+D` |
| 连续滚动 / 单页 / 双页 / 双页含封面 | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| 专注模式 / 全屏阅读 / 导航侧栏 | `Ctrl+Shift+J` / `F11` / `F12` |
| 撤销 / 重做批注编辑 | `Ctrl+Z` / `Ctrl+Y` |
| 保存带批注副本 / 打印文档 | `Ctrl+S` / `Ctrl+P` |
| 打开命令面板 / 打开设置窗口 | `Ctrl+Shift+P` / `Ctrl+,` |

## 设置、安全与增量更新

![PaperSail 原生设置窗口：提供外观、阅读、批注与手写签名、词典与查词、文件与隐私、快捷键及更新与关于七大分类](docs/design/native-settings-window.png)

按 `Ctrl+,` 打开原生设置窗口，支持**简体中文 / English**、**Zed / 雾蓝 / 暖墨 / 自定义配色**、跟随系统明暗模式以及 8–16 pt 任意系统字体。

- **全本地离线核心**：PDF 解析、渲染、搜索、批注编辑、查词与本地 Markdown/Mermaid 排版均在本机完成；仅在主动/定时检查更新、点击「自动下载 Typst」，或转换包含远程 `http(s)://` 图片链接的 Markdown 文档时才会按需发起网络请求。
- **可配置本机数据目录**：偏好设置、阅读位置、书签、签名与离线草稿默认存放在 `%LOCALAPPDATA%\PaperSail`（可通过 `PAPERSAIL_DATA_DIR` 覆盖），可在「设置 → 文件与隐私」一键打开。
- **DPAPI 加密草稿保护**：未正式写回原 PDF 的离线批注草稿通过 Windows DPAPI 加密保存在本机；启动时自动清理超过 90 天未修改的旧草稿，也可随时手动清理残留草稿。
- **增量更新、一键重启与任务栏一致启动**：
  - 安装版与便携版均支持应用内并发分块增量更新，所有分块校验 SHA-256（构建期注入 `PAPERSAIL_UPDATE_PUBKEY` 时进一步执行基于 Windows CNG 的 ECDSA P-256 清单验签）。
  - 更新就绪后可直接在设置界面点击 **「立即重启」**，待批注与进度安全落盘后自动切换至新版本。
  - 窗口声明统一的 Windows `AppUserModelID` 与根启动器重启动命令，无论从桌面、开始菜单还是任务栏固定快捷方式启动，都会自动引导至最新激活版本。

## 从源码构建

### 本地开发与测试

在 Windows x64 上安装 **Rust stable（MSVC 工具链）**、Visual Studio **使用 C++ 的桌面开发**工作负载以及 Windows SDK，然后在仓库根目录执行：

```powershell
.\scripts\get-pdfium.ps1
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

`get-pdfium.ps1` 会拉取固定版本的 PDFium 并校验 SHA-256 后写入 `vendor/pdfium/`。

### 打包发行产物

一键构建便携压缩包与 Windows 安装程序（安装程序需要 Inno Setup 6.5 或更高版本）：

```powershell
.\scripts\build-release.ps1
```

产物输出至 `%LOCALAPPDATA%\PaperSail\Releases\Current`（包含 `PaperSail\`、`PaperSail-windows-x64.zip` 与 `PaperSail-windows-x64-setup.exe`）；若本地已缓存 Cargo 依赖与 PDFium，可传入 `-Offline`。模块结构、CI 工作流及更新源签名说明详见 [仓库维护指南](docs/README.md) 与 [开发计划](docs/开发计划.md)。

## 作者与第三方许可

PaperSail 由 **willimt** 独立开发与维护（© 2026 willimt）。每个发行包内均附带完整的 `licenses\` 目录，说明 PDFium、Rust 依赖与词典数据的来源及授权（也可在「设置 → 更新与关于 → 查看许可」中打开）：

- [SumatraDict 来源说明](assets/dictionary/SumatraDict-NOTICE.txt)
- [ECDICT 许可说明](assets/dictionary/ECDICT-NOTICE.txt)
- [Mermaid 许可说明](assets/mermaid/MERMAID-NOTICE.txt)
