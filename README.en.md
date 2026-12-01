# <img src="assets/icons/FolioFerry.png" alt="" width="44" height="44" align="absmiddle"> FolioFerry

[简体中文](README.md) · **English**

FolioFerry is a native PDF reader for Windows 10 and 11 (x64), built with Rust, GPUI and PDFium. If a manual sends you to a table three chapters away, open the table beside the paragraph that cites it. Zoom in on a value and keep reading with the table in view. For your own notes, you can look up a term offline, annotate a passage or capture a figure at a chosen resolution.

**[Download for Windows x64](https://github.com/willimt/FolioFerry/releases/latest)** · [Release notes](https://github.com/willimt/FolioFerry/releases) · [Build from source](#build-from-source)

Version 1.5.0 adds the pinned reference pane, page region capture and a searchable keyboard shortcuts page. [Read the v1.5.0 release notes](https://github.com/willimt/FolioFerry/releases/tag/v1.5.0).

![Page 2 of River Atlas on the left, with the river diagram it cites from page 1 pinned on the right](docs/design/reference-reading.png)

## Install and open your first PDF

| Edition | How to use it |
| --- | --- |
| [Installer v1.5.0](https://github.com/willimt/FolioFerry/releases/download/v1.5.0/FolioFerry-1.5.0-windows-x64-setup.exe) | Run the installation wizard. The usual location is `%LOCALAPPDATA%\Programs\FolioFerry`. Open the reader from the Start menu and uninstall it through Windows **Installed apps**. |
| [Portable ZIP v1.5.0](https://github.com/willimt/FolioFerry/releases/download/v1.5.0/FolioFerry-windows-x64.zip) | Extract the whole archive, then run `FolioFerry\FolioFerry.exe`. Keep the runtime DLLs and other bundled files beside it. To keep reading history on the same drive, see [Settings and local data](#settings-and-local-data). |

1. Drop one or more PDFs into the window, or press `Ctrl+O`. Each document opens in its own tab.
2. Open the document outline on the left to jump to a chapter. To compare it with a diagram in another chapter, right-click that outline entry and choose **Open in reference pane**.
3. Press `Ctrl+Shift+P` to search for a command or enter a page number. Press `Ctrl+,` for settings. To switch a Chinese interface to English, choose **外观 → 界面语言 → English**.

FolioFerry was previously called PaperRipple. Both the installer and portable edition support incremental updates under **Settings → Updates & About**. The updater reuses matching local file blocks, verifies downloaded data with SHA-256 and applies the new version on the next launch.

## Read across pages without losing your place

**Compare two parts of the same PDF.** Use the toolbar pin or the command **Pin current page as reference** to keep a table, legend or glossary on the right. You can also open the target of an internal PDF link, an outline entry or a search result directly in that pane. The main view keeps its place. The reference pane displays saved PDF content and has its own page, zoom and scroll controls.

**Read a spread as it was laid out.** The **Reading modes** menu offers continuous scrolling, single page, two-page view and two-page view with a separate cover. The last option keeps a book's facing pages paired when its cover stands alone. In two-page layouts, `Page Up` and `Page Down` turn a spread, while `←` and `→` step one page. **Zen mode** hides the current tab's toolbars, sidebar and status bar. Use `F11` independently for window fullscreen.

**Inspect a dense diagram.** Hold `Ctrl` and scroll over the main page to zoom around the pointer. At high magnification, the reader can render visible parts of a large page in tiles at screen resolution. Click **Fit width** again to recover the previous zoom. Under **Settings → Reading**, choose the default layout, zoom and small-text contrast.

**Return to a passage.** The left sidebar switches between the outline, personal bookmarks and thumbnails. Use `Alt+←` to retrace a link or outline jump. Press `Ctrl+D` to bookmark a page. Accidentally closed a document? `Ctrl+Shift+T` restores its reading position, zoom, layout and pinned reference. You can recover up to 20 recently closed tabs in the current window. For the next launch, **Settings → Reading** separately controls saved positions and startup tabs.

## Find, look up and capture

| When you need… | What to do |
| --- | --- |
| An exact acronym or identifier | Press `Ctrl+F`, enter `CAN` and enable **Match case** and **Whole word**. This finds `CAN` while skipping `can` and `CANDIDATE`. Use either filter separately for a broader search. Search and text selection use the document's text layer. |
| A word's meaning in context | Select a word or phrase and press `Ctrl+Shift+D`. The entry opens beside the selection. The bundled English–Chinese and Chinese dictionaries work offline from the first lookup. In **Settings → Dictionary**, enable double-click lookup, base-form matching or phonetic symbols. |
| Your team's terminology | Import a UTF-8 TSV with a term, definition and optional phonetic transcription separated by tabs. Matching custom entries take priority. You can also import a SumatraDict v1 folder or one matching `.idx` / `.dat` pair. A new import replaces the previous custom list. |
| Text for a quotation | Select and copy text across pages. The selection menu also lets you mark the passage or create a personal bookmark. |
| A diagram, formula or scanned excerpt | Choose **Document tools → Capture page region**, then drag a rectangle on one page of the main view. Select 150 or 300 DPI and check the pixel dimensions shown in the toolbar. The output includes current annotations and rendered form values. `Ctrl+C` copies the image, `Ctrl+S` saves a PNG, and `Esc` exits capture mode. |

## Annotate, sign and share a copy

![The dark reading workspace with tabs, a chapter outline and annotation tools](docs/design/reader-workspace.png)

- **Review a passage.** Right-click selected text to highlight, underline, add a squiggly underline or strike it out. Repeated clicks cycle through overlapping marks. Use the annotation list to revisit items and export the current list as text.
- **Leave a comment or draw on a figure.** Add sticky notes, pen strokes, rectangles, ellipses or arrows. A text box supports multiline text, an installed Windows font and a size from 4 to 144 pt. Press `Ctrl+Enter` to apply the edit. You can move the box by its handle and edit it again after reopening a saved PDF.
- **Place a signature.** Draw a handwritten signature or import a PNG or JPEG, then place it on the page. **Settings → Annotations** has three slots for frequently used handwritten signatures.
- **Save a review copy.** During normal reading, `Ctrl+S` saves an annotated PDF as a copy. To update the open file, use **Save to original file** from its tab menu. The reader checks for external changes before replacing the original. PDF permissions determine which copy, capture, annotation and print operations are available.
- **Prepare pages for someone else.** Extract, reorder or rotate pages, split or merge PDFs, or print a range. For example, the output sequence `3,1-2` puts page 3 first, followed by pages 1 and 2. Page operations can be restricted on encrypted PDFs or documents with interactive forms.

## Settings and local data

- **Interface.** Switch between English and Simplified Chinese under **Appearance**. Choose Zed, Mist Blue, Warm Ink or custom colors with light, dark or system appearance. Choose an installed interface font at 8–16 pt. Page colors and text-box fonts are independent of the interface style. [Appearance settings screenshot](docs/design/native-settings-window.png)
- **Storage.** PDF rendering and dictionary lookup run on your computer. Settings, reading history, bookmarks, saved signatures and imported word lists live in the active app data folder, usually `%LOCALAPPDATA%\FolioFerry`. Open **Settings → Files & privacy → App data folder** to find it. To keep a portable profile on a specific drive, set `FOLIOFERRY_DATA_DIR` to an absolute path on that drive before launching.
- **Reading history.** **Files & privacy → Clear history** removes recent PDFs, saved reading positions and the startup session. Open tabs remain available. **Updates & About** controls automatic update checks.

## Keyboard shortcuts

Open **Settings → Keyboard shortcuts** and search by action or key combination. For keyboard-only browsing, type `keyboard shortcuts` in the settings search field and press `Enter`. Use `↑` / `↓` to scroll, `Page Up` / `Page Down` to move a screen and `Home` / `End` to reach either end.

| Action | Keys |
| --- | --- |
| Open a PDF / close the current tab / reopen a closed tab | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| Next tab / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find text / jump to a page (enter the number in the palette in Zen mode or fullscreen) | `Ctrl+F` / `Ctrl+G` |
| Go back / forward through jumps | `Alt+←` / `Alt+→` |
| Bookmark this page / look up selected text | `Ctrl+D` / `Ctrl+Shift+D` |
| Continuous / single / two pages / two pages with separate cover | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| Toggle Zen mode / fullscreen / sidebar | `Ctrl+Shift+J` / `F11` / `F12` |
| Undo / redo an annotation edit | `Ctrl+Z` / `Ctrl+Y` |
| Save an annotated copy / print | `Ctrl+S` / `Ctrl+P` |
| Open the command palette / settings | `Ctrl+Shift+P` / `Ctrl+,` |

## Build from source

On x64 Windows, install the stable Rust MSVC toolchain, the Visual Studio 2022 **Desktop development with C++** workload and the Windows SDK. From the repository root, run the following in PowerShell. The first step downloads the pinned PDFium runtime and checks its SHA-256 digest.

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

To package a release, build the portable payload first, then build the installer from it. The installer step requires Inno Setup 6.5 or later.

```powershell
.\scripts\build-portable.ps1
.\scripts\build-installer.ps1
```

The scripts normally write the portable folder, ZIP and `-setup.exe` installer under `dist\`. If Windows marks the output folder as low integrity, the installer script uses `%LOCALAPPDATA%\FolioFerry\Releases` and prints the final path. For unattended installation, the installer accepts `/VERYSILENT`.

### Find your way around the repository

| To work on… | Start here |
| --- | --- |
| Tabs, reading layouts, navigation and tools | [Reader UI](src/ui.rs) · [UI modules](src/ui/) |
| Rendering, search, forms and PDF output | [PDF worker](src/reader.rs) · [PDFium interface](src/pdf.rs) · [Document operations](src/pdf/) |
| Dictionary lookup, preferences and shortcuts | [Dictionaries](src/dictionary.rs) · [Preferences](src/preferences.rs) · [Shortcut catalog](src/settings_ui/shortcuts/catalog.rs) |
| Building, packaging and release checks | [Maintainer guide (Chinese)](docs/README.md) · [Build and release scripts](scripts/) · [Windows packaging](packaging/windows/) |

## Author and third-party notices

FolioFerry is independently developed by **willimt**. © 2026 willimt. Each distribution includes a `licenses\` folder with PDFium notices, Rust dependency licenses and credits for the bundled Sumatra PDF Plus dictionaries. Open **Settings → Updates & About** to view these files. [Dictionary source notice](assets/dictionary/SumatraDict-NOTICE.txt) · [Report an issue](https://github.com/willimt/FolioFerry/issues)
