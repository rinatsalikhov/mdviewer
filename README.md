# MD Viewer

Очень маленький и быстрый просмотрщик Markdown для Windows. **~13 МБ**, ~100 МБ ОЗУ, запуск — мгновенный, рендер «примерно как GitHub».

Написан на Rust (egui/eframe, рендерер OpenGL), без Electron и браузера.

## Скачать готовый exe

⬇ **<a href="https://github.com/rinatsalikhov/mdviewer/releases/latest">MD Viewer — последняя сборка (Windows)</a>**

> Экзешник собирается пайплайном GitHub Actions на `windows-latest` и публикуется в Release по тэгу `v*`:
>
> ```bash
> git tag v0.1.0 && git push origin v0.1.0
> ```
>
> Артефакты с каждого билда (без тэга) лежат на [странице Actions](https://github.com/rinatsalikhov/mdviewer/actions/workflows/build.yml).

## Скриншот

![MD Viewer с открытым C:\temp\sample.md](assets/screenshot.png)

## Возможности

- меню **File** → Open…/Exit, **Help** → About;
- плашка на всю ширину окна с полным именем файла;
- запоминает размер и положение окна;
- запоминает позицию просмотра для последних **100** файлов;
- Markdown «примерно как GitHub»: заголовки, списки, цитаты, GFM-таблицы, task lists, **подсветка кода**, картинки, локальные `.md`-ссылки;
- перетаскивание файлов, `Ctrl+O`, запуск с файлом (`mdviewer.exe file.md`).

## Использование

```text
mdviewer.exe                     # File → Open… или перетащить файл
mdviewer.exe C:\путь\file.md     # сразу открыть файл
```

Состояние (размер/положение окна, позиции просмотра) хранится в `mdviewer.toml` рядом с exe.

## Сборка

```bash
cargo build --release
# результат: target/release/mdviewer.exe
```

*Обратите внимание:* репозиторий собран на локальном автономном тулчейне (Rust + MinGW в `.toolchain/`, реестр в `.cargo-home/`) — в git они не входят (`.gitignore`). Для сборки достаточно обычного `cargo` с rustup.
