# <img src="assets/icons/FolioFerry.png" alt="" width="44" height="44" align="absmiddle"> 页渡 · FolioFerry

**简体中文** · [English](README.en.md)

页渡是一款为 Windows 10/11 x64 开发的原生 PDF 阅读器，使用 Rust、GPUI 和 PDFium。你可以把几份技术手册放在同一个窗口，沿目录跳到小节，点正文里的交叉引用，再返回刚才读到的位置。下次打开时，文档标签、阅读进度和窗口布局都可以接着用。

[下载安装版或便携版](https://github.com/willimt/FolioFerry/releases/latest) · [查看发行记录](https://github.com/willimt/FolioFerry/releases)

页渡原名 PaperRipple。1.4.0 起，安装包和便携包均使用 FolioFerry 名称。已有用户可在「设置 → 更新与关于」检查更新。

![页渡深色阅读工作区，左侧为章节目录，右侧为批注工具](docs/design/reader-workspace.png)

## 安装与更新

Windows 10/11 x64 可选以下两个发行文件。日常使用推荐安装版；需要随身携带时选便携版。[下载 1.4.0 安装包](https://github.com/willimt/FolioFerry/releases/download/v1.4.0/FolioFerry-1.4.0-windows-x64-setup.exe) · [下载 1.4.0 便携包](https://github.com/willimt/FolioFerry/releases/download/v1.4.0/FolioFerry-windows-x64.zip)

| 版本 | 使用方法 |
| --- | --- |
| 安装版 | 双击 `-setup.exe` 打开图形安装向导，选择目录后点击「安装」。默认使用当前用户的 `%LOCALAPPDATA%\Programs\FolioFerry`，也可在向导里更改。完成后可选择打开页渡，以后可从开始菜单启动，在 Windows「已安装的应用」中卸载。 |
| 便携版 | 完整解压 ZIP，打开 `FolioFerry\FolioFerry.exe`。请将同目录中的运行库和 `dictionaries` 文件夹保留在原处。 |

如果默认目录不可写，向导会尝试推荐其他可写位置。若 Windows 限制创建开始菜单快捷方式或登记卸载信息，向导会在确认安装前说明。此时可从安装目录运行 `FolioFerry.exe` 或其中的卸载程序。

两个版本都支持增量更新。在「设置 → 更新与关于」检查版本，选择「安装增量更新」，下次启动即使用新版。更新器会复用本机已有的相同数据块，并在下载后校验 SHA-256。

## 阅读与导航

- **打开与切换**　把一份或多份 PDF 拖进窗口，或按 `Ctrl+O` 打开。右键文档标签可以复制路径、在资源管理器中显示文件，或一次关闭右侧标签。
- **定位与返回**　左栏默认显示目录，可一键展开或折叠。切换到「书签」或「页面」可访问个人书签和缩略图，拖动侧栏边缘可调宽度。点击目录、PDF 内部链接或右下角页码跳转，按 `Alt+←` 返回刚才的链接或目录位置。
- **视图与清晰度**　默认连续滚动，也可切换单页、双页或封面单独显示。按住 `Ctrl` 滚动鼠标以指针为中心缩放，再点一次「适宽」可恢复此前比例。「设置 → 阅读」可调整默认布局、缩放和小字对比度。
- **继续阅读**　默认恢复标签、页内位置和缩放，可在「设置 → 阅读」分别调整续读选项。主窗口会独立记住大小、位置、最大化和 `F11` 全屏状态。
- **查找与摘录**　搜索全文，在结果之间跳转，也可以跨页选择并复制文字。

## 批注、签名与文档工具

选中文字可以添加高亮、下划线或删除线。在「批注」工具中可写便签、用画笔书写、绘制图形和箭头，或插入手写签名。「设置 → 批注与手写签名」可保存三个常用签名，并设置高亮颜色、笔色及线宽。

画笔会平滑连接采样点，预览和保存的 PDF 共用同一条曲线，放大查看时仍保留圆滑的转角。

选「文本框」，再单击 PDF 页面即可输入。点击编辑框工具条上的字体按钮，可为整个文本框选择 Windows 上已安装的字体，并输入 4–144 pt 的字号。按 `Enter` 换行，单击空白处或按 `Ctrl+Enter` 确认，按 `Esc` 取消本次编辑。单击已有文本框可修改文字或样式，拖动手柄可调整位置。保存并重新打开 PDF 后，仍可编辑页渡创建的文本框。

按 `Ctrl+S` 将批注另存为 PDF 副本。需要写回当前文档时，右键标签选择「保存到原文件」。在文档工具中可提取、重排或旋转页面，拆分或合并 PDF，也可按页码范围打印。

## 设置与本地数据

按 `Ctrl+,` 打开独立设置窗口，可直接搜索设置项。

在「外观 → 界面字体」可选择系统字体和 8–16 pt 的字号。设置立即应用于阅读器和设置窗口，下次启动会保留。此处调整界面文字，PDF 批注的字体可在各文本框上单独设置。

两个入口共用同一个字体选择器。输入字体名称即可筛选，用 ↑ 和 ↓ 切换字体，右侧会按所选字号预览中文、英文和数字。按 `Enter` 应用，按 `Esc` 取消。

- **语言与外观**　在「外观 → 界面语言」切换简体中文或 English，即时生效。Zed、雾蓝和暖墨三种主题都支持浅色、深色和跟随系统。「自定义」可分别设置浅色和深色界面的底色与强调色。[查看设置窗口](docs/design/native-settings-window.png)
- **双击查词**　默认关闭。在「词典与查词」打开「双击英文单词查词」后，双击文档中的英文单词即可查看中文释义。可按需显示音标、匹配单词原形。两个发行包均随附含 399,980 个词条的 ECDICT 英汉词库，首次查词即可离线使用。启用功能后，若本地词包缺失或损坏，应用会尝试下载并校验词库。[词库来源与许可](assets/dictionary/ECDICT-NOTICE.txt)
- **自定义词表**　在「词典与查词」导入 UTF-8 编码的 TSV 文件，每行依次填写英文单词、中文释义和可选音标，列间用 Tab 分隔。同一词条优先显示自定义释义。
- **数据位置**　「文件与隐私 → 本机数据目录」显示实际使用的目录，通常是 `%LOCALAPPDATA%\FolioFerry`。设置、阅读记录、书签、已保存的签名和窗口状态均保存在本机。发行包的词库位于程序目录的 `dictionaries\ecdict-en-zh-v1.tsv.gz`，另行下载的词库位于数据目录的 `ecdict-en-zh-v1.tsv`。可通过环境变量 `FOLIOFERRY_DATA_DIR` 指定绝对路径，在下次启动时使用。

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
| 确认 / 取消当前文本框编辑 | `Ctrl+Enter` / `Esc` |
| 撤销 / 重做批注修改 | `Ctrl+Z` / `Ctrl+Y` |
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

默认产物为 `dist\` 中的便携版 ZIP 和图形安装包 `-setup.exe`。如果构建目录带有 Windows 低完整性标签，脚本会将安装包生成到 `%LOCALAPPDATA%\FolioFerry\Releases`，并输出最终路径。批量安装可传入 `/VERYSILENT`。[开发计划](docs/开发计划.md)

阅读源码可从 [阅读器界面](src/ui.rs)、[PDF 工作线程](src/reader.rs) 和 [PDFium 接口](src/pdf.rs) 入手。文本框的[页内编辑](src/ui/markup/text_box.rs)与 [PDF 批注读写](src/pdf/graphics/text_box.rs) 分别位于界面层和文档层。

## 作者与第三方声明

页渡由 **willimt** 独立开发。© 2026 willimt。发行包的 `licenses\` 目录附有 PDFium、Rust 依赖与 ECDICT 的许可声明，也可从「设置 → 更新与关于」查看。[反馈问题](https://github.com/willimt/FolioFerry/issues)
