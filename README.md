# MD Viewer

English | [Русский](readme.ru.md)

A very small and fast Markdown viewer for Windows. **The exe is ~12 MB** (GitHub Actions build, 12.3 MB), starts instantly, renders "close to GitHub".

Written in Rust (egui/eframe, OpenGL renderer) — no Electron, no browser.

## Download

| What | Link |
|---|---|
| **Installer** (recommended) — install the program | <a href="https://github.com/rinatsalikhov/mdviewer/releases/latest/download/MD-Viewer-Setup.exe">MD-Viewer-Setup.exe</a> |
| **Portable** — just download and run, no installation | <a href="https://github.com/rinatsalikhov/mdviewer/releases/latest/download/mdviewer.exe">mdviewer.exe</a> |

> Builds are produced by the GitHub Actions pipeline on `windows-latest` (Rust MSVC). On a `v*` tag both files are published to the [latest Release](https://github.com/rinatsalikhov/mdviewer/releases/latest):
>
> ```bash
> git tag v0.1.2 && git push origin v0.1.2
> ```
>
> The installer (Inno Setup) installs the program into `%LOCALAPPDATA%\Programs\MD Viewer` without administrator rights, creates Start menu/desktop shortcuts and supports uninstallation. The portable version installs nothing: the exe runs from any folder and keeps its state next to itself.

## Screenshot

![MD Viewer with C:\temp\sample.md open](assets/screenshot.png)

## Features

- **File** menu → Open…/Exit, **Help** → About;
- full-width bar showing the full file name;
- remembers window size and position;
- remembers the scroll position for the last **100** files;
- Markdown "close to GitHub": headings, lists, quotes, GFM tables, task lists, **code highlighting**, images, local `.md` links;
- drag-and-drop files, `Ctrl+O`, launch with a file (`mdviewer.exe file.md`), press `Esc` to quit.

## Usage

```text
mdviewer.exe                     # File → Open… or drag a file
mdviewer.exe C:\path\file.md     # open a file right away
```

State (window size/position, scroll positions) is stored in `mdviewer.toml` next to the exe.

*About the size:* 12.3 MB is the GitHub (MSVC) build; a local build with the self-contained MinGW toolchain in `.toolchain/` gives ~13 MB. The toolchain itself and the registry (`.cargo-home/`) are not committed to git (`.gitignore`).

## Building

```bash
cargo build --release
# result: target/release/mdviewer.exe
```
