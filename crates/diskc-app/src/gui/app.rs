//! The main window: home, scan results, done screen, space map, busy and confirmation overlays.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use diskc_core::catalog::glyphs;
use diskc_core::cleaner::Cleaner;
use diskc_core::demo;
use diskc_core::format;
use diskc_core::guard::Guard;
use diskc_core::localtime::LocalTime;
use diskc_core::model::{CleanAction, CleanJob, CleanProgress, CleanResult, CleanupCategory, Safety, ScanResult};
use diskc_core::native;
use diskc_core::prefs::Preferences;
use diskc_core::scanner::{Scanner, ScannerOptions};
use diskc_core::space::{self, SpaceListing, SpaceNode};
use diskc_core::system_paths::SystemPaths;

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Frame, Label, Layout, Margin, Rect, ScrollArea, Sense, Stroke, Ui, pos2, vec2};

use super::shots::{ShotScript, ShotStep};
use super::theme::{self, ACCENT, BORDER, CARD, MUTED, REVIEW, REVIEW_SOFT, SAFE, SUBTLE, TEXT, TRACK};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Home,
    Results,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nav {
    Clean,
    Space,
}

struct CatVm {
    model: CleanupCategory,
    selected: bool,
    expanded: bool,
}

enum ScanMsg {
    Progress(String),
    Done(Option<ScanResult>),
}

enum CleanMsg {
    Progress(CleanProgress),
    Done(Option<CleanResult>),
}

struct SpaceMsg {
    generation: u64,
    result: Result<SpaceListing, String>,
}

enum Job {
    Scan(Receiver<ScanMsg>),
    Clean { rx: Receiver<CleanMsg>, recycle: bool, also_settings: bool },
}

struct Busy {
    title: String,
    text: String,
    fraction: Option<f32>,
    cancel: Arc<AtomicBool>,
    started: Instant,
    job: Job,
}

struct ConfirmState {
    title: String,
    body: String,
    ok_label: String,
    jobs: Vec<CleanJob>,
    recycle: bool,
    also_settings: bool,
}

struct DoneInfo {
    title: String,
    big: String,
    lines: Vec<String>,
    extra: Option<String>,
}

struct HomeInfo {
    drive_label: String,
    free_text: String,
    detail: String,
    used_fraction: f32,
}

/// The drive root ("C:\") that holds a folder.
fn system_root(windows: &std::path::Path) -> String {
    let s = windows.to_string_lossy().replace('/', "\\");
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' {
        format!("{}:\\", (b[0] as char).to_ascii_uppercase())
    } else {
        "C:\\".to_string()
    }
}

fn compute_home(demo: bool, paths: &SystemPaths) -> HomeInfo {
    if demo {
        // Demo mode shows sample numbers, so nothing about the real disk is read.
        let total = demo::demo_capacity_bytes();
        let free = demo::demo_free_bytes();
        let used = total.saturating_sub(free);
        return HomeInfo {
            drive_label: "C: 盘 · 系统盘（演示数据）".to_string(),
            free_text: format::bytes(free),
            detail: demo::demo_used_text(),
            used_fraction: if total > 0 { used as f32 / total as f32 } else { 0.0 },
        };
    }
    let root = system_root(&paths.windows);
    match space::drive_info(&root) {
        Some((_, free, total)) if total > 0 => {
            let used = total.saturating_sub(free);
            HomeInfo {
                drive_label: format!("{} 盘 · 系统盘", root.trim_end_matches('\\')),
                free_text: format::bytes(free),
                detail: format!(
                    "已用 {} / 共 {}（{}%）",
                    format::bytes(used),
                    format::bytes(total),
                    (100.0 * used as f64 / total as f64).round() as u64
                ),
                used_fraction: used as f32 / total as f32,
            }
        }
        _ => HomeInfo { drive_label: "C: 盘".to_string(), free_text: "—".to_string(), detail: String::new(), used_fraction: 0.0 },
    }
}

fn scan_note(demo: bool, prefs: &Preferences) -> String {
    if demo {
        return "演示模式：使用示例数据".to_string();
    }
    match prefs.last_scan_utc {
        Some(t) => format!("上次扫描：{}", format::when(LocalTime::from_system_time(UNIX_EPOCH + Duration::from_secs(t)))),
        None => "还没有扫描过".to_string(),
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- layout helpers

/// Places the content in a column of at most max_width, centred in the available width.
fn column<R>(ui: &mut Ui, max_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let full = ui.available_rect_before_wrap();
    let w = full.width().min(max_width);
    let rect = Rect::from_min_max(pos2(full.center().x - w / 2.0, full.top()), pos2(full.center().x + w / 2.0, full.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    let r = add(&mut child);
    let used = child.min_rect();
    ui.advance_cursor_after_rect(used);
    r
}

fn wrapped(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) {
    ui.add(Label::new(theme::regular(text, size, color)).wrap());
}

fn fill_width(ui: &mut Ui) {
    let w = ui.available_width();
    ui.set_min_width(w);
}

/// A block of fixed width inside a horizontal row. It never grows sideways, whatever its
/// contents do, so neighbours get predictable widths (nested auto-sized layouts inside a
/// right-to-left parent otherwise grab the whole remaining width).
/// Pass `height = 0.0` for multi-line blocks anchored at the top of the row, or the line
/// height for single-line blocks whose layout centres its content vertically.
fn hblock<R>(ui: &mut Ui, width: f32, height: f32, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = width.max(0.0);
    ui.allocate_ui_with_layout(vec2(width, height.max(0.0)), layout, |ui| {
        ui.set_width(width);
        add(ui)
    })
    .inner
}

/// A rounded track with a filled share (the home drive bar and the space-map bars).
fn bar(ui: &mut Ui, fraction: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same((height / 2.0).round() as u8);
    painter.rect_filled(rect, radius, TRACK);
    let f = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    if f > 0.0 {
        let w = (f * width).max(if height > 6.5 { 8.0 } else { 2.0 }).min(width);
        let mut fill = rect;
        fill.set_width(w);
        painter.rect_filled(fill, radius, ACCENT);
    }
}

fn info_card(ui: &mut Ui, glyph: char, color: Color32, title: &str, body: &str) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            fill_width(ui);
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.add(Label::new(theme::icon_text(glyph, 18.0, color)));
            ui.add_space(8.0);
            ui.add(Label::new(theme::strong(title, 14.0, TEXT)));
            ui.add_space(5.0);
            ui.add(Label::new(theme::regular(body, 12.5, MUTED)).wrap());
        });
}

// ---------------------------------------------------------------- the app

pub struct DiskcApp {
    demo: bool,
    paths: SystemPaths,
    scanner: Arc<Scanner>,
    prefs: Preferences,
    nav: Nav,
    view: View,
    result: Option<ScanResult>,
    categories: Vec<CatVm>,
    headline: String,
    subline: String,
    note_override: Option<String>,
    home: HomeInfo,
    home_scan_note: String,
    done: Option<DoneInfo>,
    busy: Option<Busy>,
    confirm: Option<ConfirmState>,
    // space map
    space_drives: Vec<(String, String)>,
    space_drive: usize,
    space_loaded: bool,
    space_path: String,
    space_loading: bool,
    space_generation: u64,
    space_rx: Option<Receiver<SpaceMsg>>,
    space_listing: Option<SpaceListing>,
    space_summary: String,
    space_summary_sub: String,
    space_up: Option<String>,
    // screenshots
    shots: Option<ShotScript>,
    shots_close: bool,
}

impl DiskcApp {
    pub fn new(cc: &eframe::CreationContext<'_>, demo: bool, shots_dir: Option<PathBuf>, live: bool) -> Self {
        theme::setup(&cc.egui_ctx);
        let paths = SystemPaths::current();
        let guard = Guard::create(&paths);
        let scanner = Arc::new(Scanner::new(paths.clone(), guard, ScannerOptions::default()));
        let prefs = Preferences::load(None);
        let home_scan_note = scan_note(demo, &prefs);
        let home = compute_home(demo, &paths);
        let shots = shots_dir.map(|dir| {
            let _ = std::fs::create_dir_all(&dir);
            if live { ShotScript::live(&dir) } else { ShotScript::demo(&dir) }
        });
        Self {
            demo,
            paths,
            scanner,
            prefs,
            nav: Nav::Clean,
            view: View::Home,
            result: None,
            categories: Vec::new(),
            headline: "发现可以清理的内容".to_string(),
            subline: String::new(),
            note_override: None,
            home,
            home_scan_note,
            done: None,
            busy: None,
            confirm: None,
            space_drives: Vec::new(),
            space_drive: 0,
            space_loaded: false,
            space_path: String::new(),
            space_loading: false,
            space_generation: 0,
            space_rx: None,
            space_listing: None,
            space_summary: "—".to_string(),
            space_summary_sub: String::new(),
            space_up: None,
            shots,
            shots_close: false,
        }
    }

    fn switch_nav(&mut self, nav: Nav) {
        self.nav = nav;
        if nav == Nav::Space && !self.space_loaded {
            self.space_loaded = true;
            self.load_drives();
        }
    }

    // ------------------------------------------------------------ scanning

    fn start_scan(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.view = View::Home;
        self.nav = Nav::Clean;
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<ScanMsg>();
        let demo = self.demo;
        let scanner = Arc::clone(&self.scanner);
        let cancel_thread = Arc::clone(&cancel);
        thread::spawn(move || {
            if demo {
                // Sample data: wait a moment so the busy overlay is visible, but read nothing.
                thread::sleep(Duration::from_millis(300));
                let out = if cancel_thread.load(Ordering::Relaxed) { None } else { Some(demo::create()) };
                let _ = tx.send(ScanMsg::Done(out));
                return;
            }
            let progress = |s: &str| {
                let _ = tx.send(ScanMsg::Progress(s.to_string()));
            };
            let result = scanner.scan(&progress, &|| cancel_thread.load(Ordering::Relaxed));
            let _ = tx.send(ScanMsg::Done(result.ok()));
        });
        self.busy = Some(Busy {
            title: "正在扫描…".to_string(),
            text: "准备中".to_string(),
            fraction: None,
            cancel,
            started: Instant::now(),
            job: Job::Scan(rx),
        });
    }

    fn finish_scan(&mut self, result: Option<ScanResult>) {
        self.busy = None;
        let Some(result) = result else {
            self.view = View::Home;
            return;
        };
        self.result = Some(result);
        if !self.demo {
            self.prefs.last_scan_utc = Some(now_unix());
            self.prefs.save(None);
            self.home_scan_note = format!("上次扫描：{}", format::when(LocalTime::now()));
        }
        self.build_categories();
        self.view = View::Results;
        self.note_override = None;
    }

    fn build_categories(&mut self) {
        self.categories.clear();
        let Some(result) = &self.result else { return };
        for category in &result.categories {
            if !category.has_content() {
                continue;
            }
            self.categories.push(CatVm { selected: category.selected_by_default, expanded: false, model: category.clone() });
        }
        let total: u64 = self.categories.iter().map(|c| c.model.size()).sum();
        if self.categories.is_empty() {
            self.headline = "没有找到可以清理的内容".to_string();
            self.subline = "这里很干净。你仍然可以用「空间地图」看看大文件都藏在哪些文件夹里。".to_string();
        } else {
            self.headline = format!("发现 {} 可以清理", format::bytes(total));
            self.subline = "绿色“安全”项默认已勾选；黄色“由你决定”项默认不勾选，勾选后会先把文件放进回收站。".to_string();
        }
    }

    /// Text under the results list and whether "clean selected" should be enabled.
    fn selection_summary(&self) -> (String, String, bool) {
        let mut bytes = 0u64;
        let mut review_bytes = 0u64;
        let mut settings_bytes = 0u64;
        let mut count = 0usize;
        for vm in &self.categories {
            if !vm.selected || !vm.model.has_content() {
                continue;
            }
            if vm.model.action == CleanAction::OpenSettings {
                settings_bytes += vm.model.size();
                continue;
            }
            bytes += vm.model.size();
            count += 1;
            if vm.model.safety == Safety::Review {
                review_bytes += vm.model.size();
            }
        }
        let total_text = format!("已选择 {}", format::bytes(bytes));
        let mut parts: Vec<String> = Vec::new();
        if count == 0 {
            parts.push("勾选你想清理的内容".to_string());
        } else {
            parts.push(format!("{count} 个分类"));
            if review_bytes > 0 {
                if self.prefs.recycle_review {
                    parts.push(format!("其中 {} 会放进回收站", format::bytes(review_bytes)));
                } else {
                    parts.push(format!("其中 {} 会被永久删除", format::bytes(review_bytes)));
                }
            }
        }
        if settings_bytes > 0 {
            parts.push("Windows.old 会打开 Windows 存储设置".to_string());
        }
        let note = self.note_override.clone().unwrap_or_else(|| parts.join(" · "));
        (total_text, note, count > 0 || settings_bytes > 0)
    }

    // ------------------------------------------------------------ cleaning

    fn clean_clicked(&mut self) {
        if self.busy.is_some() || self.confirm.is_some() {
            return;
        }
        let selected: Vec<&CatVm> = self.categories.iter().filter(|c| c.selected && c.model.has_content()).collect();
        // The Recycle Bin job carries no paths, so its single item is always allowed; every other
        // job only passes on the items the guard accepted during the scan (checked again by the cleaner).
        let jobs: Vec<CleanJob> = selected
            .iter()
            .filter(|c| matches!(c.model.action, CleanAction::Delete | CleanAction::EmptyRecycleBin))
            .map(|c| CleanJob {
                category: c.model.clone(),
                items: if c.model.action == CleanAction::EmptyRecycleBin {
                    c.model.items.clone()
                } else {
                    c.model.items.iter().filter(|i| i.allowed).cloned().collect()
                },
            })
            .filter(|j| !j.items.is_empty())
            .collect();
        let settings_count = selected.iter().filter(|c| c.model.action == CleanAction::OpenSettings).count();
        if jobs.is_empty() && settings_count == 0 {
            return;
        }
        // Only Windows.old was selected: there is nothing for us to delete, just open Storage settings.
        if jobs.is_empty() {
            native::shell_open("ms-settings:storagesense");
            self.note_override = Some("已打开 Windows 存储设置：在“临时文件”里勾选“以前的 Windows 安装”即可清理 Windows.old。".to_string());
            return;
        }
        let recycle = self.prefs.recycle_review;
        let (title, body, ok_label) = confirm_text(&jobs, settings_count > 0, recycle);
        self.confirm = Some(ConfirmState { title, body, ok_label, jobs, recycle, also_settings: settings_count > 0 });
    }

    fn start_clean(&mut self, state: ConfirmState) {
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<CleanMsg>();
        let demo = self.demo;
        let jobs = state.jobs;
        let recycle = state.recycle;
        let also_settings = state.also_settings;
        let cancel_thread = Arc::clone(&cancel);
        let guard = self.scanner.guard().clone();
        thread::spawn(move || {
            if demo {
                let out = simulate_clean(&jobs, &tx, &cancel_thread);
                let _ = tx.send(CleanMsg::Done(out));
                return;
            }
            let cleaner = Cleaner::new(guard);
            let progress = |p: CleanProgress| {
                let _ = tx.send(CleanMsg::Progress(p));
            };
            let result = cleaner.run(&jobs, &progress, recycle, &|| cancel_thread.load(Ordering::Relaxed));
            let _ = tx.send(CleanMsg::Done(result.ok()));
        });
        self.busy = Some(Busy {
            title: "正在清理…".to_string(),
            text: "准备中".to_string(),
            fraction: None,
            cancel,
            started: Instant::now(),
            job: Job::Clean { rx, recycle, also_settings },
        });
    }

    fn finish_clean(&mut self, result: Option<CleanResult>, recycle: bool, also_settings: bool) {
        self.busy = None;
        match result {
            Some(r) => {
                self.show_done(r, also_settings, recycle);
                if also_settings && !self.demo {
                    native::shell_open("ms-settings:storagesense");
                }
            }
            None => {
                self.view = View::Results;
                self.note_override = Some("清理已取消：已经删掉的文件不会恢复，重新扫描可以看到最新结果。".to_string());
            }
        }
    }

    fn show_done(&mut self, r: CleanResult, also_settings: bool, _recycle: bool) {
        self.view = View::Done;
        let title = if self.demo { "演示完成（没有删除任何真实文件）" } else { "清理完成" }.to_string();
        let big = format!("释放了 {}", format::bytes(r.freed + r.recycled));
        let mut lines: Vec<String> = Vec::new();
        if r.freed > 0 {
            lines.push(format!("永久删除：{}", format::bytes(r.freed)));
        }
        if r.recycled > 0 {
            lines.push(format!("放入回收站：{}（需要时可以还原）", format::bytes(r.recycled)));
        }
        lines.push(format!("共处理 {} 个文件", format::count(r.files)));
        if r.skipped > 0 {
            lines.push(format!("跳过 {}：正在使用或没有权限的文件不会被强制删除", format::bytes(r.skipped)));
        }
        let extra = if also_settings {
            Some(
                if self.demo {
                    "Windows.old 需要你自己在 Windows 存储设置里清理（演示模式不会打开设置）。"
                } else {
                    "已为你打开 Windows 存储设置：在“临时文件”里勾选“以前的 Windows 安装”，即可清理 Windows.old。"
                }
                .to_string(),
            )
        } else {
            None
        };
        self.done = Some(DoneInfo { title, big, lines, extra });
        self.home = compute_home(self.demo, &self.paths);
    }

    // ------------------------------------------------------------ background jobs

    fn poll_background(&mut self) {
        let Some(busy) = &mut self.busy else { return };
        // (received a Done message?, payload)
        let mut finished_scan: Option<(bool, Option<ScanResult>)> = None;
        let mut finished_clean: Option<(bool, Option<CleanResult>, bool, bool)> = None;
        match &busy.job {
            Job::Scan(rx) => loop {
                match rx.try_recv() {
                    Ok(ScanMsg::Progress(s)) => busy.text = s,
                    Ok(ScanMsg::Done(r)) => {
                        finished_scan = Some((true, r));
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished_scan = Some((false, None));
                        break;
                    }
                }
            },
            Job::Clean { rx, recycle, also_settings } => {
                let (recycle, also_settings) = (*recycle, *also_settings);
                loop {
                    match rx.try_recv() {
                        Ok(CleanMsg::Progress(p)) => {
                            busy.fraction = Some(p.fraction.clamp(0.0, 1.0));
                            busy.text = p.step;
                        }
                        Ok(CleanMsg::Done(r)) => {
                            finished_clean = Some((true, r, recycle, also_settings));
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            finished_clean = Some((false, None, recycle, also_settings));
                            break;
                        }
                    }
                }
            }
        }
        if let Some((got, result)) = finished_scan {
            if got {
                self.finish_scan(result);
            } else {
                self.busy = None;
                self.view = View::Home;
            }
        } else if let Some((got, result, recycle, also_settings)) = finished_clean {
            if got {
                self.finish_clean(result, recycle, also_settings);
            } else {
                self.finish_clean(None, recycle, also_settings);
            }
        }
    }
}

/// Demo cleaning: walks through the same steps and reports numbers, but touches nothing.
fn simulate_clean(jobs: &[CleanJob], tx: &mpsc::Sender<CleanMsg>, cancel: &AtomicBool) -> Option<CleanResult> {
    let total = jobs.iter().flat_map(|j| j.items.iter()).map(|i| i.size).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut freed = 0u64;
    let mut recycled = 0u64;
    let mut files = 0u64;
    for job in jobs {
        for item in &job.items {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            thread::sleep(Duration::from_millis(90));
            done += item.size;
            files += item.file_count;
            if job.category.safety == Safety::Review && job.category.action == CleanAction::Delete {
                recycled += item.size;
            } else {
                freed += item.size;
            }
            let _ = tx.send(CleanMsg::Progress(CleanProgress {
                fraction: done as f32 / total as f32,
                step: format!("正在清理：{}", job.category.title),
            }));
        }
    }
    let _ = tx.send(CleanMsg::Progress(CleanProgress { fraction: 1.0, step: "清理完成".to_string() }));
    Some(CleanResult { freed, skipped: 0, files, recycled })
}

/// The texts of the confirmation dialog, built exactly like the WPF version.
fn confirm_text(jobs: &[CleanJob], also_settings: bool, recycle: bool) -> (String, String, String) {
    let mut safe_bytes = 0u64;
    let mut review_bytes = 0u64;
    let mut safe_count = 0usize;
    let mut review_count = 0usize;
    let mut selected_count = 0usize;
    let mut empties_bin = false;
    for job in jobs {
        let size: u64 = job.items.iter().map(|i| i.size).sum();
        selected_count += job.items.len();
        if job.category.safety == Safety::Review && job.category.action == CleanAction::Delete {
            review_bytes += size;
            review_count += job.items.len();
        } else {
            safe_bytes += size;
            safe_count += job.items.len();
            if job.category.action == CleanAction::EmptyRecycleBin {
                empties_bin = true;
            }
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let (title, ok_label) = if review_count == 0 {
        lines.push(format!("将清理 {} 项，共 {}。", selected_count, format::bytes(safe_bytes)));
        lines.push("正在被程序使用的文件会自动跳过，不会强制删除。".to_string());
        ("确认清理".to_string(), "确认清理".to_string())
    } else {
        if safe_count > 0 {
            lines.push(format!("• 安全项 {} 项（{}）：永久删除缓存和临时文件。", safe_count, format::bytes(safe_bytes)));
        }
        if recycle {
            lines.push(format!("• 由你决定的 {} 项（{}）：放进回收站，需要时可以还原。", review_count, format::bytes(review_bytes)));
        } else {
            lines.push(format!("• 由你决定的 {} 项（{}）：永久删除，无法还原。", review_count, format::bytes(review_bytes)));
        }
        let t = if recycle { "确认放进回收站" } else { "确认永久删除" };
        let ok = if recycle { "放进回收站并清理" } else { "永久删除" };
        (t.to_string(), ok.to_string())
    };
    if also_settings {
        lines.push("• Windows.old：会打开 Windows 存储设置，由你手动清理。".to_string());
    }
    if recycle && empties_bin {
        lines.push("注意：同时勾选了“清空回收站”。旧的回收站内容会先被清空，本次放进回收站的文件随后才放进去，会保留下来。".to_string());
    }
    (title, lines.join("\n"), ok_label)
}

// ---------------------------------------------------------------- views

impl DiskcApp {
    fn title_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("titlebar")
            .frame(Frame::new().fill(CARD).inner_margin(Margin { left: 22, right: 22, top: 11, bottom: 10 }))
            .show(ctx, |ui| {
                let full = ui.clip_rect();
                ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0_f32, BORDER));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(9), ACCENT);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        glyphs::DELETE.to_string(),
                        FontId::new(14.0, theme::icons()),
                        Color32::WHITE,
                    );
                    ui.add_space(10.0);
                    ui.add(Label::new(theme::strong("DiskClean", 17.0, TEXT)));
                    if self.demo {
                        ui.add_space(10.0);
                        Frame::new().fill(REVIEW_SOFT).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                            ui.add(Label::new(theme::strong("演示模式 · 不会动真实文件", 11.0, REVIEW)));
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if theme::nav_pill(ui, "空间地图", self.nav == Nav::Space).clicked() {
                            self.switch_nav(Nav::Space);
                        }
                        if theme::nav_pill(ui, "清理", self.nav == Nav::Clean).clicked() {
                            self.switch_nav(Nav::Clean);
                        }
                    });
                });
            });
    }

    fn results_bar(&mut self, ctx: &egui::Context) -> (bool, bool) {
        let (mut rescan, mut clean) = (false, false);
        let (total_text, note, can_clean) = self.selection_summary();
        let busy = self.busy.is_some();
        egui::TopBottomPanel::bottom("results-bar")
            .frame(Frame::new().fill(CARD).inner_margin(Margin { left: 30, right: 30, top: 12, bottom: 12 }))
            .show(ctx, |ui| {
                let full = ui.clip_rect();
                ui.painter().hline(full.x_range(), full.top() + 0.5, Stroke::new(1.0_f32, BORDER));
                column(ui, 900.0, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if theme::primary_button(ui, "清理所选", can_clean && !busy).clicked() {
                            clean = true;
                        }
                        if theme::ghost_button(ui, "重新扫描", !busy).clicked() {
                            rescan = true;
                        }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add(Label::new(theme::strong(total_text, 18.0, TEXT)));
                            ui.add_space(2.0);
                            ui.add(Label::new(theme::regular(note, 12.0, MUTED)).truncate());
                        });
                    });
                });
            });
        (rescan, clean)
    }

    fn home_view(&mut self, ui: &mut Ui) {
        let mut scan = false;
        theme::scroll_style(ui);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("home").show(ui, |ui| {
            theme::scroll_content_style(ui);
            ui.add_space(26.0);
            column(ui, 900.0, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                ui.add(Label::new(theme::strong("看看是什么占满了磁盘", 26.0, TEXT)));
                ui.add_space(7.0);
                wrapped(
                    ui,
                    "DiskClean 只读扫描常见的缓存、临时文件和更新残留，告诉你每一项是什么、是否安全，再由你决定要不要清理。",
                    14.0,
                    MUTED,
                );
                ui.add_space(20.0);
                theme::card_padded(22).show(ui, |ui| {
                    fill_width(ui);
                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                    let full = ui.available_width();
                    let right_w = 180.0_f32.min(full * 0.4);
                    let left_w = (full - right_w - 12.0).max(120.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        hblock(ui, left_w, 0.0, Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add(Label::new(theme::regular(self.home.drive_label.clone(), 13.0, MUTED)));
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add(Label::new(theme::strong(self.home.free_text.clone(), 34.0, TEXT)));
                                hblock(ui, 40.0, 42.0, Layout::left_to_right(Align::Max), |ui| {
                                    ui.add(Label::new(theme::regular("可用", 15.0, MUTED)));
                                });
                            });
                        });
                        ui.add_space(12.0);
                        hblock(ui, right_w, 0.0, Layout::top_down(Align::Max), |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            if theme::primary_button(ui, "开始扫描", self.busy.is_none()).clicked() {
                                scan = true;
                            }
                            ui.add_space(7.0);
                            ui.add(Label::new(theme::regular(self.home_scan_note.clone(), 12.0, MUTED)).wrap());
                        });
                    });
                    ui.add_space(16.0);
                    let w = ui.available_width();
                    bar(ui, self.home.used_fraction, w, 10.0);
                    ui.add_space(8.0);
                    ui.add(Label::new(theme::regular(self.home.detail.clone(), 12.0, MUTED)));
                });
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
                ui.columns(3, |cols| {
                    info_card(&mut cols[0], glyphs::SHIELD, SAFE, "不碰你的个人文件", "文档、桌面、图片、音乐和下载文件夹本身都被硬性保护。");
                    info_card(&mut cols[1], glyphs::SEARCH, ACCENT, "先看清，再删除", "扫描是只读的。每一项都会说明是什么、是否安全，清理前还要你确认。");
                    info_card(&mut cols[2], glyphs::LOCK, REVIEW, "正在用的文件会跳过", "从不强制删除，也不跟随快捷方式和目录链接跑到别处。");
                });
                ui.add_space(30.0);
            });
        });
        if scan {
            self.start_scan();
        }
    }

    fn results_view(&mut self, ui: &mut Ui) {
        theme::scroll_style(ui);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("results").show(ui, |ui| {
            theme::scroll_content_style(ui);
            ui.add_space(24.0);
            column(ui, 900.0, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                ui.add(Label::new(theme::strong(self.headline.clone(), 24.0, TEXT)));
                ui.add_space(6.0);
                wrapped(ui, self.subline.clone(), 14.0, MUTED);
                ui.add_space(16.0);
                if self.categories.is_empty() {
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| {
                        ui.add(Label::new(theme::regular("太干净了，没有找到可以清理的缓存或残留。", 14.0, MUTED)));
                    });
                }
                for i in 0..self.categories.len() {
                    self.category_card(ui, i);
                    ui.add_space(10.0);
                }
                ui.add_space(6.0);
            });
        });
    }

    fn category_card(&mut self, ui: &mut Ui, idx: usize) {
        let mut toggle = false;
        let mut changed = false;
        {
            let cat = &mut self.categories[idx];
            let model = &cat.model;
            let mut selected = cat.selected;
            let mut clicked = false;
            let expanded = cat.expanded;
            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 14 })
                .show(ui, |ui| {
                    fill_width(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        hblock(ui, 18.0, 0.0, Layout::top_down(Align::Min), |ui| {
                            ui.add_space(3.0);
                            clicked = theme::checkbox(ui, &mut selected, model.has_content()).clicked();
                        });
                        ui.add_space(14.0);
                        theme::icon_tile(ui, model.glyph, 38.0);
                        ui.add_space(16.0);
                        let rest = ui.available_width().max(160.0);
                        hblock(ui, rest, 0.0, Layout::left_to_right(Align::Min), |ui| {
                            let right_w = 116.0_f32.min(rest * 0.3);
                            let text_w = (rest - right_w - 12.0).max(80.0);
                            // the text column takes the rest
                            hblock(ui, text_w, 0.0, Layout::top_down(Align::Min), |ui| {
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.add(Label::new(theme::strong(model.title, 16.0, TEXT)));
                                    let review = model.safety == Safety::Review;
                                    let badge_text = if model.action == CleanAction::OpenSettings {
                                        "交给 Windows"
                                    } else if review {
                                        "由你决定"
                                    } else {
                                        "安全"
                                    };
                                    theme::badge(ui, badge_text, review);
                                });
                                ui.add_space(5.0);
                                ui.add(Label::new(theme::regular(model.description, 12.5, MUTED)).wrap());
                                if let Some(hint) = model.hint.as_deref().filter(|h| !h.is_empty()) {
                                    ui.add_space(6.0);
                                    ui.add(Label::new(theme::regular(hint, 12.0, REVIEW)).wrap());
                                }
                                if !model.items.is_empty() && model.action != CleanAction::EmptyRecycleBin {
                                    ui.add_space(5.0);
                                    let (text, glyph) = if expanded {
                                        (format!("收起 {} 项", model.items.len()), glyphs::CHEVRON_UP)
                                    } else {
                                        (format!("查看 {} 项明细", model.items.len()), glyphs::CHEVRON_DOWN)
                                    };
                                    if theme::link_button(ui, &text, Some(glyph)).clicked() {
                                        toggle = true;
                                    }
                                }
                            });
                            ui.add_space(12.0);
                            // size on the right
                            hblock(ui, right_w, 0.0, Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                ui.add(Label::new(theme::strong(format::bytes(model.size()), 19.0, TEXT)));
                                ui.add_space(2.0);
                                let unit = if model.action == CleanAction::EmptyRecycleBin { "个项目" } else { "个文件" };
                                ui.add(Label::new(theme::regular(format!("{} {unit}", format::count(model.file_count())), 12.0, MUTED)));
                            });
                        });
                    });
                    if expanded && !model.items.is_empty() {
                        ui.add_space(8.0);
                        Frame::new()
                            .fill(SUBTLE)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(4))
                            .show(ui, |ui| {
                                fill_width(ui);
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                for item in &model.items {
                                    ui.add_space(5.0);
                                    let full = ui.available_width();
                                    let count_w = 92.0;
                                    let size_w = 80.0;
                                    let name_w = (full - count_w - size_w - 16.0).max(80.0);
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                        hblock(ui, name_w, 20.0, Layout::left_to_right(Align::Center), |ui| {
                                            ui.add(Label::new(theme::strong(item.name.clone(), 13.0, TEXT)).truncate());
                                            if let Some(d) = item.detail.as_deref().filter(|d| !d.is_empty()) {
                                                ui.add_space(6.0);
                                                ui.add(Label::new(theme::regular(d, 12.0, MUTED)).truncate());
                                            }
                                        });
                                        ui.add_space(8.0);
                                        hblock(ui, count_w, 20.0, Layout::right_to_left(Align::Center), |ui| {
                                            ui.add(Label::new(theme::regular(format!("{} 个文件", format::count(item.file_count)), 12.0, MUTED)));
                                        });
                                        ui.add_space(8.0);
                                        hblock(ui, size_w, 20.0, Layout::right_to_left(Align::Center), |ui| {
                                            ui.add(Label::new(theme::strong(format::bytes(item.size), 13.0, TEXT)));
                                        });
                                    });
                                    ui.add_space(5.0);
                                }
                            });
                    }
                });
            cat.selected = selected;
            if clicked {
                changed = true;
            }
            if toggle {
                cat.expanded = !cat.expanded;
            }
        }
        if changed {
            self.note_override = None;
        }
    }

    fn done_view(&mut self, ui: &mut Ui) {
        let mut go_home = false;
        let mut again = false;
        theme::scroll_style(ui);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("done").show(ui, |ui| {
            theme::scroll_content_style(ui);
            let Some(done) = &self.done else { return };
            let h = ui.available_height();
            ui.add_space(((h - 310.0) / 2.0).max(30.0));
            column(ui, 580.0, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    theme::glyph_circle(ui, glyphs::CHECK, 76.0, theme::SAFE_SOFT, SAFE);
                    ui.add_space(16.0);
                    ui.add(Label::new(theme::strong(done.title.clone(), 26.0, TEXT)));
                    ui.add_space(6.0);
                    ui.add(Label::new(theme::strong(done.big.clone(), 40.0, ACCENT)));
                    ui.add_space(8.0);
                    for line in &done.lines {
                        ui.add(Label::new(theme::regular(line.clone(), 14.0, MUTED)));
                    }
                    if let Some(extra) = &done.extra {
                        ui.add_space(10.0);
                        ui.add(Label::new(theme::regular(extra.clone(), 13.0, REVIEW)).wrap());
                    }
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        // centre the two buttons: ghost 88 wide + gap 10 + primary 108 wide
                        ui.add_space(((ui.available_width() - 206.0) / 2.0).max(0.0));
                        if theme::ghost_button(ui, "返回首页", true).clicked() {
                            go_home = true;
                        }
                        if theme::primary_button(ui, "再扫一次", self.busy.is_none()).clicked() {
                            again = true;
                        }
                    });
                    ui.add_space(30.0);
                });
            });
        });
        if go_home {
            self.view = View::Home;
        }
        if again {
            self.start_scan();
        }
    }

    // ------------------------------------------------------------ space map

    fn load_drives(&mut self) {
        self.space_drives.clear();
        if self.demo {
            self.space_drives.push(("C: 盘（演示数据）".to_string(), "C:\\".to_string()));
        } else {
            for root in space::drives() {
                self.space_drives.push((format!("{} 盘", root.trim_end_matches('\\')), root));
            }
        }
        if self.space_drives.is_empty() {
            return;
        }
        let system = system_root(&self.paths.windows);
        let mut index = 0;
        for (i, (_, root)) in self.space_drives.iter().enumerate() {
            if root.eq_ignore_ascii_case(&system) {
                index = i;
            }
        }
        self.space_drive = index;
        let root = self.space_drives[index].1.clone();
        self.load_space(&root);
    }

    fn load_space(&mut self, path: &str) {
        self.space_path = path.to_string();
        self.space_summary = "正在统计…".to_string();
        self.space_summary_sub = String::new();
        self.space_generation += 1;
        let generation = self.space_generation;
        self.space_rx = None;
        self.space_loading = false;
        if self.demo {
            // Demo mode uses a made-up tree and never scans the real disk.
            let listing = demo::space(path);
            self.show_space_listing(listing);
            return;
        }
        let (tx, rx) = mpsc::channel::<SpaceMsg>();
        self.space_rx = Some(rx);
        self.space_loading = true;
        let path_owned = path.to_string();
        thread::spawn(move || {
            let result = space::scan(std::path::Path::new(&path_owned), 30, &|| false).map_err(|e| e.to_string());
            let _ = tx.send(SpaceMsg { generation, result });
        });
    }

    fn show_space_listing(&mut self, listing: SpaceListing) {
        self.space_loading = false;
        self.space_path = listing.path.to_string_lossy().to_string();
        self.space_up = diskc_core::paths::parent(&self.space_path).filter(|p| std::path::Path::new(p).is_dir());
        let summary = format!("{} 在这里", format::bytes(listing.total_size));
        let tip = if self.demo { "演示数据，不会读取真实磁盘。" } else { "大小只统计真实文件，不跟随链接和快捷方式。" };
        let sub = match listing.free_bytes {
            Some(free) => format!(
                "本盘可用 {}，共 {} · 点文件夹可以继续往下看。{tip}",
                format::bytes(free),
                format::bytes(listing.capacity_bytes.unwrap_or(0))
            ),
            None => format!("点文件夹可以继续往下看。{tip}"),
        };
        self.space_summary = summary;
        self.space_summary_sub = sub;
        self.space_listing = Some(listing);
    }

    fn poll_space(&mut self) {
        let mut received: Option<Result<SpaceMsg, ()>> = None;
        if let Some(rx) = &self.space_rx {
            match rx.try_recv() {
                Ok(m) => received = Some(Ok(m)),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => received = Some(Err(())),
            }
        }
        let Some(received) = received else { return };
        self.space_rx = None;
        self.space_loading = false;
        let Ok(msg) = received else { return };
        if msg.generation != self.space_generation {
            return;
        }
        match msg.result {
            Ok(listing) => self.show_space_listing(listing),
            Err(message) => {
                self.space_summary = "无法读取这个文件夹".to_string();
                self.space_summary_sub = message;
                self.space_listing = None;
                self.space_up = None;
            }
        }
    }

    fn space_view(&mut self, ui: &mut Ui) {
        let mut load: Option<String> = None;
        let mut do_refresh = false;
        let mut do_up = false;
        theme::scroll_style(ui);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("space").show(ui, |ui| {
            theme::scroll_content_style(ui);
            ui.add_space(22.0);
            column(ui, 900.0, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                // Row 1: drive picker, up, path, refresh
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let current = self.space_drives.get(self.space_drive).map(|d| d.0.clone()).unwrap_or_default();
                    let mut selected = self.space_drive;
                    let mut changed: Option<usize> = None;
                    egui::ComboBox::from_id_salt("space-drive").selected_text(current).width(150.0).show_ui(ui, |ui| {
                        for (i, (label, _)) in self.space_drives.iter().enumerate() {
                            if ui.selectable_value(&mut selected, i, label).changed() {
                                changed = Some(i);
                            }
                        }
                    });
                    if let Some(i) = changed {
                        if i != self.space_drive {
                            self.space_drive = i;
                            load = Some(self.space_drives[i].1.clone());
                        }
                    }
                    if theme::icon_button(ui, glyphs::UP, "上一级", self.space_up.is_some()).clicked() {
                        do_up = true;
                    }
                    ui.add_space(4.0);
                    let w = (ui.available_width() - 48.0).max(80.0);
                    ui.allocate_ui_with_layout(vec2(w, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.add(Label::new(theme::regular(self.space_path.clone(), 13.5, MUTED)).truncate());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(ui, glyphs::REFRESH, "刷新", !self.space_path.is_empty()).clicked() {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(14.0);
                ui.add(Label::new(theme::strong(self.space_summary.clone(), 22.0, TEXT)));
                ui.add_space(4.0);
                if !self.space_summary_sub.is_empty() {
                    ui.add(Label::new(theme::regular(self.space_summary_sub.clone(), 13.0, MUTED)).wrap());
                }
                ui.add_space(16.0);
                let Some(listing) = self.space_listing.as_ref() else { return };
                let total = listing.total_size.max(1) as f32;
                ui.spacing_mut().item_spacing = vec2(16.0, 0.0);
                ui.columns(2, |cols| {
                    // folders
                    cols[0].spacing_mut().item_spacing = vec2(0.0, 0.0);
                    Frame::new()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(12))
                        .show(&mut cols[0], |ui| {
                            fill_width(ui);
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.add(Label::new(theme::strong("文件夹（点击进入）", 12.0, MUTED)));
                            });
                            ui.add_space(6.0);
                            for node in &listing.folders {
                                let share = node.size as f32 / total;
                                let resp = row_button(ui, |ui| folder_row(ui, node, share));
                                if resp.clicked() {
                                    load = Some(node.path.to_string_lossy().to_string());
                                }
                                resp.on_hover_text(node.path.to_string_lossy().to_string());
                            }
                            if listing.folders.is_empty() {
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.add(Label::new(theme::regular("这里没有子文件夹。", 13.0, MUTED)));
                                });
                            }
                            ui.add_space(6.0);
                        });
                    // files
                    cols[1].spacing_mut().item_spacing = vec2(0.0, 0.0);
                    Frame::new()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(12))
                        .show(&mut cols[1], |ui| {
                            fill_width(ui);
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.add(Label::new(theme::strong("最大的文件", 12.0, MUTED)));
                            });
                            ui.add_space(6.0);
                            for node in &listing.files {
                                Frame::new().inner_margin(Margin { left: 8, right: 8, top: 6, bottom: 6 }).show(ui, |ui| {
                                    fill_width(ui);
                                    file_row(ui, node);
                                });
                            }
                            if listing.files.is_empty() {
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.add(Label::new(theme::regular("这里没有文件。", 13.0, MUTED)));
                                });
                            }
                            ui.add_space(6.0);
                        });
                });
                ui.add_space(24.0);
            });
        });
        if let Some(path) = load {
            self.load_space(&path);
        } else if do_up {
            if let Some(up) = self.space_up.clone() {
                self.load_space(&up);
            }
        } else if do_refresh && !self.space_path.is_empty() {
            let path = self.space_path.clone();
            self.load_space(&path);
        }
    }

    // ------------------------------------------------------------ overlays

    fn overlays(&mut self, ctx: &egui::Context) {
        let mut cancel_clicked = false;
        if let Some(busy) = &self.busy {
            egui::Modal::new(egui::Id::new("busy-modal"))
                .backdrop_color(Color32::from_rgba_unmultiplied(0xF4, 0xF5, 0xF7, 0xF2))
                .frame(
                    Frame::new()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(28)),
                )
                .show(ctx, |ui| {
                    ui.set_width(440.0 - 56.0);
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.add(Label::new(theme::strong(busy.title.clone(), 18.0, TEXT)));
                    ui.add_space(7.0);
                    ui.add(Label::new(theme::regular(busy.text.clone(), 13.0, MUTED)).truncate());
                    ui.add_space(14.0);
                    let w = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 8.0), Sense::hover());
                    let painter = ui.painter();
                    let radius = CornerRadius::same(4);
                    painter.rect_filled(rect, radius, TRACK);
                    match busy.fraction {
                        Some(f) => {
                            let f = f.clamp(0.0, 1.0);
                            if f > 0.0 {
                                let mut fill = rect;
                                fill.set_width((f * w).max(8.0).min(w));
                                painter.rect_filled(fill, radius, ACCENT);
                            }
                        }
                        None => {
                            // indeterminate: a short segment sliding along the track
                            let t = (busy.started.elapsed().as_secs_f32() * 0.8).fract();
                            let seg = w * 0.3;
                            let x = rect.left() + t * (w - seg);
                            let fill = Rect::from_min_max(pos2(x, rect.top()), pos2(x + seg, rect.bottom()));
                            painter.rect_filled(fill, radius, ACCENT);
                        }
                    }
                    ui.add_space(18.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::ghost_button(ui, "取消", true).clicked() {
                            cancel_clicked = true;
                        }
                    });
                });
        }
        if cancel_clicked {
            if let Some(b) = &self.busy {
                b.cancel.store(true, Ordering::Relaxed);
            }
        }

        let mut confirm_action = 0u8;
        if let Some(confirm) = &self.confirm {
            egui::Modal::new(egui::Id::new("confirm-modal"))
                .backdrop_color(Color32::from_black_alpha(0x99))
                .frame(
                    Frame::new()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(26)),
                )
                .show(ctx, |ui| {
                    ui.set_width(500.0 - 52.0);
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::same(9), REVIEW_SOFT);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            '\u{E7BA}'.to_string(),
                            FontId::new(15.0, theme::icons()),
                            REVIEW,
                        );
                        ui.add(Label::new(theme::strong(confirm.title.clone(), 18.0, TEXT)));
                    });
                    ui.add_space(14.0);
                    ui.add(Label::new(theme::regular(confirm.body.clone(), 13.5, TEXT)).wrap());
                    ui.add_space(22.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if theme::primary_button(ui, &confirm.ok_label, true).clicked() {
                            confirm_action = 1;
                        }
                        if theme::ghost_button(ui, "再想想", true).clicked() {
                            confirm_action = 2;
                        }
                    });
                });
        }
        if confirm_action == 1 {
            if let Some(state) = self.confirm.take() {
                self.start_clean(state);
            }
        } else if confirm_action == 2 {
            self.confirm = None;
        }
    }

    // ------------------------------------------------------------ screenshots

    fn handle_screenshots(&mut self, ctx: &egui::Context) {
        let Some(shots) = &mut self.shots else { return };
        let Some(file) = shots.pending_file.clone() else { return };
        let mut got: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Screenshot { image, .. } = event {
                    got = Some(image.clone());
                }
            }
        });
        let Some(image) = got else {
            // Give up after a few seconds so the script never hangs on a missing screenshot.
            if shots.pending_since.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
                shots.pending_file = None;
                shots.pending_since = None;
                shots.shot_requested = false;
                shots.index += 1;
            }
            return;
        };
        save_png(&image, &file);
        shots.pending_file = None;
        shots.pending_since = None;
        shots.shot_requested = false;
        shots.index += 1;
    }

    fn tick_shots(&mut self, ctx: &egui::Context) {
        let Some(mut shots) = self.shots.take() else { return };
        let mut keep = true;
        if shots.pending_file.is_some() {
            ctx.request_repaint();
        } else if let Some(until) = shots.wait_until.filter(|u| Instant::now() < *u) {
            let _ = until;
            ctx.request_repaint_after(Duration::from_millis(20));
        } else {
            shots.wait_until = None;
            keep = self.run_shot_steps(ctx, &mut shots);
        }
        if keep {
            self.shots = Some(shots);
        }
    }

    fn run_shot_steps(&mut self, ctx: &egui::Context, shots: &mut ShotScript) -> bool {
        loop {
            let Some(step) = shots.steps.get(shots.index).cloned() else { return false };
            let busy = self.busy.is_some();
            let wait: Option<u64> = match step {
                ShotStep::Wait(ms) => {
                    shots.wait_until = Some(Instant::now() + Duration::from_millis(ms));
                    ctx.request_repaint_after(Duration::from_millis(ms.min(50)));
                    shots.index += 1;
                    return true;
                }
                ShotStep::Shot(name) => {
                    shots.pending_file = Some(shots.dir.join(name));
                    shots.pending_since = Some(Instant::now());
                    shots.shot_requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                    ctx.request_repaint_after(Duration::from_millis(30));
                    return true;
                }
                ShotStep::StartScan => {
                    self.start_scan();
                    None
                }
                ShotStep::WaitIdle(ms) => {
                    if busy { Some(ms) } else { None }
                }
                ShotStep::WaitResults(ms) => {
                    if self.view != View::Results || busy { Some(ms) } else { None }
                }
                ShotStep::ExpandFirst(n) => {
                    let mut left = n;
                    for c in self.categories.iter_mut() {
                        if left == 0 {
                            break;
                        }
                        if !c.model.items.is_empty() {
                            c.expanded = true;
                            left -= 1;
                        }
                    }
                    None
                }
                ShotStep::CollapseAll => {
                    for c in self.categories.iter_mut() {
                        c.expanded = false;
                    }
                    None
                }
                ShotStep::SelectAll(all) => {
                    for c in self.categories.iter_mut() {
                        c.selected = if all { true } else { c.model.selected_by_default };
                    }
                    self.note_override = None;
                    None
                }
                ShotStep::CleanClick => {
                    self.clean_clicked();
                    None
                }
                ShotStep::WaitConfirm(ms) => {
                    if self.confirm.is_none() { Some(ms) } else { None }
                }
                ShotStep::ConfirmCancel => {
                    self.confirm = None;
                    None
                }
                ShotStep::WaitNoConfirm(ms) => {
                    if self.confirm.is_some() || busy { Some(ms) } else { None }
                }
                ShotStep::ConfirmOk => {
                    if let Some(state) = self.confirm.take() {
                        self.start_clean(state);
                    }
                    None
                }
                ShotStep::WaitDone(ms) => {
                    if self.view != View::Done || busy { Some(ms) } else { None }
                }
                ShotStep::GoSpace => {
                    self.switch_nav(Nav::Space);
                    None
                }
                ShotStep::WaitSpace(ms) => {
                    if self.space_loading || self.space_listing.is_none() { Some(ms) } else { None }
                }
                ShotStep::EnterFirstFolder => {
                    if let Some(first) = self.space_listing.as_ref().and_then(|l| l.folders.iter().find(|f| f.size > 0).cloned()) {
                        self.load_space(&first.path.to_string_lossy().to_string());
                    }
                    None
                }
                ShotStep::Close => {
                    self.shots_close = true;
                    ctx.request_repaint();
                    return false;
                }
            };
            if let Some(ms) = wait {
                shots.wait_until = Some(Instant::now() + Duration::from_millis(ms));
                ctx.request_repaint_after(Duration::from_millis(25));
                return true;
            }
            shots.index += 1;
        }
    }
}

fn save_png(image: &egui::ColorImage, file: &std::path::Path) {
    let [w, h] = image.size;
    let mut bytes = Vec::with_capacity(w * h * 4);
    for p in &image.pixels {
        bytes.extend_from_slice(&p.to_array());
    }
    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
        let _ = buf.save(file);
    }
}

/// A transparent, full-width clickable row that shows a light hover background (space-map folders).
fn row_button<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::Response {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let full_w = ui.available_width();
    let inner = ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        ui.set_min_width(full_w);
        ui.set_max_width(full_w);
        Frame::new().inner_margin(Margin { left: 8, right: 8, top: 7, bottom: 7 }).show(ui, |ui| {
            fill_width(ui);
            add(ui)
        })
        .inner
    });
    let resp = inner.response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().set(bg_idx, egui::Shape::rect_filled(resp.rect, CornerRadius::same(8), theme::GHOST_HOVER));
    }
    resp
}

fn glyph_at(ui: &mut Ui, ch: char, color: Color32, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(26.0, 18.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 2.0, r.center().y), egui::Align2::LEFT_CENTER, ch.to_string(), FontId::new(size, theme::icons()), color);
}

fn folder_row(ui: &mut Ui, node: &SpaceNode, share: f32) {
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let full = ui.available_width();
    let bar_w = 64.0;
    let size_w = 96.0;
    let name_w = (full - 26.0 - 8.0 - size_w - 8.0 - bar_w).max(60.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        hblock(ui, 26.0, 20.0, Layout::left_to_right(Align::Center), |ui| {
            glyph_at(ui, glyphs::FOLDER, ACCENT, 14.0);
        });
        hblock(ui, name_w, 0.0, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add(Label::new(theme::strong(node.name.clone(), 13.5, TEXT)).truncate());
            if let Some(note) = node.note.as_deref().filter(|n| !n.is_empty()) {
                ui.add(Label::new(theme::regular(note, 11.0, MUTED)).truncate());
            }
        });
        ui.add_space(8.0);
        hblock(ui, size_w, 0.0, Layout::top_down(Align::Max), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add(Label::new(theme::strong(format::bytes(node.size), 13.0, TEXT)));
            if node.is_dir {
                ui.add(Label::new(theme::regular(format!("{} 个文件", format::count(node.file_count)), 11.0, MUTED)));
            }
        });
        ui.add_space(8.0);
        hblock(ui, bar_w, 0.0, Layout::left_to_right(Align::Center), |ui| {
            bar(ui, share, bar_w, 6.0);
        });
    });
}

fn file_row(ui: &mut Ui, node: &SpaceNode) {
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let full = ui.available_width();
    let size_w = 104.0;
    let name_w = (full - 26.0 - 10.0 - size_w).max(60.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        hblock(ui, 26.0, 20.0, Layout::left_to_right(Align::Center), |ui| {
            glyph_at(ui, glyphs::DOCUMENT, MUTED, 13.0);
        });
        hblock(ui, name_w, 20.0, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(theme::regular(node.name.clone(), 13.5, TEXT)).truncate());
        });
        ui.add_space(10.0);
        hblock(ui, size_w, 20.0, Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(theme::strong(format::bytes(node.size), 13.5, TEXT)));
        });
    });
}

impl eframe::App for DiskcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();
        self.poll_space();
        self.handle_screenshots(ctx);
        self.tick_shots(ctx);
        if self.shots_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.title_bar(ctx);

        let mut bar = (false, false);
        if self.nav == Nav::Clean && self.view == View::Results {
            bar = self.results_bar(ctx);
        }

        egui::CentralPanel::default().frame(Frame::new().fill(theme::BG)).show(ctx, |ui| match self.nav {
            Nav::Space => self.space_view(ui),
            Nav::Clean => match self.view {
                View::Home => self.home_view(ui),
                View::Results => self.results_view(ui),
                View::Done => self.done_view(ui),
            },
        });

        if bar.0 {
            self.start_scan();
        }
        if bar.1 {
            self.clean_clicked();
        }

        self.overlays(ctx);

        if self.busy.is_some() || self.shots.is_some() || self.space_loading {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }
}
