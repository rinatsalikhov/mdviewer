# MD Viewer

[English](README.md) | Русский

Очень маленький и быстрый просмотрщик Markdown для Windows. **exe весит ~12 МБ** (сборка GitHub Actions, 12,3 МБ), стартует мгновенно, рендер «примерно как GitHub».

Написан на Rust (egui/eframe, рендерер OpenGL), без Electron и браузера.

## Скачать

| Что | Ссылка |
|---|---|
| **Установщик** (рекомендуется) — поставить программу | <a href="https://github.com/rinatsalikhov/mdviewer/releases/latest/download/MD-Viewer-Setup.exe">MD-Viewer-Setup.exe</a> |
| **Portable** — просто скачать и запустить без установки | <a href="https://github.com/rinatsalikhov/mdviewer/releases/latest/download/mdviewer.exe">mdviewer.exe</a> |

> Сборки делает пайплайн GitHub Actions на `windows-latest` (Rust MSVC). По тэгу `v*` оба файла публикуются в [Release](https://github.com/rinatsalikhov/mdviewer/releases/latest):
>
> ```bash
> git tag v0.1.1 && git push origin v0.1.1
> ```
>
> Установщик (Inno Setup) ставит программу в `%LOCALAPPDATA%\Programs\MD Viewer` без прав администратора, создаёт ярлыки в меню «Пуск»/на рабочем столе и поддерживает деинсталляцию. Portable-версия ничего не устанавливает: exe работает из любой папки, состояние пишет рядом с собой.

## Скриншот

![MD Viewer с открытым C:\temp\sample.md](assets/screenshot.png)

## Возможности

- меню **File** → Open…/Exit, **Help** → About;
- плашка на всю ширину окна с полным именем файла;
- запоминает размер и положение окна;
- запоминает позицию просмотра для последних **100** файлов;
- Markdown «примерно как GitHub»: заголовки, списки, цитаты, GFM-таблицы, task lists, **подсветка кода**, картинки, локальные `.md`-ссылки;
- перетаскивание файлов, `Ctrl+O`, запуск с файлом (`mdviewer.exe file.md`), выход по `Esc`.

## Использование

```text
mdviewer.exe                     # File → Open… или перетащить файл
mdviewer.exe C:\путь\file.md     # сразу открыть файл
```

Состояние (размер/положение окна, позиции просмотра) хранится в `mdviewer.toml` рядом с exe.

*Про размер:* 12,3 МБ — это сборка GitHub (MSVC); локальная сборка через автономный MinGW-тулчейн в `.toolchain/` даёт ~13 МБ. Сам тулчейн и реестр (`.cargo-home/`) в git не входят (`.gitignore`).

## Сборка

```bash
cargo build --release
# результат: target/release/mdviewer.exe
```
