# PaperRipple

[简体中文](README.md) · **English**

PaperRipple is a native PDF reader for Windows 10/11 x64, built with Rust, GPUI and PDFium. Keep several manuals in one window, follow a cross-reference into another section, then jump back to the passage you were reading. PaperRipple can reopen your tabs, reading positions and window layout the next time you start it.

[Download the 1.3.3 installer](https://github.com/willimt/PaperRipple/releases/download/v1.3.3/PaperRipple-1.3.3-windows-x64-setup.exe) · [Download the latest portable ZIP](https://github.com/willimt/PaperRipple/releases/latest/download/PaperRipple-windows-x64.zip) · [Release notes](https://github.com/willimt/PaperRipple/releases)

![PaperRipple in dark mode with the document outline on the left and annotation tools on the right](docs/design/reader-workspace.png)

## Installation and updates

| Edition | Getting started |
| --- | --- |
| Installer | Run the setup wizard in English or Simplified Chinese. The default location is `%LOCALAPPDATA%\Programs\PaperRipple` for the current user. Launch from the Start menu and uninstall through Installed apps in Windows. |
| Portable | Extract the entire ZIP and run `PaperRipple\PaperRipple.exe`. Keep the runtime libraries and the `dictionaries` folder alongside the executable. |

Both editions support incremental updates. Open **Settings → Updates & About**, check for updates and choose **Install update**. The updater reuses matching local data blocks and verifies downloaded data with SHA-256. The new version takes effect the next time you start PaperRipple.

## Reading and navigation

- **Open and switch documents.** Drop one or more PDFs into the window or press `Ctrl+O`. Right-click a tab to copy its path, show the file in Explorer or close the tabs to its right.
- **Find your place.** The sidebar opens to the document outline. Expand or collapse the outline in one click, switch to bookmarks or page thumbnails, or drag the sidebar edge to change its width. Follow an outline entry or internal PDF link, or click the page number at the bottom right to enter a page. Use `Alt+←` to go back after following a link or outline entry.
- **Adjust the view.** Continuous scrolling is the default. Single-page and facing-page layouts are available, including a separate cover page. Hold `Ctrl` and scroll to zoom around the pointer. Click **Fit width** again to restore the previous zoom. **Settings → Reading** controls the default layout, zoom and small-text contrast.
- **Resume reading.** PaperRipple restores tabs, position within a page and zoom by default. In **Settings → Reading**, you can choose whether to remember reading positions and whether to reopen tabs on startup. The main window also remembers its size, position and maximized or `F11` fullscreen state.
- **Search and extract.** Search the document, navigate the results, select and copy text across pages, or copy a region as an image. For scans, use Windows OCR to recognize the current page or export a searchable PDF with a text layer. OCR uses recognition languages installed in Windows.

## Annotations, signatures and document tools

Select text to highlight, underline or strike it through. Use the annotation tools to add sticky notes, draw with the pen, place shapes and arrows, or insert a handwritten signature. Under **Settings → Annotations**, you can store three signatures and choose your default highlight color, pen color and stroke width.

Press `Ctrl+S` to save an annotated PDF as a copy. To write changes back to the open document, right-click its tab and choose **Save to original file**. Document tools can also fill AcroForm fields, extract and reorder pages, rotate, split or merge PDFs, export page images and print a page range.

## Settings and local data

Press `Ctrl+,` to open the settings window and search for a preference.

- **Language and appearance.** Switch between English and Simplified Chinese in **Appearance → Interface language**. The change applies immediately. The Zed, Mist Blue and Warm Ink themes support light, dark and system appearance. Choose **Custom** to set separate background and accent colors for light and dark modes. [View the settings window](docs/design/native-settings-window.png)
- **Double-click word lookup.** This feature is off by default. In **Dictionary**, enable **Look up words on double-click**, then double-click an English word in a document for its Chinese definition. Pronunciation and base-form matching are optional. Both editions bundle the 399,980-entry ECDICT English–Chinese dictionary for offline use from the first lookup. With lookup enabled, PaperRipple can download and verify a replacement if the local dictionary is missing or damaged. [Dictionary source and license](assets/dictionary/ECDICT-NOTICE.txt)
- **Custom word lists.** Import a UTF-8 TSV file under **Dictionary**. Each line contains an English word, its Chinese definition and an optional pronunciation, separated by tabs. For matching entries, your definition takes precedence.
- **Data location.** **Files & privacy → App data folder** shows the active folder, usually `%LOCALAPPDATA%\PaperRipple`. Settings, reading history, bookmarks, saved signatures and window state are stored locally. The bundled dictionary lives at `dictionaries\ecdict-en-zh-v1.tsv.gz` under the application folder. A separately downloaded dictionary is stored as `ecdict-en-zh-v1.tsv` in the data folder. To use a different data folder on the next launch, set `PAPERRIPPLE_DATA_DIR` to an absolute path.

## Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Open PDF / close current tab | `Ctrl+O` / `Ctrl+W` |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find text / go to page | `Ctrl+F` / `Ctrl+G` |
| Navigate back / forward through jumps | `Alt+←` / `Alt+→` |
| Toggle bookmark on this page | `Ctrl+D` |
| Reset zoom to 100% | `Ctrl+0` |
| Toggle fullscreen / toggle sidebar | `F11` / `F12` |
| Save annotated copy / print | `Ctrl+S` / `Ctrl+P` |
| Open settings / command palette | `Ctrl+,` / `Ctrl+Shift+P` |

## Build from source

On Windows x64, install the stable Rust MSVC toolchain, the Visual Studio 2022 **Desktop development with C++** workload and the Windows SDK. Run these commands in PowerShell from the repository root. The first command downloads and verifies the pinned PDFium runtime.

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

To package a release, build the portable distribution first, then build the installer from the same files. The second step requires Inno Setup 6.5 or later.

```powershell
.\scripts\build-portable.ps1
.\scripts\build-installer.ps1
```

Both artifacts appear in `dist\` as `PaperRipple-windows-x64.zip` and `PaperRipple-<version>-windows-x64-setup.exe`. [Development plan (Chinese)](docs/开发计划.md)

## Author and third-party notices

PaperRipple is independently developed by **willimt**. © 2026 willimt. The `licenses\` folder in each distribution contains notices for PDFium, Rust dependencies and ECDICT. You can also open it from **Settings → Updates & About**. [Report an issue](https://github.com/willimt/PaperRipple/issues)
