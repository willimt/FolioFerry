# 页渡仓库维护指南

安装说明、阅读技巧和常用快捷键见[中文首页](../README.md)与[英文首页](../README.en.md)。各模块的开发顺序、界面约定、验收样本和性能目标记录在[开发计划](开发计划.md)。

## 按功能查找源码

| 要维护的功能 | 源码入口 |
| --- | --- |
| 启动、打开文件与恢复工作区 | [应用入口](../src/main.rs)创建窗口，[标签管理](../src/ui/tabs.rs)处理文档切换，[会话](../src/session.rs)保存阅读进度和打开记录。 |
| 页面绘制与阅读布局 | [PDF 工作线程](../src/reader.rs)接收渲染请求并调用 [PDFium 后端](../src/pdf.rs)。从[视口计算](../src/viewport.rs)查看页组与可见区域，从[分块绘制](../src/ui/tiles.rs)查看高倍率下的页面细节。 |
| 对照阅读与查找 | [参考页](../src/ui/reference.rs)维护独立的缩放和滚动位置。[查找界面](../src/ui/search.rs)组织查询与命中结果，[PDF 搜索](../src/pdf/search.rs)处理文本匹配。 |
| 文字标记、文本框与区域截图 | [文字标记](../src/ui/highlights.rs)和[文本框编辑](../src/ui/markup/text_box.rs)处理页内交互。[截图工具](../src/ui/snapshot.rs)收集选区，[PDF 区域渲染](../src/pdf/snapshot.rs)生成输出图像。 |
| 页序、表单和打印 | [文档工具面板](../src/ui/doc_tools/panel.rs)提供页面整理与打印入口。[PDF 文档工具](../src/pdf/doc_tools.rs)及其[子模块](../src/pdf/doc_tools/)处理页面、表单数据与打印输出。 |
| 设置、语言和快捷键 | [设置窗口](../src/settings_ui.rs)与[偏好存储](../src/preferences.rs)管理选项。修改按键时，可从[阅读器](../src/ui.rs)或相应工具的事件处理核对实际行为，并同步[中英文快捷键目录](../src/settings_ui/shortcuts/catalog.rs)。 |
| 离线词典 | [词典加载与查词](../src/dictionary.rs)处理内置和自定义词表。[词库资源](../assets/dictionary/)附有来源说明，SumatraDict 格式由[词典索引](../src/dictionary/sumatra.rs)解析。 |

当前阅读器从 [SumatraDict 快照](../assets/dictionary/SumatraDict-NOTICE.txt)加载内置词典。仓库还保留了 [ECDICT 数据的出处和校验信息](../assets/dictionary/ECDICT-NOTICE.txt)及其[生成脚本](../scripts/prepare-ecdict.py)。旧版客户端按固定 URL 获取 `assets/dictionary/ecdict-en-zh-v1.tsv.gz`，整理资源时应保留该路径。

## 本地验证

在 Windows x64 上安装 Rust stable 的 MSVC 工具链、Visual Studio 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。从仓库根目录运行以下 PowerShell 命令。

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

第一条命令会校验固定版本的 PDFium 归档，并将 DLL 和许可文件放到 `vendor/pdfium/`。调试和测试构建可直接从这里加载 PDFium。PDF 相关回归用例使用[测试样本](../src/pdf/fixtures/)和测试代码生成的小文档。若要单独验证从真实 Sumatra PDF Plus 目录导入中英文词典，将 `FOLIOFERRY_TEST_SUMATRA_DIR` 设为该 `dict` 目录的绝对路径，再运行以下测试。

```powershell
cargo test --locked real_sumatra_english_and_chinese_dictionaries -- --ignored
```

## Windows 打包与更新

| 产物 | 构建入口与输入 |
| --- | --- |
| 便携版 | [打包脚本](../scripts/build-portable.ps1)运行 Release 构建，将程序、运行库和许可文件整理到 `dist/FolioFerry/`，并生成 `dist/FolioFerry-windows-x64.zip`。已有 Cargo 依赖缓存和 PDFium 时可传 `-Offline`。 |
| 安装版 | 先生成便携版，再运行[安装包脚本](../scripts/build-installer.ps1)。它读取便携目录中的程序版本，使用 Inno Setup 6.5 或更高版本和 [Windows 安装资源](../packaging/windows/)生成安装包，最终路径以脚本输出为准。 |
| 增量更新 | [更新清单脚本](../scripts/build-update-feed.ps1)从便携目录生成清单与分块。发布稳定版本时，[GitHub 工作流](../.github/workflows/update-feed.yml)读取该 Release 的便携 ZIP，核对程序版本后将清单与分块发布到 `updates` 分支。 |
| MSIX | [MSIX 脚本](../scripts/package-msix.ps1)从便携目录生成 MSIX 和 App Installer 文件，使用 Windows SDK 的 MakeAppx。版本、发布者和更新地址由参数指定。 |

下载的 PDFium 位于 `vendor/pdfium/`，准备与验证过程使用 `.build/`。Cargo 默认写入 `target/`，打包脚本默认写入 `dist/`。这四个目录均由 Git 忽略。[查看忽略规则](../.gitignore)
