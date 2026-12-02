<div align="center">
  <img src="assets/icons/PaperSail.png" alt="PaperSail icon" width="72" />
  <h1>PaperSail</h1>
  <p>A native Windows x64 PDF reader built with Rust, GPUI, and PDFium.<br />Fast startup, low memory overhead, split reference reading, offline word lookup, and reversible PDF annotations.</p>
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

## Install on Windows

Requires **64-bit Windows 10 or 11** with zero external runtime setup.

| Package | Download & Details |
| --- | --- |
| Installer (Recommended) | [Download `PaperSail-windows-x64-setup.exe`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64-setup.exe)<br />Guided setup with custom directory selection, Start Menu / Desktop shortcuts, Windows **Installed apps** uninstallation, and `/VERYSILENT` unattended installs. |
| Portable ZIP | [Download `PaperSail-windows-x64.zip`](https://github.com/willimt/PaperSail/releases/latest/download/PaperSail-windows-x64.zip)<br />Extract and run `PaperSail.exe` (keep `pdfium.dll`, `dictionaries\`, and `licenses\` alongside the executable). |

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

- **100% local offline core:** Parsing, rendering, search, annotation editing, and word lookup happen locally; network access is used only when checking or downloading updates.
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
