# PaperSail

[简体中文](README.md) · **English**

PaperSail is a native Windows x64 PDF reader built with Rust, GPUI, and PDFium—designed for crisp page rendering, low memory overhead, side-by-side reference reading, offline dictionary lookup, and reversible PDF annotations.

**[Download for Windows x64](https://github.com/willimt/PaperSail/releases/latest)** · [Release notes](https://github.com/willimt/PaperSail/releases) · [Build from source](#build-from-source)

![Page 2 of River Atlas on the left, with the river diagram it cites from page 1 pinned on the right](docs/design/reference-reading.png)

> **What's new in v1.6.0:** Release artifacts now share the `PaperSail-*` naming; the offline SumatraDict pack is externalized into `dictionaries/sumatra-text-v1.pack.gz` backed by a compact sorted index; incremental updates support concurrent block downloads with live progress/cancellation, old-version pruning, and optional ECDSA P-256 manifest signature verification via Windows CNG; and DPAPI-encrypted annotation drafts automatically prune entries older than 90 days (plus manual cleanup in Privacy settings). [View v1.6.0 release notes](https://github.com/willimt/PaperSail/releases/tag/v1.6.0).

## Install on Windows

PaperSail targets **64-bit Windows 10 and 11** and runs locally with zero runtime setup.

| Package | Details |
| --- | --- |
| [Installer (`PaperSail-windows-x64-setup.exe`, v1.6.0)](https://github.com/willimt/PaperSail/releases/download/v1.6.0/PaperSail-windows-x64-setup.exe) | Guided setup with customizable install location, Start menu shortcut, Windows **Installed apps** uninstall support, and `/VERYSILENT` unattended installation. |
| [Portable ZIP (`PaperSail-windows-x64.zip`, v1.6.0)](https://github.com/willimt/PaperSail/releases/download/v1.6.0/PaperSail-windows-x64.zip) | Extract the archive and launch `PaperSail.exe`. Keep `pdfium.dll`, `dictionaries\`, and `licenses\` alongside the executable. |

## Key capabilities

- **Multi-tab & reference reading.** Switch between continuous scroll, single-page, facing, and facing-with-cover layouts, or enter Zen mode / fullscreen (`Ctrl+Shift+J` / `F11`). Pin any diagram or section in a split reference pane with independent zoom and scrolling.
- **Priority-scheduled PDF worker.** Visible page renders, text selection, link resolution, and saves take priority over background thumbnails and search; zoomed pages render via a bounded tile cache.
- **Search, outlines & region capture.** Search document text with hit previews (`Ctrl+F`), navigate outlines, bookmarks, and jump history (`Alt+←` / `Alt+→`), or export high-DPI page regions to PNG or the clipboard.
- **Offline dictionary lookup.** Select words or phrases and press `Ctrl+Shift+D` (or enable double-click lookup in **Settings → Dictionaries & Lookup**) for inline definitions powered by `dictionaries/sumatra-text-v1.pack.gz` (overrideable via `PAPERSAIL_DICTIONARY_PACK`). Import custom UTF-8 TSV glossaries that take priority over bundled entries. [Dictionary source notice](assets/dictionary/SumatraDict-NOTICE.txt)

![The dark reading workspace with tabs, a chapter outline and annotation tools](docs/design/reader-workspace.png)

- **Annotations, signatures & document tools.** Highlight text, add notes, draw ink/shapes, place font-independent text boxes, stamp up to 3 saved handwritten signatures, fill forms, reorder/delete/rotate/merge pages, unlock encrypted PDFs, and print with non-blocking OS print dialogs.

## Settings, storage & security

Press `Ctrl+,` to open **Settings**. Switch between English and Simplified Chinese, pick **Zed**, **Mist Blue**, **Warm Ink**, or custom themes with system/light/dark appearance, and choose any installed UI font at 8–16 pt. [Appearance settings screenshot](docs/design/native-settings-window.png)

- **Local-only execution.** Rendering, search, form editing, and dictionary lookups stay on your device; network requests happen only during update checks/downloads.
- **Configurable app data directory.** Settings, history, bookmarks, signatures, and drafts default to `%LOCALAPPDATA%\PaperSail` (override with `PAPERSAIL_DATA_DIR`). Inspect or open the active path under **Settings → Files & privacy → App data folder**.
- **DPAPI-encrypted drafts & cleanup.** Unsaved annotation drafts are encrypted locally with Windows DPAPI (`CryptProtectData`). Drafts older than 90 days are pruned automatically on startup, and orphaned drafts can be cleared manually under **Files & privacy**.
- **Verified incremental updates.** Updates download missing blocks concurrently with live progress and cancellation, verify SHA-256 digests (and optional ECDSA P-256 manifest signatures via Windows CNG when compiled with `PAPERSAIL_UPDATE_PUBKEY`), mark verified installs, and prune older versions automatically.

## Keyboard shortcuts

Search every action or shortcut under **Settings → Keyboard shortcuts** (`↑`/`↓`, `Page Up`/`Page Down`, `Home`/`End`).

| Action | Keys |
| --- | --- |
| Open PDF / close tab / reopen closed tab | `Ctrl+O` / `Ctrl+W` / `Ctrl+Shift+T` |
| Next tab / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find text / go to page | `Ctrl+F` / `Ctrl+G` |
| Back / forward in jump history | `Alt+←` / `Alt+→` |
| Bookmark page / look up selection | `Ctrl+D` / `Ctrl+Shift+D` |
| Continuous / single / two pages / cover | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| Zen mode / fullscreen / sidebar | `Ctrl+Shift+J` / `F11` / `F12` |
| Undo / redo annotation edit | `Ctrl+Z` / `Ctrl+Y` |
| Save annotated copy / print | `Ctrl+S` / `Ctrl+P` |
| Command palette / settings | `Ctrl+Shift+P` / `Ctrl+,` |

## Build from source

On x64 Windows, install the stable Rust MSVC toolchain, the Visual Studio **Desktop development with C++** workload, and the Windows SDK, then run in PowerShell:

```powershell
.\scripts\get-pdfium.ps1
cargo test --locked
cargo run --locked
```

To package portable and installer builds (requires Inno Setup 6.5+ for the installer):

```powershell
.\scripts\build-release.ps1
```

Outputs are written to `%LOCALAPPDATA%\PaperSail\Releases\Current` (`PaperSail\PaperSail.exe`, `PaperSail-windows-x64.zip`, and `PaperSail-windows-x64-setup.exe`). Pass `-Offline` when Cargo crates and PDFium are already cached. See [Maintainer guide (Chinese)](docs/README.md) and [Scripts](scripts/) for CI, feed signing, and packaging options.

## Author and third-party notices

PaperSail is independently developed by **willimt**. © 2026 willimt. Each distribution includes `licenses\` with notices for PDFium, Rust crates, and dictionary sources (accessible in **Settings → Updates & About**). [SumatraDict notice](assets/dictionary/SumatraDict-NOTICE.txt) · [ECDICT notice](assets/dictionary/ECDICT-NOTICE.txt) · [Report an issue](https://github.com/willimt/PaperSail/issues)
