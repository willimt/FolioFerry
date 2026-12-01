pub(super) fn english(source: &str) -> Option<&'static str> {
    Some(match source {
        "-可搜索.pdf" => "-searchable.pdf",
        "-整理.pdf" => "-arranged.pdf",
        "OCR 任务已关闭" => "The OCR task has closed",
        "PAPERRIPPLE_DATA_DIR 必须为绝对路径。" => {
            "PAPERRIPPLE_DATA_DIR must be an absolute path."
        }
        "PAPERRIPPLE_PDFIUM_DLL 必须是 DLL 的绝对路径" => {
            "PAPERRIPPLE_PDFIUM_DLL must be an absolute DLL path"
        }
        "PDF 中没有可读取的页面" => "The PDF has no readable pages",
        "PDF 引擎已被另一个工作线程占用" => "Another worker is using the PDF engine",
        "PDF 引擎未能保存批注" => "The PDF engine could not save the annotation",
        "PDF 引擎未能创建批注" => "The PDF engine could not create the annotation",
        "PDF 文件为空" => "The PDF file is empty",
        "PDF 文档" => "PDF document",
        "PDF 返回了无效的文字范围" => "The PDF returned an invalid text range",
        "PDF 页面尺寸无效" => "Invalid PDF page dimensions",
        "PDFium 无法创建页面位图" => "PDFium could not create the page bitmap",
        "PDFium 无法载入当前页" => "PDFium could not load this page",
        "PaperRipple PDF 阅读器" => "PaperRipple PDF reader",
        "□   打印批注" => "□   Print annotations",
        "✓   打印批注" => "✓   Print annotations",
        "一次打开的文件路径过多" => "Too many file paths were opened at once",
        "一次最多选择 50 万个字符，请缩小选区后复制" => {
            "Select up to 500,000 characters at a time to copy text"
        }
        "上一组" => "Previous group",
        "上游词库转换结果校验失败" => {
            "The converted upstream dictionary failed verification"
        }
        "下一组" => "Next group",
        "下划线" => "Underline",
        "下载的词库大小或 SHA-256 校验失败" => {
            "The downloaded dictionary failed size or SHA-256 verification"
        }
        "下载超过声明的大小" => "The download exceeds its declared size",
        "不支持的加密方式" => "Unsupported encryption",
        "仓库尚未提供请求的文件（HTTP 404）" => {
            "The requested file is not available in the repository (HTTP 404)"
        }
        "使用常用" => "Load preset",
        "例如 3,1-2,6-4" => "e.g. 3,1-2,6-4",
        "便签" => "Note",
        "便签 · 只读" => "Note · Read-only",
        "便签包含无效字符或超过长度上限，请缩短内容。" => {
            "The note contains invalid characters or is too long. Shorten the text."
        }
        "便签坐标无效" => "Invalid note coordinates",
        "便签正文不能为空或包含空字符" => {
            "Note text must not be empty or contain null characters"
        }
        "便签正文过长" => "The note is too long",
        "便签索引无效" => "Invalid note index",
        "保存到原文件？" => "Save to the original file?",
        "保存填写副本…" => "Save filled copy…",
        "保存对话框已断开" => "The save dialog disconnected",
        "保存带批注的 PDF 副本（Ctrl+S）" => "Save an annotated PDF copy (Ctrl+S)",
        "保存整理副本…" => "Save arranged copy…",
        "保存期间原文件已被其他程序替换。" => {
            "Another application replaced the original file while saving."
        }
        "保存期间目标文件发生变化。" => "The destination file changed while saving.",
        "保存期间目标文件已变化，请重新选择文件名" => {
            "The destination changed while saving. Choose the file name again."
        }
        "全部" => "All",
        "关闭批注工具（Esc）" => "Close annotation tools (Esc)",
        "内存不足，无法载入页面尺寸" => {
            "There is not enough memory to load page dimensions"
        }
        "删除" => "Delete",
        "删除线" => "Strikethrough",
        "剩余内存不足，无法渲染页面" => {
            "There is not enough memory to render this page"
        }
        "副本" => "Copy",
        "区域截图已复制。" => "Selected region copied.",
        "单击放置，或拖动调整大小 · Esc 取消" => {
            "Click to place or drag to resize · Esc to cancel"
        }
        "原便签已不存在" => "The original note no longer exists",
        "原始尺寸" => "Actual size",
        "原文件为只读，请另存副本。" => {
            "The original file is read-only. Save a copy instead."
        }
        "原文件也在其他标签中打开，请关闭重复标签或另存副本。" => {
            "The original file is open in another tab. Close the duplicate tab or save a copy."
        }
        "原文件已被其他程序替换，请将修改另存为副本。" => {
            "Another application replaced the original file. Save your changes as a copy."
        }
        "原文件路径无效" => "Invalid original file path",
        "原方向" => "Original orientation",
        "发布文件过大" => "The release files are too large",
        "取消操作" => "Cancel operation",
        "另一个窗口正在准备更新" => "Another window is preparing an update",
        "只读" => "Read-only",
        "图文" => "Graphics",
        "图片签名" => "Image signature",
        "图章" => "Stamp",
        "在页面上放置文本" => "Place text on the page",
        "在页面上添加便签" => "Add a note to the page",
        "填写本页表单" => "Fill page forms",
        "复制识别文字" => "Copy recognized text",
        "复制选区" => "Copy selection",
        "复制选区（Ctrl+C）" => "Copy selection (Ctrl+C)",
        "复制页面区域" => "Copy page region",
        "多边形" => "Polygon",
        "字段值无效或过长" => "The field value is invalid or too long",
        "存为常用" => "Save preset",
        "完成" => "Done",
        "密码含有无效字符" => "The password contains an invalid character",
        "导入 PNG 或 JPEG 签名" => "Import a PNG or JPEG signature",
        "导出可搜索 PDF…" => "Export searchable PDF…",
        "导出当前列表为文本" => "Export the current list as text",
        "导出当前页图片…" => "Export page image…",
        "导出摘要" => "Export summary",
        "尚未保存常用签名。" => "No saved signature yet.",
        "工作副本校验失败，原文件保留。" => {
            "The working copy failed verification. The original file was preserved."
        }
        "已保存到原文件。" => "Saved to the original file.",
        "已准备更高版本，请重新启动。" => {
            "A newer version is ready. Restart the app."
        }
        "已取消" => "Canceled",
        "已取消 OCR" => "OCR canceled",
        "已取消区域截图。" => "Region capture canceled.",
        "已取消打印" => "Printing canceled",
        "已取消打印任务" => "Print job canceled",
        "已取消拆分" => "Split canceled",
        "已取消操作" => "Operation canceled",
        "已取消文字选择" => "Text selection canceled",
        "已恢复上次未保存的修改。" => "Your unsaved changes were restored.",
        "已移除常用签名。" => "Saved signature removed.",
        "常用签名已保存到本机。" => "Signature saved to this device.",
        "应用便签" => "Apply",
        "输入文本…" => "Enter text…",
        "应用便签（Ctrl+Enter）" => "Apply note (Ctrl+Enter)",
        "当前缩放的页面过大，请降低缩放比例" => {
            "The page is too large at this zoom. Reduce the zoom level."
        }
        "所选文字" => "Selected text",
        "打印任务提交失败" => "Could not submit the print job",
        "打印机无法开始新页面" => "The printer could not start a new page",
        "打印页码范围无效" => "Invalid print page range",
        "批注列表" => "Annotations",
        "批注坐标超出页面" => "Annotation coordinates are outside the page",
        "批注工具" => "Tools",
        "批注摘要已保存。" => "Annotation summary saved.",
        "批注笔迹为空" => "The annotation stroke is empty",
        "批注草稿过大" => "The annotation draft is too large",
        "批注草稿过大，请保存 PDF 副本" => {
            "The annotation draft is too large. Save a PDF copy."
        }
        "批注读取线程已停止。" => "The annotation reader has stopped.",
        "批注页码超出范围" => "The annotation page is out of range",
        "找不到 PDF 引擎，请将 x64 pdfium.dll 放在 PaperRipple.exe 旁边。" => {
            "PDF engine not found. Place the x64 pdfium.dll next to PaperRipple.exe."
        }
        "找不到 Windows 字体目录" => "Could not find the Windows fonts folder",
        "找不到当前用户的应用数据目录。" => {
            "Could not locate the current user's application data folder."
        }
        "折线" => "Polyline",
        "拆分页码无效" => "Invalid page number for split",
        "拖动绘制图形 · Esc 结束" => "Drag to draw a shape · Esc to finish",
        "拖动选择要复制的页面区域，Esc 取消。" => {
            "Drag to select a page region. Press Esc to cancel."
        }
        "插入" => "Insert",
        "撤销" => "Undo",
        "撤销批注（Ctrl+Z）" => "Undo annotation (Ctrl+Z)",
        "操作已取消" => "Operation canceled",
        "放置文本" => "Place text",
        "放置文本（Ctrl+Enter）" => "Place text (Ctrl+Enter)",
        "放置签名" => "Place signature",
        "数据迁移尚未完成，源目录暂时不可用。" => {
            "Data migration is incomplete and the source folder is temporarily unavailable."
        }
        "整理结果另存为 PDF 副本。" => "Save the arranged pages as a PDF copy.",
        "整理页面" => "Organize pages",
        "文件超出进程地址空间" => "The file exceeds the process address space",
        "文字识别" => "Text recognition",
        "文字选区工作线程已停止。" => "The text selection worker has stopped.",
        "文本框" => "Text box",
        "文本框请输入 1 到 256 个字符。" => "Enter between 1 and 256 characters.",
        "文档工具已停止" => "Document tools have stopped",
        "文档已关闭" => "Document closed",
        "文档已切换" => "The active document changed",
        "文档权限不允许 OCR 文字提取" => {
            "This document does not permit text extraction with OCR"
        }
        "文档权限不允许填写表单" => "This document does not permit filling forms",
        "文档权限不允许复制页面图片" => {
            "This document does not permit copying page images"
        }
        "文档权限不允许导出页面图片" => {
            "This document does not permit exporting page images"
        }
        "文档权限不允许打印" => "This document does not permit printing",
        "文档权限不允许整理页面" => "This document does not permit rearranging pages",
        "文档权限不允许添加文字层" => {
            "This document does not permit adding a text layer"
        }
        "文档权限禁止拆分页面" => "This document does not permit splitting pages",
        "文档没有页面" => "The document has no pages",
        "无效的更新端口" => "Invalid update port",
        "无效的更新记录" => "Invalid update record",
        "无标题" => "Untitled",
        "无法保存便签正文" => "Could not save the note text",
        "无法保存笔迹坐标" => "Could not save stroke coordinates",
        "无法保存高亮四边形" => "Could not save highlight quadrilaterals",
        "无法写入 PDF 副本" => "Could not write the PDF copy",
        "无法写入便签批注外观" => "Could not write the note appearance",
        "无法写入批注外观" => "Could not write the annotation appearance",
        "无法写入批注说明" => "Could not write the annotation description",
        "无法写入高亮批注外观" => "Could not write the highlight appearance",
        "无法创建便签批注" => "Could not create the note",
        "无法创建拆分副本" => "Could not create a split copy",
        "无法创建文字对象" => "Could not create a text object",
        "无法创建用于另存的 PDF 副本" => "Could not create a PDF copy for Save As",
        "无法创建目标文档" => "Could not create the output document",
        "无法创建签名位图" => "Could not create the signature bitmap",
        "无法创建签名图像" => "Could not create the signature image",
        "无法创建高亮批注" => "Could not create the highlight",
        "无法启动打印任务，或已取消输出。" => {
            "The print job could not start, or output was canceled."
        }
        "无法定位 PDF 查找结果" => "Could not locate the search result",
        "无法定位选中文字" => "Could not locate the selected text",
        "无法导入 PDF 页面" => "Could not import PDF pages",
        "无法嵌入 OCR 文字层字体" => "Could not embed the OCR text layer font",
        "无法嵌入签名图像" => "Could not embed the signature image",
        "无法开始 PDF 文字查找" => "Could not start the PDF text search",
        "无法打开保存对话框" => "Could not open the save dialog",
        "无法打开拆分目录选择对话框" => "Could not open the output folder picker",
        "无法打开追加文件对话框" => "Could not open the file picker for appending PDFs",
        "无法换算文字区域的页面坐标" => {
            "Could not transform the text region into page coordinates"
        }
        "无法换算页面坐标" => "Could not transform page coordinates",
        "无法提取页面" => "Could not extract the page",
        "无法旋转页面" => "Could not rotate the page",
        "无法添加 OCR 文字层" => "Could not add the OCR text layer",
        "无法添加可搜索文字" => "Could not add searchable text",
        "无法生成 PDF 内容" => "Could not generate PDF content",
        "无法设置批注属性" => "Could not set annotation properties",
        "无法设置表单选项" => "Could not set the form option",
        "无法设置选项" => "Could not set the option",
        "无法识别词库 CSV 表头" => "Unrecognized dictionary CSV header",
        "无法读取 PDF 文字层" => "Could not read the PDF text layer",
        "无法读取已有文字层" => "Could not read the existing text layer",
        "无法读取文件" => "Could not read the file",
        "无法读取文字区域的位置" => "Could not locate the text region",
        "无法读取更新后的字段" => "Could not read the updated field",
        "无法读取页面文字或裁剪范围" => "Could not read the page text or crop bounds",
        "无法读取页面裁剪范围" => "Could not read the page crop bounds",
        "更新分块校验失败，请稍后重试。" => {
            "Update block verification failed. Try again later."
        }
        "更新文件路径、大小或校验信息无效" => {
            "Invalid update file path, size, or checksum"
        }
        "更新清单与此版本不兼容" => {
            "This update manifest is incompatible with this version"
        }
        "更新源缺少主机名" => "The update source is missing its host name",
        "更新源须使用 HTTPS，本机回环地址也可使用 HTTP。" => {
            "Use HTTPS for the update source. HTTP is also supported for loopback addresses."
        }
        "更新缺少必需文件" => "The update is missing required files",
        "未知的批注草稿版本" => "Unsupported annotation draft version",
        "本地更新清单校验失败" => "Local update manifest verification failed",
        "本页未识别到文字。" => "No text was recognized on this page.",
        "本页没有可填写的标准表单字段。" => "This page has no fillable form fields.",
        "查看本页所有字段" => "All fields on this page",
        "标记" => "Markup",
        "格式无效或文件损坏" => "Invalid format or damaged file",
        "椭圆" => "Ellipse",
        "正在保存 PDF，请稍候再应用便签。" => {
            "Wait for the PDF to finish saving before applying the note."
        }
        "正在保存批注，请稍候。" => "Saving annotations. Please wait.",
        "正在保存文档，请稍后再试。" => "Saving the document. Try again shortly.",
        "正在处理…" => "Working…",
        "此 PDF 的权限禁止添加批注" => "This PDF does not permit annotations",
        "此 PDF 的权限限制了图片复制。" => "This PDF does not permit copying images.",
        "此 PDF 的权限限制了文字复制。" => "This PDF does not permit copying text.",
        "此 PDF 的权限限制了添加便签。" => "This PDF does not permit adding notes.",
        "此 PDF 的权限限制了添加批注。" => {
            "This PDF does not permit adding annotations."
        }
        "此便签为只读" => "This note is read-only",
        "此便签正文过长或无法读取。" => "The note is too long or could not be read.",
        "此操作将重建文档，不能保留源文件的加密设置。" => {
            "Rebuilding this document would discard its encryption settings."
        }
        "此文档包含加密或交互表单，逐页拆分会破坏相关数据。" => {
            "Splitting this document would break its encryption or interactive forms."
        }
        "此文档带交互表单，页面重排或合并可能破坏字段关系。" => {
            "Reordering or merging pages could break relationships between interactive form fields."
        }
        "此文档的权限仅允许查看批注。" => {
            "This document only permits viewing annotations."
        }
        "没有匹配的批注" => "No matching annotations",
        "没有可写入的批注" => "No annotations to write",
        "没有可显示的文字。" => "There is no visible text.",
        "没有需要添加或能够识别的扫描文字。" => {
            "No scanned text was found to add."
        }
        "波浪线" => "Squiggly underline",
        "添加高亮（Ctrl+Shift+H）" => "Highlight selection (Ctrl+Shift+H)",
        "清空" => "Clear",
        "清空追加列表" => "Clear appended files",
        "源文件权限禁止整理页面" => {
            "The source document does not permit rearranging pages"
        }
        "版本号无效" => "Invalid version number",
        "用逗号分隔页码或范围，如 3,1-2,6-4。省略的页将从副本中移除。" => {
            "Separate pages or ranges with commas, e.g. 3,1-2,6-4. Omitted pages are excluded from the copy."
        }
        "画笔" => "Pen",
        "画笔 · 按住拖动，Esc 结束" => "Pen · Drag to draw. Esc to finish",
        "目录条目指向了不同的页面" => "The outline entry points to a different page",
        "目标与已打开的 PDF 指向同一文件，请选择其他文件名" => {
            "The destination refers to the open PDF. Choose a different name."
        }
        "目标文件路径无效" => "Invalid destination path",
        "目标页码超出范围" => "The target page is out of range",
        "直线" => "Line",
        "矩形" => "Rectangle",
        "空值" => "Empty",
        "笔触" => "Stroke",
        "笔迹" => "Ink",
        "签名" => "Signature",
        "签名图像不能超过 24 MiB。" => "The signature image must be 24 MiB or smaller.",
        "签名图像无效" => "Invalid signature image",
        "签名数据损坏。" => "The signature data is damaged.",
        "箭头" => "Arrow",
        "粗线 · 2.8 pt" => "Bold · 2.8 pt",
        "系统打印对话框最多处理 65535 页，请先提取需要的页面。" => {
            "The system print dialog supports up to 65,535 pages. Extract the required pages first."
        }
        "细线 · 1.4 pt" => "Fine · 1.4 pt",
        "结束绘制（Esc）" => "Finish drawing (Esc)",
        "绘图" => "Draw",
        "缺少独立工作副本" => "A separate working copy is required",
        "草稿图片位置无效" => "Invalid draft image location",
        "草稿图片引用无效" => "Invalid draft image reference",
        "草稿超过恢复上限" => "The draft exceeds the recovery limit",
        "草稿超过恢复上限，请保存 PDF 副本" => {
            "The draft exceeds the recovery limit. Save a PDF copy."
        }
        "补全 .pdf 后目标文件已存在，请在保存对话框中选择完整文件名。" => {
            "A file with the .pdf extension already exists. Enter its complete name in the save dialog."
        }
        "补全扩展名后目标文件已存在，请在对话框中选择完整文件名。" => {
            "A file with the added extension already exists. Enter the complete file name in the dialog."
        }
        "表单不可用" => "Form unavailable",
        "表单字段不存在" => "Form field not found",
        "表单字段只读或类型不支持" => {
            "This field is read-only or its type is unsupported"
        }
        "解压后词库校验失败" => "The decompressed dictionary failed verification",
        "解析文档失败" => "Could not parse the document",
        "识别本页文字" => "Recognize text on this page",
        "词库 CSV 字段未结束" => "Unterminated field in the dictionary CSV",
        "词库 CSV 引号无效" => "Invalid quoting in the dictionary CSV",
        "词库 CSV 行未结束" => "Unterminated dictionary CSV row",
        "词库不是 UTF-8 编码" => "The dictionary is not UTF-8 encoded",
        "词库加载已取消" => "Dictionary loading was canceled",
        "词库太大" => "The dictionary is too large",
        "词库排序或内容无效" => "Invalid dictionary content or sort order",
        "词库条目不完整" => "Incomplete dictionary entry",
        "词库条目数不匹配" => "Dictionary entry count mismatch",
        "词库缺少词头" => "Missing dictionary headword",
        "词表中没有可用条目。" => "The word list has no usable entries.",
        "词表必须采用 UTF-8 编码。" => "The word list must use UTF-8 encoding.",
        "词表超过 32 MiB。" => "The word list exceeds 32 MiB.",
        "该 PDF 已在当前窗口打开，请为副本选择其他文件名。" => {
            "This PDF is open in the current window. Choose a different name for the copy."
        }
        "请从应用目录运行更新。" => "Run the update from the application folder.",
        "请使用 .pdf 文件扩展名保存副本。" => "Use the .pdf extension for the copy.",
        "请先在签名框内书写。" => "Draw your signature in the signature pad first.",
        "请先应用或取消当前便签。" => "Apply or cancel the current note first.",
        "请在同一页拖出截图区域" => "Drag within a single page to capture a region",
        "请在当前导出完成后保存到原文件。" => {
            "Wait for the current export before saving to the original."
        }
        "请检查便签内容后重试" => "Check the note text and try again",
        "请等待当前文档操作完成。" => {
            "Wait for the current document operation to finish."
        }
        "请等批注列表读取完成。" => "Wait for the annotation list to finish loading.",
        "请输入便签内容。" => "Enter the note text.",
        "请输入完整的 HTTPS 清单地址" => "Enter the full HTTPS manifest URL",
        "请选中一个英文单词。" => "Select an English word.",
        "请选择 .txt 文件名。" => "Use a file name ending in .txt.",
        "请选择 PNG 或 JPEG 图像。" => "Choose a PNG or JPEG image.",
        "请选择其他文件名，当前打开的 PDF 不能被覆盖" => {
            "Choose a different name. The open PDF cannot be overwritten."
        }
        "请选择列表中的选项" => "Select an option from the list",
        "输出文件与打开的文档或合并源文件相同，请选择新名称。" => {
            "The output matches an open document or a merge source. Choose a different file name."
        }
        "输出目录已存在，请选择其他目录。" => {
            "The output folder already exists. Choose another folder."
        }
        "输出目录无效" => "Invalid output folder",
        "输出目标已变化，请重新选择文件" => {
            "The destination has changed. Choose the file again."
        }
        "输出路径无效" => "Invalid output path",
        "输出页序" => "Page order",
        "返回文档工具" => "Back to document tools",
        "还原本页字段" => "Reset fields on page",
        "还原此字段" => "Reset field",
        "追加 PDF" => "Append PDFs",
        "追加其他 PDF…" => "Append PDFs…",
        "适合纸张" => "Fit to paper",
        "选择 PNG 或 JPEG 签名图像" => "Choose a PNG or JPEG signature",
        "选择打印机…" => "Choose printer…",
        "选择新建拆分子目录的位置" => "Choose a location for the split output folder",
        "选择的页码超出范围" => "The selected page is out of range",
        "逐页拆分到目录…" => "Split into individual files…",
        "重做" => "Redo",
        "重做批注（Ctrl+Y）" => "Redo annotation (Ctrl+Y)",
        "链接目标页超出文档范围" => "The link points outside this document",
        "阅读器未接收文件列表" => "The reader did not receive the file list",
        "阅读窗口已经关闭" => "The reader window has closed",
        "页码范围无效" => "Invalid page range",
        "页码范围过大" => "The page range is too large",
        "页码超出范围" => "Page number out of range",
        "页面坐标无效" => "Invalid page coordinates",
        "页面渲染区域超出范围" => "The page render region is out of range",
        "页面缩放" => "Page scaling",
        "顺时针旋转" => "Rotate clockwise",
        "高亮" => "Highlight",
        "高亮缺少选区" => "Missing selection for highlight",
        "高亮缺少页面" => "Missing page for highlight",
        "高亮选区坐标无效" => "Invalid highlight selection coordinates",
        "高亮选区面积为零" => "The highlight selection has no area",
        _ => return None,
    })
}
