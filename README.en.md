<div align="center">
  <img src="assets/icons/PaperSail.png" alt="PaperSail icon" width="72" />
  <h1>PaperSail</h1>
  <p>A native Windows x64 PDF reader and Markdown publishing studio built with Rust, GPUI, and PDFium.<br />Fast startup, low memory overhead, split reference reading, offline word lookup, reversible PDF annotations, and Markdown → Typst/PDF typesetting.</p>
  <p>
    <a href="README.md">简体中文</a> ·
    <strong>English</strong> ·
    <a href="#install-on-windows">Download</a> ·
    <a href="https://github.com/willimt/PaperSail/releases/latest">Latest Release</a> ·
    <a href="https://github.com/willimt/PaperSail/issues">Report Issue</a>
  </p>
</div>

---

[Highlights](#highlights) · [Install on Windows](#install-on-windows) · [Shortcuts & Controls](#shortcuts--controls) · [Settings, Privacy & Updates](#settings-privacy--updates) · [Build from Source](#build-from-source) · [Author & Notices](#author--notices)

## Highlights

### Reading & Side-by-Side Reference

![PaperSail split reference pane showing Page 2 on the left and Page 1 pinned on the right with independent zoom and a draggable scrollbar](docs/design/reference-reading.png)

- **Multi-tab workspace & four layouts:** Read in continuous scroll, single-page, two-page facing, or facing-with-cover modes, with enhanced small-text contrast, fullscreen (`F11`), and Zen mode (`Ctrl+Shift+J`).
- **Draggable progress scrollbar & jump history:** Drag along the right-edge vertical scrollbar for instant page scrubbing; browse outlines, personal bookmarks, and thumbnails, or step backward and forward through jump history with `Alt+←` / `Alt+→` or **mouse side buttons (X1 / X2)**.
- **Split reference pane:** Right-click any outline item (or trigger from the toolbar / search results) to pin a section or diagram beside your main reading flow with independent zoom and scrolling.
- **Priority-scheduled PDF worker:** Visible renders, text selection, link navigation, and saves take priority over background thumbnails and full-text indexing; high zoom levels render through a bounded tile cache.

### Selection, Search & Offline Lookup

![PaperSail smooth rounded text selection highlight with the inline offline English-Chinese dictionary popup](docs/design/offline-lookup.png)

- **Seamless text selection highlights:** Characters and punctuation on the same line unify cleanly to a consistent line height with soft rounded corners.
- **In-document search & clear region capture:** Find text with contextual hit previews (`Ctrl+F`). The region snapshot tool dims only the outer area so the captured selection remains crisp and unobstructed while exporting high-DPI PNGs or copying to the clipboard.
- **Offline English lookup & custom glossaries:** Select words or phrases and press `Ctrl+Shift+D` (or enable double-click lookup in **Settings → Dictionary**) for instant definitions from `dictionaries/sumatra-text-v1.pack.gz` (overrideable via `PAPERSAIL_DICTIONARY_PACK`), with support for importing priority UTF-8 TSV glossaries. [Dictionary notice](assets/dictionary/SumatraDict-NOTICE.txt)

### Annotations & Document Tools

![PaperSail dark Zed workspace with multiple tabs, page thumbnail sidebar, and annotation & signature tools panel](docs/design/reader-workspace.png)

- **Rich markup & resizable text boxes:** Add highlights, underlines/strikethrough/squiggly lines, sticky notes, freehand ink, and shapes. Inline text boxes support per-box font choice, preset color swatches, the Windows custom color picker, and left/right edge dragging to resize and re-wrap text.
- **Handwritten signatures, password unlock & saving:** Store up to 3 handwritten signature slots in Settings and stamp them onto pages; unlock password-protected PDFs and save annotated copies (`Ctrl+S`) or write back to the original file.
- **Page organizer & non-blocking print:** Rotate, reorder, delete, or merge pages from the tools panel. The native Windows print dialog runs on a dedicated thread so reading stays responsive.

### Markdown to Typst / PDF Publishing

![PaperSail native Markdown to Typst / PDF converter window with batch file queue, template selector, YAML frontmatter metadata editor, output options, and Typst engine status](docs/design/markdown-converter.png)

- **Multiple entry points & seamless tab reload:** Drag and drop `.md` / `.markdown` files onto the window, or open the dedicated converter window from the Welcome screen, Document Tools panel, or Command Palette (`Ctrl+Shift+P`). Batch-convert queued files and automatically open or refresh the resulting PDF in place while preserving your reading position (tabs with unsaved annotations are protected from accidental overwrite).
- **Bilingual built-in templates & custom library:** Ships three built-in templates (**Formal Spec / Manual**, **Modern Tech Doc**, **Brief Report / Minutes**) localized in English and Simplified Chinese. Import standalone `.typ` files or `.zip` template bundles (with Zip Slip and manifest entry traversal guards plus automatic `--font-path` injection for bundled fonts), duplicate, export `.zip` packages, or use non-placeholder `.typ` templates in compatibility mode.
- **Visual YAML frontmatter editing & lossless write-back:** Automatically reads document frontmatter and leading H1 titles for cover pages, TOC depth, subtitles, authors, and dates; saves metadata edits back to the source Markdown while preserving multi-line YAML lists (such as `tags`), nested maps, comments, and CRLF/LF line endings.
- **Rich Markdown, Mermaid diagrams, images & in-document anchors:**
  - **Offline Mermaid diagrams:** Renders Mermaid blocks off-screen at `2x` / `3x` scale via bundled `tools/mermaid.min.js.gz` and a reused headless Edge/Chrome CDP session with aspect-ratio print sizing, read timeouts, and graceful fallback on cancellation or missing browsers.
  - **Structured document elements:** Supports CJK-balanced tables (multi-page repeating headers without rigid wrappers), task lists, footnotes, GFM callouts (`NOTE`/`TIP`/`IMPORTANT`/`WARNING`/`CAUTION`), and common LaTeX-to-Typst math expressions.
  - **Complete image pipeline:** Handles relative paths, `file:///` URLs, inline `data:image/` Base64/SVG payloads, and concurrent WinHTTP downloading of remote `http(s)://` images (validated by magic bytes with deterministic URL-hash caching and clickable link fallbacks; missing local images also degrade gracefully with diagnostics). Large paragraph images are automatically promoted into centered non-breakable blocks to prevent justified-text stretching, and Obsidian `|width` hints are respected.
  - **Clickable heading anchors:** Attaches Typst `<md-h-N>` labels to headings so `#section`, percent-encoded anchors, and duplicate `-1`/`-2` slugs navigate directly inside the exported PDF, while non-navigable relative links (such as `/blog/...`) render cleanly as plain text.
- **Lean Typst engine discovery & one-click setup:** `typst.exe` is not bundled in the main archive to keep downloads small; PaperSail detects `PAPERSAIL_TYPST_BIN` / configured paths, portable `tools\`, `%LOCALAPPDATA%\PaperSail\tools\`, and `PATH`, or downloads and SHA-256 verifies the official `typst.exe` release inside the app.

## Install on Windows

Requires **64-bit Windows 10 or 11** with zero external runtime setup.

| Package | Download & Details |
| --- | --- |
| Installer (Recommended) | [Download `PaperSail-windows-x64-setup.exe`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64-setup.exe)<br />Guided setup with custom directory selection, Start Menu / Desktop shortcuts, Windows **Installed apps** uninstallation, and `/VERYSILENT` unattended installs. |
| Portable ZIP | [Download `PaperSail-windows-x64.zip`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64.zip)<br />Extract and run `PaperSail.exe` (keep `pdfium.dll`, `dictionaries\`, `tools\`, and `licenses\` alongside the executable). |

> Browse all release notes and checksums on [GitHub Releases](https://github.com/willimt/PaperSail/releases).

## Shortcuts & Controls

Search every command or keybinding live inside **Settings (`Ctrl+,`) → Keyboard shortcuts**.

| Action | Shortcut / Input |
| --- | --- |
| Open PDF / close tab / reopen closed tab | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| Next tab / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find text / go to page | `Ctrl+F` / `Ctrl+G` |
| Back / forward in jump history | `Alt+←` / `Alt+→` or Mouse Back / Forward side buttons |
| Bookmark page / look up selection | `Ctrl+D` / `Ctrl+Shift+D` |
| Continuous / single / facing / facing with cover | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| Zen mode / fullscreen / sidebar | `Ctrl+Shift+J` / `F11` / `F12` |
| Undo / redo annotation edit | `Ctrl+Z` / `Ctrl+Y` |
| Save annotated copy / print | `Ctrl+S` / `Ctrl+P` |
| Command palette / Settings | `Ctrl+Shift+P` / `Ctrl+,` |

## Settings, Privacy & Updates

![PaperSail native Settings window featuring Appearance, Reading, Annotations, Dictionary, Files & privacy, Keyboard shortcuts, and Updates & About](docs/design/native-settings-window.png)

Press `Ctrl+,` to open Settings. Switch between **Simplified Chinese / English**, choose **Zed**, **Mist Blue**, **Warm Ink**, or custom palettes with system/light/dark appearance, and select any installed UI font at 8–16 pt.

- **100% local offline core:** Parsing, rendering, search, annotation editing, word lookup, and local Markdown/Mermaid typesetting run offline; network requests are only made when checking/downloading updates, running the optional one-click Typst download, or fetching remote `http(s)://` images referenced inside a converted Markdown document.
- **Configurable app data directory:** Preferences, reading positions, bookmarks, signatures, and drafts default to `%LOCALAPPDATA%\PaperSail` (override with `PAPERSAIL_DATA_DIR`), accessible under **Settings → Files & privacy**.
- **DPAPI-encrypted drafts:** Unsaved annotation edits are stored locally encrypted with Windows DPAPI (`CryptProtectData`), with automatic 90-day pruning on startup and manual cleanup for unused drafts.
- **Verified incremental updates & one-click restart:**
  - Both installer and portable builds download missing blocks concurrently with SHA-256 verification (and optional Windows CNG ECDSA P-256 manifest signatures when compiled with `PAPERSAIL_UPDATE_PUBKEY`).
  - Once staged, click **Restart now** directly in Settings to flush reading state, handle any unsaved prompt cleanly, and relaunch into the new version.
  - Consistent Windows `AppUserModelID` and root-launcher redirection ensure Taskbar, Desktop, and Start Menu shortcuts always open the active updated version.

## Build from Source

### Local Build & Tests

On Windows x64, install the **stable Rust MSVC toolchain**, Visual Studio **Desktop development with C++**, and the Windows SDK, then run from the repository root:

```powershell
.\scripts\get-pdfium.ps1
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

`get-pdfium.ps1` downloads the pinned PDFium release, verifies its SHA-256 digest, and extracts it into `vendor/pdfium/`.

### Release Packaging

Build both the portable archive and Windows installer (requires Inno Setup 6.5+ for the installer):

```powershell
.\scripts\build-release.ps1
```

Artifacts are written to `%LOCALAPPDATA%\PaperSail\Releases\Current` (`PaperSail\PaperSail.exe`, `PaperSail-windows-x64.zip`, and `PaperSail-windows-x64-setup.exe`). Pass `-Offline` when Cargo dependencies and PDFium are already cached. See [Maintainer Guide (Chinese)](docs/README.md) and [Development Plan (Chinese)](docs/开发计划.md) for module architecture, CI workflows, and update-feed signing details.

## Author & Notices

PaperSail is independently built by **willimt** (© 2026 willimt). Every distribution includes `licenses\` with third-party attributions for PDFium, Rust dependencies, and dictionary sources (also accessible via **Settings → Updates & About → View licenses**):

- [SumatraDict Source Notice](assets/dictionary/SumatraDict-NOTICE.txt)
- [ECDICT License Notice](assets/dictionary/ECDICT-NOTICE.txt)
- [Mermaid License Notice](assets/mermaid/MERMAID-NOTICE.txt)
