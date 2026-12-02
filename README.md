# PaperSail

**简体中文** · [English](README.en.md) · [下载 Windows 版](https://github.com/willimt/PaperSail/releases/latest) · [反馈问题](https://github.com/willimt/PaperSail/issues)

PaperSail 是一个面向 Windows x64 的原生 PDF 阅读器，基于 Rust、GPUI 与 PDFium 构建，主打低内存占用、秒级启动、多文档对照阅读、离线词典查词与可追溯的原文档批注。

![PaperSail 左侧显示《River Atlas》第 2 页的河湾解读，右侧固定第 1 页对应的河道图](docs/design/reference-reading.png)

[安装与起步](#安装与起步) · [核心能力](#核心能力) · [设置与本地安全](#设置与本地安全) · [常用快捷键](#常用快捷键) · [源码与构建](#源码与构建)

## 安装与起步

适用于 **Windows 10 / 11（64 位）**，无需额外配置运行环境。

| 获取方式 | 说明与下载地址 |
| --- | --- |
| 安装版（推荐） | [下载 `PaperSail-windows-x64-setup.exe`（v1.6.0）](https://github.com/willimt/PaperSail/releases/download/v1.6.0/PaperSail-windows-x64-setup.exe)。运行向导可选择安装目录，安装后支持从开始菜单启动及在 Windows「已安装的应用」中卸载，并支持 `/VERYSILENT` 静默安装。 |
| 便携版 | [下载 `PaperSail-windows-x64.zip`（v1.6.0）](https://github.com/willimt/PaperSail/releases/download/v1.6.0/PaperSail-windows-x64.zip)。完整解压后运行 `PaperSail.exe`；请保留同目录下的 `pdfium.dll`、`dictionaries\` 与 `licenses\`。 |

> **v1.6.0 主要演进**：安装包与便携包均已统一采用 `PaperSail-*` 命名；内置离线词典外置为 `dictionaries/sumatra-text-v1.pack.gz` 并改为紧凑有序索引，显著降低二进制体积与常驻内存；支持增量更新分块并发下载、实时进度与取消、旧版本自动清理以及可选 ECDSA P-256 清单签名校验；支持 90 天未修改批注草稿自动清理与设置页手动清理。[查看 v1.6.0 发行说明](https://github.com/willimt/PaperSail/releases/tag/v1.6.0)

## 核心能力

### 阅读布局与对照

- **多标签与四向阅读**：支持连续滚动、单页、双页、双页含封面四种布局，可切换页边距、高对比度增强文字显示与全屏 / 专注模式（`Ctrl+Shift+J` / `F11`）。
- **固定参考页**：可将任意章节或图表固定在分栏一侧，两侧保持独立缩放与滚动，便于论文对照、教材阅读与代码/图表核对。
- **异步优先级渲染**：可见页渲染、文本选择、链接跳转与保存写回优先于后台缩略图和全文搜索；高倍率缩放采用分块缓存绘制。

### 查找、摘录与词典

- **文档内检索**：`Ctrl+F` 即时查找并列出命中上下文；支持目录大纲、书签管理及跳转历史（`Alt+←` / `Alt+→`）。
- **区域截图**：按框选区域以高分辨率导出 PNG 或直接复制到剪贴板，适合论文配图与笔记摘录。
- **离线外文查词**：选中英文单词或短语按 `Ctrl+Shift+D`（或在「设置 → 词典与查词」开启双击查词）即可就地弹出释义。默认随包提供 `dictionaries/sumatra-text-v1.pack.gz`（也可通过环境变量 `PAPERSAIL_DICTIONARY_PACK` 指定词典包路径），并支持导入 UTF-8 TSV 自定义术语表（优先命中团队释义）。[词典来源说明](assets/dictionary/SumatraDict-NOTICE.txt)

### 批注与文档工具

![PaperSail 的批注工作区，左侧为 PDF 目录，右侧提供画笔、图形、文本框和签名工具](docs/design/reader-workspace.png)

- **高亮与图形标记**：支持多色文本高亮、附注、手绘笔迹、直线/箭头/矩形以及可独立设定字体的文本框。
- **手写签名与表单**：支持在设置中预存 3 个手写签名位并插入页面；支持 PDF 表单填写与内容保存。
- **页面整理与打印**：支持页面旋转、删页、重排、合并与密码解锁文档；打印对话框在独立系统线程弹出，不阻塞阅读工作区，支持多页拼版与页码范围输出。

## 设置与本地安全

按 `Ctrl+,` 打开原生设置窗口，界面支持**简体中文 / English**、**Zed / 雾蓝 / 暖墨 / 自定义配色**、跟随系统明暗模式以及 8–16 pt 界面字体。[外观设置示例](docs/design/native-settings-window.png)

- **全本地离线运行**：PDF 解析、渲染、搜索、表单与查词全部在本机完成，除主动检查更新外不发起网络请求。
- **数据目录与可配置路径**：偏好设置、阅读记录、书签、签名与离线草稿默认存放在 `%LOCALAPPDATA%\PaperSail`（可通过 `PAPERSAIL_DATA_DIR` 覆盖）；在「设置 → 文件与隐私 → 本机数据目录」可直接查看和打开。
- **批注草稿保护与清理**：未写回原 PDF 的批注草稿均使用 Windows DPAPI 加密后保存在本机，避免明文泄露；系统会自动清理超过 90 天未修改的旧草稿，也可在「文件与隐私 → 清理残留草稿」随时清理不再对应的本地草稿。
- **增量更新与校验**：更新器在临时阶段并发下载缺失数据块，通过 SHA-256 块校验（及构建期通过 `PAPERSAIL_UPDATE_PUBKEY` 启用时基于 Windows CNG 的 ECDSA P-256 清单签名校验）后写入 `.verified` 标记并原子切换，同时自动清理冗余旧版本目录。

## 常用快捷键

可在「设置 → 快捷键」中按动作名或按键组合实时搜索；以下列出常用快捷键：

| 操作 | 快捷键 |
| --- | --- |
| 打开 PDF / 关闭当前标签 / 恢复刚关闭标签 | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| 切换下一个 / 上一个标签页 | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| 页内查找 / 跳转到指定页 | `Ctrl+F` / `Ctrl+G` |
| 跳转历史后退 / 前进 | `Alt+←` / `Alt+→` |
| 添加书签 / 查询选中词释义 | `Ctrl+D` / `Ctrl+Shift+D` |
| 连续 / 单页 / 双页 / 双页含封面 | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| 专注模式 / 全屏 / 侧边栏 | `Ctrl+Shift+J` / `F11` / `F12` |
| 撤销 / 重做批注编辑 | `Ctrl+Z` / `Ctrl+Y` |
| 保存带批注副本 / 打印文档 | `Ctrl+S` / `Ctrl+P` |
| 命令面板 / 打开设置 | `Ctrl+Shift+P` / `Ctrl+,` |

## 源码与构建

### 环境要求与本地运行

在 Windows x64 上安装 **Rust stable（MSVC 工具链）**、Visual Studio 2022 **使用 C++ 的桌面开发** 工作负载以及 Windows SDK。从仓库根目录执行：

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

`get-pdfium.ps1` 会下载固定版本的 PDFium 并校验 SHA-256 摘要，然后写入 `vendor/pdfium/`。

### 发行打包与仓库文档

制作便携包与安装版（安装版依赖 Inno Setup 6.5 或更高版本）：

```powershell
.\scripts\build-release.ps1
```

产物输出至 `%LOCALAPPDATA%\PaperSail\Releases\Current`，包括解压即用的 `PaperSail/`、`PaperSail-windows-x64.zip` 以及 `PaperSail-windows-x64-setup.exe`。已有离线依赖缓存与 PDFium 时可加 `-Offline`。更多模块索引、更新源签名与脚本参数见 [仓库维护指南](docs/README.md) 与 [开发计划](docs/开发计划.md)。

## 作者与第三方声明

PaperSail 由 **willimt** 独立开发，© 2026 willimt。发行包内 `licenses\` 目录包含 PDFium、Rust 依赖以及词典数据的完整许可与归属声明，也可通过「设置 → 更新与关于」随时打开。[SumatraDict 来源说明](assets/dictionary/SumatraDict-NOTICE.txt) · [ECDICT 许可说明](assets/dictionary/ECDICT-NOTICE.txt)
