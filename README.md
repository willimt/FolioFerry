# PaperRipple

PaperRipple 是一款 Windows x64 原生 PDF 阅读器，使用 Rust、GPUI 和 PDFium 开发。在一个窗口里打开多份文档，沿目录和交叉引用阅读技术手册，重启后可回到上次读到的段落。

[下载 Windows x64 便携版](https://github.com/willimt/PaperRipple/releases/latest/download/PaperRipple-windows-x64.zip) · [版本说明](https://github.com/willimt/PaperRipple/releases) · [开发计划](docs/开发计划.md)

完整解压 ZIP，运行 `PaperRipple\PaperRipple.exe`。后续可在「设置 → 更新与关于」安装增量更新，重启后生效。

![深色阅读工作区，用目录浏览 River Atlas，与 Field Notes 并排显示在标签栏](docs/design/reader-workspace.png)

## 阅读与标记

- **阅读**　连续滚动、单页或双页浏览。拖动侧栏边缘调整宽度，点目录定位到章节，点右下角页码跳页。按住 Ctrl 滚动鼠标可围绕指针缩放，再点一次「适宽」可恢复原比例。
- **检索**　全文搜索、跨页选择与复制。扫描件可用 Windows 本机 OCR 识别当前页，或导出带文字层的 PDF。
- **批注与签名**　添加高亮、便签、笔迹和图形，手写签名或导入签名图片。按 `Ctrl+S` 另存带批注的副本，也可从标签右键菜单保存到原文件。
- **文档工具**　填写 AcroForm 表单，旋转、提取、重排、拆分或合并页面，导出页面图片或打印指定页。

## 离线查词

在「设置 → 词典与查词」开启「双击英文单词查词」，双击正文中的英文词即可查看中文释义。查词默认关闭。便携版的 `dictionaries\ecdict-en-zh-v1.tsv.gz` 随附 399,980 个 ECDICT 词条，首次使用也可离线。开启查词且本地缺少词库时，应用才会下载。[词库来源与许可](assets/dictionary/ECDICT-NOTICE.txt)

下载的词库存放在当前用户的数据目录，默认路径为 `%LOCALAPPDATA%\PaperRipple\ecdict-en-zh-v1.tsv`。实际位置可在「设置 → 文件与隐私」中打开。[设置窗口预览](docs/design/native-settings-window.png)

## 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 打开 PDF / 切换标签 | `Ctrl+O` / `Ctrl+Tab` |
| 查找 / 跳到指定页 | `Ctrl+F` / `Ctrl+G` |
| 跳转后返回 | `Alt+←` |
| 打开设置 / 命令面板 | `Ctrl+,` / `Ctrl+Shift+P` |

## 从源码构建

准备 Windows x64 的 Rust stable MSVC 工具链、Visual Studio 2022 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。在仓库根目录用 PowerShell 运行以下命令。

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

运行 `.\scripts\build-portable.ps1` 可生成含 PDFium、离线词库和第三方许可的 `dist\PaperRipple-windows-x64.zip`。
