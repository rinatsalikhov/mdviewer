#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! mdviewer — лёгкий просмотрщик Markdown, рендер «примерно как GitHub».
//!
//! Особенности (specs.md):
//! 1. максимально легковесное;
//! 2. сверху минимальное меню File -> Open.../Exit, Help -> About;
//! 2.5. под меню — плашка на всю ширину окна с полным именем файла;
//! 3. запоминает размер и положение окна;
//! 4. запоминает позицию просмотра для последних 100 файлов;
//! 5. рендерит Markdown примерно как GitHub;
//! 6. быстрый запуск и малый размер (Rust + egui/eframe).
//!
//! Состояние хранится в `mdviewer.toml` рядом с исполняемым файлом.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_markdown::{LinkHandler, MarkdownLabel, MarkdownStyle};
use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 100;
const SAVE_EVERY: Duration = Duration::from_millis(1000);

/// Логотип (иконка окна и картинка в About) — сгенерирован заранее как сырые RGBA (128×128).
const LOGO_RGBA: &[u8] = include_bytes!("../assets/logo_128.rgba");
const LOGO_SIZE: u32 = 128;

fn logo_icon() -> egui::IconData {
    egui::IconData {
        rgba: LOGO_RGBA.to_vec(),
        width: LOGO_SIZE,
        height: LOGO_SIZE,
    }
}

// ------------------------------------------------------------------------------------------------
// Персистентное состояние
// ------------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
struct WinGeom {
    x: i32,
    y: i32,
    w: f32,
    h: f32,
    maximized: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct FilePos {
    path: String,
    #[serde(default)]
    scroll: f32,
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    window: Option<WinGeom>,
    #[serde(default)]
    recent: Vec<FilePos>,
}

impl State {
    /// Пометить файл недавно открытым (передвинуть в начало списка, обрезать до 100).
    fn touch(&mut self, path: &str) {
        let idx = self.recent.iter().position(|f| f.path == path);
        let entry = match idx {
            Some(i) => self.recent.remove(i),
            None => FilePos { path: path.to_owned(), scroll: 0.0 },
        };
        self.recent.insert(0, entry);
        self.recent.truncate(MAX_RECENT);
    }

    fn scroll_for(&self, path: &str) -> Option<f32> {
        self.recent.iter().find(|f| f.path == path).map(|f| f.scroll)
    }

    fn set_scroll(&mut self, path: &str, scroll: f32) {
        if let Some(f) = self.recent.iter_mut().find(|f| f.path == path) {
            f.scroll = scroll;
        }
    }
}

fn state_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("mdviewer.toml")))
        .unwrap_or_else(|| PathBuf::from("mdviewer.toml"))
}

fn load_state() -> State {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(state: &State) {
    if let Ok(text) = toml::to_string_pretty(state) {
        let _ = std::fs::write(state_path(), text);
    }
}

/// Начальный viewport окна из сохранённой геометрии.
fn initial_viewport(state: &State) -> egui::ViewportBuilder {
    let mut vb = egui::ViewportBuilder::default()
        .with_title("MD Viewer")
        .with_min_inner_size([320.0, 200.0])
        .with_icon(Arc::new(logo_icon()));
    if let Some(g) = state.window {
        if g.maximized {
            vb = vb.with_maximized(true);
        } else {
            vb = vb
                .with_position([g.x as f32, g.y as f32])
                .with_inner_size([g.w.max(320.0), g.h.max(200.0)]);
        }
    }
    vb
}

// ------------------------------------------------------------------------------------------------
// Markdown: обработка картинок и локальных ссылок
// ------------------------------------------------------------------------------------------------

/// Превратить относительные пути картинок `](img.png)` в абсолютные относительно папки файла.
fn absolutize_images(md: &str, base: Option<&Path>) -> String {
    let Some(base) = base else { return md.to_owned() };

    let opts = pulldown_cmark::Options::all();
    let parser = pulldown_cmark::Parser::new_ext(md, opts);
    let mut iter = parser.into_offset_iter().peekable();

    let mut out = String::with_capacity(md.len());
    let mut cursor = 0usize;

    while let Some((event, range)) = iter.next() {
        if let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Image { dest_url, .. }) = event {
            let start = range.start;
            out.push_str(&md[cursor..start]);

            // Собрать alt-текст до закрытия картинки и узнать её исходный конец.
            let mut alt = String::new();
            let end = loop {
                match iter.next() {
                    Some((pulldown_cmark::Event::End(pulldown_cmark::TagEnd::Image), r)) => break r.end,
                    Some((pulldown_cmark::Event::Text(t), _)) => alt.push_str(t.as_ref()),
                    Some((pulldown_cmark::Event::Code(t), _)) => alt.push_str(t.as_ref()),
                    Some(_) => {}
                    None => {
                        out.push_str(&md[start..range.end]);
                        break range.end;
                    }
                }
            };

            let raw = dest_url.as_ref();
            let uri = resolve_src(raw, base).replace('\\', "/");
            // Локальные пути отдаём egui как `file:///...` — egui_extras умеет
            // грузить только `file://` URI, голый путь `C:/...` не распознаёт ни один лоадер.
            let uri = if raw.contains("://") || raw.starts_with("data:") || raw.starts_with("file:") {
                uri
            } else {
                format!("file:///{uri}")
            };
            let token = if uri.contains(' ') || uri.contains(')') {
                format!("![{}](<{}>)", alt, uri)
            } else {
                format!("![{}]({})", alt, uri)
            };
            out.push_str(&token);
            cursor = end;
            continue;
        }
    }
    out.push_str(&md[cursor..]);
    out
}

/// resolve: оставить внешние src, относительные — склеить с базой.
fn resolve_src(dest: &str, base: &Path) -> String {
    if dest.contains("://") || dest.starts_with("data:") || dest.starts_with("file:") {
        return dest.to_owned();
    }
    let p = Path::new(dest);
    if p.is_absolute() {
        return dest.to_owned();
    }
    base.join(p).to_string_lossy().into_owned()
}

/// Обработчик ссылок: HTTP открывается снаружи (браузер), локальный .md — внутри вьюера.
#[derive(Clone)]
struct ViewerLinks {
    queue: Arc<Mutex<Vec<PathBuf>>>,
    base: Option<PathBuf>,
}

impl LinkHandler for ViewerLinks {
    fn click(&self, _text: &str, href: &str, _ui: &mut egui::Ui) -> bool {
        if href.starts_with("http://") || href.starts_with("https://") {
            return false; // пусть egui откроет в браузере
        }
        let p = PathBuf::from(href);
        let path = if p.is_absolute() {
            p
        } else if let Some(b) = &self.base {
            b.join(p)
        } else {
            return false;
        };
        if path.is_file() {
            self.queue.lock().unwrap().push(path);
            true
        } else {
            false
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Приложение
// ------------------------------------------------------------------------------------------------

struct Doc {
    path: PathBuf,
    text: String,
}

/// Одноразовый режим скриншота: env `MDVIEWER_SHOT=path` → по готовности кадра
/// сохранить отрендеренный кадр (сырые RGBA + файл .size) и закрыть окно.
struct ShotState {
    path: PathBuf,
    frame: u32,
}

struct App {
    state: State,
    doc: Option<Doc>,
    scroll: f32,
    restore_scroll: Option<f32>,
    open_tx: Sender<Option<PathBuf>>,
    open_rx: Receiver<Option<PathBuf>>,
    link_queue: Arc<Mutex<Vec<PathBuf>>>,
    show_about: bool,
    error: Option<String>,
    last_save: Instant,
    /// Окно в фокусе: пока нет — не реквестируем фоновую пере-отрисовку.
    had_focus: bool,
    shot: Option<ShotState>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, state: State) -> Self {
        egui_markdown::set_style(&cc.egui_ctx, MarkdownStyle::default());
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let (open_tx, open_rx) = channel();
        let mut app = Self {
            state,
            doc: None,
            scroll: 0.0,
            restore_scroll: None,
            open_tx,
            open_rx,
            link_queue: Arc::new(Mutex::new(Vec::new())),
            show_about: false,
            error: None,
            last_save: Instant::now(),
            had_focus: true,
            shot: std::env::var_os("MDVIEWER_SHOT").map(|p| ShotState {
                path: PathBuf::from(p),
                frame: 0,
            }),
        };

        // Файл из аргумента командной строки: `mdviewer file.md`.
        if let Some(arg) = std::env::args_os().nth(1) {
            let path = PathBuf::from(arg);
            if path.is_file() {
                app.open_file(path);
            }
        }
        app
    }

    fn open_file(&mut self, path: PathBuf) {
        let key = path_key(&path);
        match std::fs::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes)
                    .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
                let text = absolutize_images(&text, path.parent());
                self.state.touch(&key);
                self.restore_scroll = self.state.scroll_for(&key);
                self.doc = Some(Doc { path, text });
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Не удалось открыть «{}»: {e}", path.display())),
        }
    }

    fn spawn_open_dialog(&self) {
        let tx = self.open_tx.clone();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Markdown", &["md", "markdown", "mdown"])
                .pick_file();
            let _ = tx.send(picked);
        });
    }

    fn poll_open_dialog(&mut self) {
        while let Ok(picked) = self.open_rx.try_recv() {
            if let Some(path) = picked {
                self.open_file(path);
            }
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open…").clicked() {
                        self.spawn_open_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("About").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });
    }

    fn file_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("filebar").show(ui, |ui| {
            ui.add_space(2.0);
            let name = self
                .doc
                .as_ref()
                .map(|d| d.path.display().to_string())
                .unwrap_or_else(|| "— файл не открыт —".to_owned());
            egui::Frame::NONE
                .fill(ui.visuals().faint_bg_color)
                .show(ui, |ui| {
                    ui.set_min_height(22.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
                    });
                });
            ui.add_space(2.0);
        });
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default_margins().show(ui, |ui| {
            let Some(doc) = &self.doc else {
                ui.centered_and_justified(|ui| {
                    ui.weak("File → Open… — выбрать Markdown (или Ctrl+O / перетащить файл)");
                });
                return;
            };

            let restore = self.restore_scroll.take();
            let handler = ViewerLinks {
                queue: Arc::clone(&self.link_queue),
                base: doc.path.parent().map(Path::to_path_buf),
            };

            let mut area = egui::ScrollArea::vertical()
                .id_salt("md-content")
                .auto_shrink([false, false]);
            if let Some(off) = restore {
                area = area.vertical_scroll_offset(off);
            }

            let output = area.show(ui, |ui| {
                let label = MarkdownLabel::new(ui.make_persistent_id("md-label"), &doc.text)
                    .wrap()
                    .link_handler(&handler);
                label.show(ui);
            });

            self.scroll = output.state.clamped_offset().y;
        });
    }

    fn open_pending_links(&mut self) {
        let pending = std::mem::take(&mut *self.link_queue.lock().unwrap());
        for path in pending {
            if path.is_file() {
                self.open_file(path);
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut close_err = false;
        if let Some(text) = &self.error {
            egui::Window::new("Ошибка")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.colored_label(egui::Color32::from_rgb(210, 70, 70), text);
                    ui.add_space(8.0);
                    close_err = ui.button("OK").clicked();
                });
        }
        if close_err {
            self.error = None;
        }

        if self.show_about {
            egui::Window::new("О программе")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    // Логотип по центру.
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [LOGO_SIZE as usize, LOGO_SIZE as usize],
                        LOGO_RGBA,
                    );
                    let tex = ctx.load_texture(
                        "mdviewer-logo",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    let sized = egui::load::SizedTexture::from_handle(&tex);
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::from_texture(sized).fit_to_exact_size(egui::vec2(96.0, 96.0)));
                    });
                    ui.add_space(8.0);
                    ui.heading("MD Viewer");
                    ui.label(concat!("Версия ", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("Лёгкий просмотрщик Markdown с рендером «примерно как GitHub».");
                    ui.label("Запоминает размер/положение окна и позицию просмотра последних 100 файлов.");
                    ui.add_space(6.0);
                    ui.small("Стек: Rust · egui/eframe · pulldown-cmark · egui_markdown");
                    ui.add_space(10.0);
                    if ui.button("Закрыть").clicked() {
                        self.show_about = false;
                    }
                });
        }
    }

    /// Немедленно сохранить состояние (геометрия + позиция прокрутки).
    fn save_now(&mut self, ctx: &egui::Context) {
        let (inner_rect, outer_min, maximized) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.inner_rect, vp.outer_rect.map(|r| r.min), vp.maximized)
        });
        if let Some(inner) = inner_rect {
            // Позицию берём по внешней рамке (с учётом заголовка), размер — по внутреннему.
            let pos = outer_min.unwrap_or(inner.min);
            let size = inner.size();
            self.state.window = Some(WinGeom {
                x: pos.x as i32,
                y: pos.y as i32,
                w: size.x,
                h: size.y,
                maximized: maximized.unwrap_or(false),
            });
        }
        if let Some(doc) = &self.doc {
            self.state.set_scroll(&path_key(&doc.path), self.scroll);
        }
        save_state(&self.state);
        self.last_save = Instant::now();
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        if Instant::now().duration_since(self.last_save) >= SAVE_EVERY {
            self.save_now(ctx);
        }
    }

    /// На смену фокуса окна: сохранить состояние и принять решение о фоновом репайнте.
    fn handle_focus_events(&mut self, ctx: &egui::Context) {
        let focused_now = ctx.input(|i| i.viewport().focused);
        if focused_now != Some(false) {
            self.had_focus = true;
        } else if self.had_focus {
            // Потеряли фокус: сразу сбрасываем состояние и останавливаем фоновую
            // пере-отрисовку — больше не выводим кадры в перекрытый swapchain
            // (на Windows/wgpu это и даёт промаргивание области при возврате фокуса).
            self.had_focus = false;
            self.save_now(ctx);
        }
    }

    /// Одноразово запросить скриншот кадра (режим MDVIEWER_SHOT) и закрыть окно.
    fn maybe_request_shot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        shot.frame += 1;
        if shot.frame < 6 {
            ctx.request_repaint();
            return;
        }
        let path = shot.path.clone();
        let ctx_for_cmd = ctx.clone();
        let ctx2 = ctx.clone();
        ctx2.request_screenshot(move |img: Arc<egui::ColorImage>| {
            save_shot(&path, &img);
            ctx_for_cmd.send_viewport_cmd(egui::ViewportCommand::Close);
        });
        self.shot = None;
    }
}

/// Сохранить кадр как сырые RGBA + файл `<path>.size` («WxH»).
fn save_shot(path: &Path, img: &egui::ColorImage) {
    let [w, h] = img.size();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for c in img.pixels() {
        rgba.extend_from_slice(&[c.r(), c.g(), c.b(), c.a()]);
    }
    let _ = std::fs::write(path, rgba);
    let _ = std::fs::write(path.with_extension("size"), format!("{w}x{h}"));
}

impl Drop for App {
    fn drop(&mut self) {
        save_state(&self.state);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_focus_events(&ctx);
        self.poll_open_dialog();
        self.maybe_request_shot(&ctx);

        // Drag & drop .md на окно.
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped {
            if p.is_file() {
                self.open_file(p);
            }
        }

        // Ctrl+O как открыть.
        if ctx.input(|i| i.key_pressed(egui::Key::O)) && ctx.input(|i| i.modifiers.ctrl) {
            self.spawn_open_dialog();
        }

        // Escape — сохранить состояние и выйти.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.save_now(&ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.menu(ui);
        self.file_bar(ui);
        self.content(ui);
        self.open_pending_links();
        self.dialogs(&ctx);
        self.autosave(&ctx);

        // Если по клику открыли другой файл — перерисовать сразу.
        if !self.link_queue.lock().unwrap().is_empty() {
            ctx.request_repaint();
        }

        // Репайнт в простое (только при фокусе) — автосохранение всегда успевает
        // сработать, а в фоне мы не выводим кадры в перекрытый swapchain.
        if self.had_focus {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

fn path_key(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn main() -> eframe::Result<()> {
    let state = load_state();
    let viewport = initial_viewport(&state);
    let options = eframe::NativeOptions {
        viewport,
        // Явно glow: при включённом и glow, и wgpu eframe по умолчанию выбрал бы wgpu.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "MD Viewer",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc, state)))),
    )
}

// ------------------------------------------------------------------------------------------------
// Тесты (без GUI)
// ------------------------------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmpfile(dir: &Path, name: &str, data: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::File::create(&p).unwrap().write_all(data.as_bytes()).unwrap();
        p
    }

    #[test]
    fn state_roundtrip() {
        let mut s = State::default();
        s.window = Some(WinGeom { x: 10, y: 20, w: 800.0, h: 600.0, maximized: false });
        s.touch("a.md");
        s.set_scroll("a.md", 123.5);
        let text = toml::to_string_pretty(&s).unwrap();
        let back: State = toml::from_str(&text).unwrap();
        assert_eq!(back.window.unwrap().x, 10);
        assert_eq!(back.scroll_for("a.md"), Some(123.5));
    }

    #[test]
    fn recent_caps_at_100() {
        let mut s = State::default();
        for i in 0..150 {
            s.touch(&format!("file{i}.md"));
        }
        assert_eq!(s.recent.len(), 100);
        // Самый новый — в начале, самый старый вытеснен.
        assert_eq!(s.recent[0].path, "file149.md");
        assert!(s.scroll_for("file0.md").is_none());
    }

    #[test]
    fn recent_moves_to_front_on_reopen() {
        let mut s = State::default();
        s.touch("a.md");
        s.touch("b.md");
        s.set_scroll("a.md", 42.0);
        s.touch("a.md"); // переоткрыли — в начало, scroll сохранён
        assert_eq!(s.recent[0].path, "a.md");
        assert_eq!(s.scroll_for("a.md"), Some(42.0));
    }

    #[test]
    fn images_absolutized() {
        let dir = std::env::temp_dir().join("mdviewer-test-dir");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        tmpfile(&dir, "pic.png", "");
        let md = "Привет\n\n![котик](pic.png)\n\nи <img src=\"raw.png\"> ок\n\n[link](pic.png)";
        let out = absolutize_images(md, Some(&dir));
        let abs = dir.join("pic.png").to_string_lossy().replace('\\', "/");
        // Локальная картинка становится `file:///` URI — иначе egui её не загрузит.
        assert!(out.contains(&format!("![котик](file:///{})", abs)), "got: {out}");
        // внешние пути не трогаем
        let md2 = "![a](https://x/y.png) и ![b](data:image/png;base64,aaa)";
        assert_eq!(absolutize_images(md2, Some(&dir)), md2);
    }

    #[test]
    fn images_without_base_unchanged() {
        let md = "![x](pic.png)";
        assert_eq!(absolutize_images(md, None), md);
    }

    /// Реальный 1×1 красный PNG.
    const TEST_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    /// Планка с путём обязана порождать текст в верхней панели (регрессия «пустой плашки»).
    #[test]
    fn file_bar_emits_text_shape() {
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
            ..Default::default()
        };
        let mut full = ctx.run_ui(raw, |ui| {
            egui::Panel::top("filebar").show(ui, |ui| {
                ui.add_space(2.0);
                let name = "C:\\temp\\sample.md";
                egui::Frame::NONE
                    .fill(ui.visuals().faint_bg_color)
                    .show(ui, |ui| {
                        ui.set_min_height(22.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
                        });
                    });
                ui.add_space(2.0);
            });
        });
        // Ищем текст с путём среди отрисованных фигур верхней области.
        let mut found = false;
        for clipped in &full.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                if t.galley.job.text.contains("sample.md") {
                    found = true;
                    break;
                }
            }
        }
        full.textures_delta.clear();
        assert!(found, "плашка не породила текстовой фигуры с путём");
    }

    /// Сквозная проверка: `file://` URI реально грузится egui (bytes loader + декод PNG).
    #[test]
    fn local_image_loads_via_file_uri() {
        use eframe::egui::load::TexturePoll;
        let ctx = eframe::egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let dir = std::env::temp_dir().join("mdviewer-test-dir-load");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("pic.png");
        std::fs::write(&png, TEST_PNG).unwrap();
        let uri = format!("file:///{}", png.to_string_lossy().replace('\\', "/"));
        // FileLoader читает файл в фоновом потоке: первый вызов — Pending,
        // ждём и пере-спрашиваем до Ready.
        let query = |ctx: &eframe::egui::Context| {
            eframe::egui::Image::new(uri.as_str()).load_for_size(ctx, eframe::egui::vec2(100.0, 100.0))
        };
        let mut settled = false;
        for _ in 0..200 {
            match query(&ctx) {
                Ok(TexturePoll::Ready { .. }) => {
                    settled = true;
                    break;
                }
                Ok(TexturePoll::Pending { .. }) => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(e) => panic!("ошибка загрузки ({uri}): {e:?}"),
            }
        }
        assert!(settled, "картинка так и не загрузилась: {uri}");
    }
}
