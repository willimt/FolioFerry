# <img src="assets/icons/FolioFerry.png" width="44" height="44" alt="" align="absmiddle"> 页渡 · FolioFerry

**简体中文** · [English](README.en.md) · [下载 Windows 版](https://github.com/willimt/FolioFerry/releases/latest) · [反馈问题](https://github.com/willimt/FolioFerry/issues)

页渡是一款为 **Windows 10/11 x64** 开发的原生 PDF 阅读器，适合需要反复对照图表、术语和章节的技术阅读。读到“见附录 A”时，可以让附录在右侧打开，正文仍停在原段落。读英文手册时，可以就地查词，把需要引用的图表按指定分辨率导出。阅读、查词和批注都在本机完成。

![页渡左侧显示《River Atlas》第 2 页的河湾解读，右侧固定第 1 页对应的河道图](docs/design/reference-reading.png)

[安装与起步](#安装与起步) · [阅读与对照](#阅读与对照) · [查找与摘录](#查找与摘录) · [批注与文档工具](#批注与文档工具) · [源码与构建](#源码与构建)

## 安装与起步

| 使用方式 | 下载与启动 |
| --- | --- |
| 安装到电脑 | [下载安装版 v1.5.0](https://github.com/willimt/FolioFerry/releases/download/v1.5.0/FolioFerry-1.5.0-windows-x64-setup.exe)。运行向导并选择安装目录，默认使用 `%LOCALAPPDATA%\Programs\FolioFerry`。安装后可从开始菜单启动，在 Windows「已安装的应用」中卸载。 |
| 直接解压使用 | [下载便携版 v1.5.0](https://github.com/willimt/FolioFerry/releases/download/v1.5.0/FolioFerry-windows-x64.zip)。完整解压 ZIP，运行 `FolioFerry\FolioFerry.exe`，将随包的 DLL 与程序放在一起。 |

v1.5.0 加入了固定参考页、区域截图和可搜索的快捷键页。页渡的旧名称为 PaperRipple。[查看 v1.5.0 发行说明](https://github.com/willimt/FolioFerry/releases/tag/v1.5.0)

第一次使用，可把一份 PDF 拖进窗口，或按 `Ctrl+O` 打开。在左侧「目录」中可跳到章节，要跳到指定页则点击右下角页码。按 `Ctrl+Shift+P` 可以按名称查找工具。安装版和便携版都可以在「设置 → 更新与关于」检查更新。增量更新会复用本机已有的数据块，校验下载内容，下次启动时切换到新版。

## 阅读与对照

| 阅读时遇到的事 | 在页渡里怎么做 |
| --- | --- |
| 正文反复引用同一张表 | 打开表格所在页，点工具栏的图钉「固定当前页为参考页」。正文和右侧参考页可以各自翻页、滚动和缩放。例如在右侧放大表格，在左侧继续读下一节。参考页展示同一份 PDF 中已保存的内容。 |
| 想看一眼某处的定义 | 右键文内跳转链接、目录项或查找结果，选择「在参考页打开」。目录项和结果行也有图钉按钮。若已在主视图跳转，用 `Alt+←` 返回原处，`Alt+→` 前进。 |
| 跨页图被分页切开 | 从「阅读模式」选择连续滚动、单页、双页并排或双页含独立封面。有封面的书可让封面单独占页，让后面的左右页按原顺序配对。双页下 `Page Up`、`Page Down` 整组翻页，`←`、`→` 逐页浏览。 |
| 想专心通读，或下次接着读 | `Ctrl+Shift+J` 切换禅模式，收起当前标签的工具栏、侧栏和状态栏。`F11` 切换整个窗口的全屏状态。在「设置 → 阅读」可分别控制是否记住阅读位置、启动时是否恢复标签。 |
| 误关了刚调好的文档 | `Ctrl+Shift+T` 可找回本次窗口最近关闭的最多 20 个文档标签，并恢复页内位置、缩放、布局和已固定的参考页。即使关掉最后一个标签，也可以从欢迎页恢复。 |

**长文档和大图纸。** 页渡使用 Rust、GPUI 和 PDFium。打开长文档时优先绘制可见页面，并在缓存预算允许时预取邻页。大幅面页面或高倍率下，会按视口补绘高分辨率图块，方便放大检查图纸上的小字。后台标签共享预览缓存预算。主视图中按住 `Ctrl` 滚动鼠标，可围绕指针位置缩放。

## 查找与摘录

- **精确找术语。** 按 `Ctrl+F`，可分别启用「区分大小写」与「整词匹配」。例如两项一起开启时，搜索 `CAN` 会跳过 `can` 和 `CANDIDATE`。结果列表可以直接定位，也可以送到参考页。全文查找、选词和跨页复制依赖 PDF 的文字层。
- **离线读外文。** 选中单词或短语按 `Ctrl+Shift+D`，释义卡会出现在原文旁。英汉词典和汉语词典随程序内置，第一次查词也可离线。「设置 → 词典与查词」还可开启双击查词、词形匹配和音标。若有团队术语表，可导入 UTF-8 TSV，每行依次填写词条、中文释义和可选音标，用 Tab 分隔。匹配时优先显示自定义释义。[内置词典来源](assets/dictionary/SumatraDict-NOTICE.txt)
- **摘图放进笔记。** 从「文档工具」或命令面板打开「区域截图」，在主视图的单页内框选图表、公式或扫描内容。选区会按 **150 或 300 DPI** 从 PDF 重绘，工具栏预先显示像素尺寸，图片中会保留可见的批注和已有的表单值。`Ctrl+C` 复制图片，`Ctrl+S` 保存 PNG，`Esc` 退出。截图遵循文档的复制权限。

## 批注与文档工具

![页渡的批注工作区，左侧为 PDF 目录，右侧提供画笔、图形、文本框和签名工具](docs/design/reader-workspace.png)

- **审阅原文。** 选中文字并右键，可设颜色、加高亮、下划线、波浪线或删除线。单击已有标记可选中后删除，重叠的标记可连续单击切换。「批注列表」能按标记、便签或图文筛选，并将当前列表导出为文本摘要。
- **在页上写说明。** 在「批注」中放置便签、文本框、笔迹、矩形、椭圆或箭头。文本框可选 Windows 字体和 4–144 pt 字号，`Enter` 换行，`Ctrl+Enter` 确认。保存并重新打开后，仍可编辑页渡创建的文本框。手写签名可保存三个常用样式，也可以插入图片签名。
- **交付批注副本。** 阅读时按 `Ctrl+S` 将批注另存为 PDF 副本，可保留原件供对照。要写回当前文件，可右键文档标签选择「保存到原文件」。写回时会检查只读状态和外部文件改动。
- **整理页序。** 在「文档工具 → 整理页面」输入 `3,1-2`，可以按第 3、1、2 页的顺序生成新副本。还可以旋转页面、追加另一份 PDF 或逐页拆分成单独文件。打印支持指定页码范围。加密、文档权限或交互表单结构可能限制部分页面操作。

## 设置与本地数据

按 `Ctrl+,` 打开设置。界面支持简体中文和 English，可跟随系统切换明暗模式。Zed、雾蓝、暖墨和自定义配色可用于工作区。可选择 Windows 已安装的界面字体，字号范围为 8–16 pt。PDF 文本框保留各自的排版。[外观设置示例](docs/design/native-settings-window.png)

个人书签、阅读记录、已保存的手写签名和自定义词表均存于本机。「文件与隐私」可清除阅读记录或打开实际数据目录，通常位于 `%LOCALAPPDATA%\FolioFerry`。要将数据放在指定位置，可在启动前把 `FOLIOFERRY_DATA_DIR` 设为绝对路径。自动检查更新可在「更新与关于」控制。

已有 Sumatra PDF Plus 词典时，在「词典与查词」选择「导入词典目录」，选中包含 `SumatraDict` 或 `SumatraDictZh` 的 `dict` 文件夹。单独导入一套时，选择同目录、同名的 `.idx` / `.dat` 配对文件之一即可。导入的 SumatraDict v1 词典会替换当前自定义词表。

## 常用快捷键

| 操作 | 按键 |
| --- | --- |
| 打开 / 关闭 / 恢复标签 | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| 下一个 / 上一个标签 | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| 查找 / 在普通阅读视图输入页码 | `Ctrl+F` / `Ctrl+G` |
| 跳转后返回 / 前进 | `Alt+←` / `Alt+→` |
| 添加或移除当前页书签 / 查选中词语 | `Ctrl+D` / `Ctrl+Shift+D` |
| 连续 / 单页 / 双页 / 双页含封面 | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| 禅模式 / 全屏 / 导航侧栏 | `Ctrl+Shift+J` / `F11` / `F12` |
| 撤销 / 重做批注 | `Ctrl+Z` / `Ctrl+Y` |
| 另存批注副本 / 打印 | `Ctrl+S` / `Ctrl+P` |
| 设置 / 命令面板 | `Ctrl+,` / `Ctrl+Shift+P` |

完整清单在「设置 → 快捷键」，可按功能名或组合键筛选，也能看到同一个按键在阅读、文本编辑和截图时各有什么作用。纯键盘浏览时，在设置搜索框输入「快捷键」并按 `Enter`，即可用 `Page Up`、`Page Down` 翻阅，或用 `Home`、`End` 跳到首尾。

## 源码与构建

在 Windows x64 上准备 Rust stable 的 MSVC 工具链、Visual Studio 2022 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。从仓库根目录用 PowerShell 运行以下命令。第一步获取固定版本的 PDFium，校验 SHA-256，并把运行库放入 `vendor\pdfium\`。

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

需要可分发的版本时，先生成随附运行库和第三方声明的便携包。安装版使用同一份文件，另需 Inno Setup 6.5 或更高版本。

```powershell
.\scripts\build-portable.ps1
.\scripts\build-installer.ps1
```

默认产物在 `dist\`。如输出目录带 Windows 低完整性标签，安装包会写入 `%LOCALAPPDATA%\FolioFerry\Releases`，最终路径以脚本输出为准。安装向导支持 `/VERYSILENT` 批量安装。

维护者可从仓库导航按任务找到阅读器界面、PDF 工作线程、测试样本、打包脚本和更新流程。[仓库与维护导航](docs/README.md) · [开发计划与验收场景](docs/开发计划.md)

## 作者与第三方声明

页渡由 **willimt** 独立开发。© 2026 willimt。发行包的 `licenses\` 目录包含 PDFium、Rust 依赖和内置词典的第三方声明，也可通过「设置 → 更新与关于」打开。[词典来源说明](assets/dictionary/SumatraDict-NOTICE.txt) · [ECDICT 来源与许可](assets/dictionary/ECDICT-NOTICE.txt)
