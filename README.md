# PaperRipple

**简体中文** · [English](README.en.md)

PaperRipple 是一款为 Windows 10/11 x64 开发的原生 PDF 阅读器，使用 Rust、GPUI 和 PDFium。你可以把几份技术手册放在同一个窗口，沿目录跳到小节，点正文里的交叉引用，再返回刚才读到的位置。下次打开时，文档标签、阅读进度和窗口布局都可以接着用。

[下载 1.3.3 安装版](https://github.com/willimt/PaperRipple/releases/download/v1.3.3/PaperRipple-1.3.3-windows-x64-setup.exe) · [下载最新便携版](https://github.com/willimt/PaperRipple/releases/latest/download/PaperRipple-windows-x64.zip) · [查看发行记录](https://github.com/willimt/PaperRipple/releases)

![PaperRipple 深色阅读工作区，左侧为章节目录，右侧为批注工具](docs/design/reader-workspace.png)

## 安装与更新

| 版本 | 使用方法 |
| --- | --- |
| 安装版 | 运行安装向导，选择简体中文或英文。默认安装到当前用户的 `%LOCALAPPDATA%\Programs\PaperRipple`，从开始菜单启动。可在 Windows「已安装的应用」中卸载。 |
| 便携版 | 完整解压 ZIP，打开 `PaperRipple\PaperRipple.exe`。请将同目录中的运行库和 `dictionaries` 文件夹保留在原处。 |

两个版本都支持增量更新。在「设置 → 更新与关于」检查版本，选择「安装增量更新」，下次启动即使用新版。更新器会复用本机已有的相同数据块，并在下载后校验 SHA-256。

## 阅读与导航

- **打开与切换**　把一份或多份 PDF 拖进窗口，或按 `Ctrl+O` 打开。右键文档标签可以复制路径、在资源管理器中显示文件，或一次关闭右侧标签。
- **定位与返回**　左栏默认显示目录，可一键展开或折叠。切换到「书签」或「页面」可访问个人书签和缩略图，拖动侧栏边缘可调宽度。点击目录、PDF 内部链接或右下角页码跳转，按 `Alt+←` 返回刚才的链接或目录位置。
- **视图与清晰度**　默认连续滚动，也可切换单页、双页或封面单独显示。按住 `Ctrl` 滚动鼠标以指针为中心缩放，再点一次「适宽」可恢复此前比例。「设置 → 阅读」可调整默认布局、缩放和小字对比度。
- **继续阅读**　默认恢复标签、页内位置和缩放，可在「设置 → 阅读」分别调整续读选项。主窗口会独立记住大小、位置、最大化和 `F11` 全屏状态。
- **查找与摘录**　搜索全文，在结果之间跳转，跨页选择并复制文字，或把选定区域复制为截图。扫描件可以用 Windows 本机 OCR 识别当前页，也可导出带文字层的可搜索 PDF。OCR 使用 Windows 已安装的识别语言。

## 批注、签名与文档工具

选中文字可以添加高亮、下划线或删除线。在「批注」工具中可写便签、用画笔书写、绘制图形和箭头，或插入手写签名。「设置 → 批注与手写签名」可保存三个常用签名，并设置高亮颜色、笔色及线宽。

按 `Ctrl+S` 将批注另存为 PDF 副本。需要写回当前文档时，右键标签选择「保存到原文件」。文档工具还支持填写 AcroForm 表单、提取和重排页面、旋转、拆分或合并 PDF、导出页面图片，以及按页码范围打印。

## 设置与本地数据

按 `Ctrl+,` 打开独立设置窗口，可直接搜索设置项。

- **语言与外观**　在「外观 → 界面语言」切换简体中文或 English，即时生效。Zed、雾蓝和暖墨三种主题都支持浅色、深色和跟随系统。「自定义」可分别设置浅色和深色界面的底色与强调色。[查看设置窗口](docs/design/native-settings-window.png)
- **双击查词**　默认关闭。在「词典与查词」打开「双击英文单词查词」后，双击文档中的英文单词即可查看中文释义。可按需显示音标、匹配单词原形。两个发行包均随附含 399,980 个词条的 ECDICT 英汉词库，首次查词即可离线使用。启用功能后，若本地词包缺失或损坏，应用会尝试下载并校验词库。[词库来源与许可](assets/dictionary/ECDICT-NOTICE.txt)
- **自定义词表**　在「词典与查词」导入 UTF-8 编码的 TSV 文件，每行依次填写英文单词、中文释义和可选音标，列间用 Tab 分隔。同一词条优先显示自定义释义。
- **数据位置**　「文件与隐私 → 本机数据目录」显示实际使用的目录，通常是 `%LOCALAPPDATA%\PaperRipple`。设置、阅读记录、书签、已保存的签名和窗口状态均保存在本机。发行包的词库位于程序目录的 `dictionaries\ecdict-en-zh-v1.tsv.gz`，另行下载的词库位于数据目录的 `ecdict-en-zh-v1.tsv`。可通过环境变量 `PAPERRIPPLE_DATA_DIR` 指定绝对路径，在下次启动时使用。

## 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 打开 PDF / 关闭当前标签 | `Ctrl+O` / `Ctrl+W` |
| 下一个 / 上一个标签 | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| 查找文字 / 跳到页码 | `Ctrl+F` / `Ctrl+G` |
| 返回 / 前进到上一次跳转位置 | `Alt+←` / `Alt+→` |
| 添加或移除本页书签 | `Ctrl+D` |
| 恢复 100% 缩放 | `Ctrl+0` |
| 切换全屏 / 显示或隐藏侧栏 | `F11` / `F12` |
| 另存批注副本 / 打印 | `Ctrl+S` / `Ctrl+P` |
| 打开设置 / 命令面板 | `Ctrl+,` / `Ctrl+Shift+P` |

## 从源码构建

准备 Windows x64、Rust stable MSVC 工具链、Visual Studio 2022「使用 C++ 的桌面开发」工作负载和 Windows SDK。在仓库根目录用 PowerShell 运行以下命令。第一条命令下载固定版本的 PDFium 并校验文件。

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

生成发行包时先构建便携版，再从同一份程序生成安装版。第二步需要 Inno Setup 6.5 或更高版本。

```powershell
.\scripts\build-portable.ps1
.\scripts\build-installer.ps1
```

产物位于 `dist\`，分别为 `PaperRipple-windows-x64.zip` 和 `PaperRipple-<版本>-windows-x64-setup.exe`。[开发计划](docs/开发计划.md)

## 作者与第三方声明

PaperRipple 由 **willimt** 独立开发。© 2026 willimt。发行包的 `licenses\` 目录附有 PDFium、Rust 依赖与 ECDICT 的许可声明，也可从「设置 → 更新与关于」查看。[反馈问题](https://github.com/willimt/PaperRipple/issues)
