macro_rules! localized {
    ($language:expr, $($value:tt)*) => { $language.message(&format!($($value)*)) };
}

use crate::{
    splash::{self, Capture as SplashCapture, Splash},
    ui_motion::{ACCENT, Motion},
};
use chrono::Utc;
fn primary(ui: &mut egui::Ui, label: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label.into()).color(Color32::WHITE))
            .fill(ACCENT)
            .min_size(egui::vec2(180.0, 40.0)),
    )
}
use egui::{self, Color32, RichText};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use website_blocker::{
    i18n::{Language, Theme},
    model::{Group, Schedule, State, parse_patterns},
    setup::{self, Browser, Overview, UserRegistry},
    store::{Change, Store},
    updater::{self, Update},
};

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(match theme {
        Theme::Light => egui::Theme::Light,
        Theme::Dark => egui::Theme::Dark,
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match theme {
        Theme::Light => egui::SystemTheme::Light,
        Theme::Dark => egui::SystemTheme::Dark,
    }));
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = Color32::from_rgb(245, 246, 250);
    visuals.override_text_color = Some(Color32::from_rgb(32, 39, 53));
    visuals.faint_bg_color = Color32::from_rgb(237, 240, 247);
    // Fields sit a shade below the white cards they are placed on.
    visuals.extreme_bg_color = Color32::from_rgb(242, 244, 249);
    visuals.selection.bg_fill = Color32::from_rgb(214, 225, 255);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(235, 239, 247);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(235, 239, 247);
    visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(32, 39, 53);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(221, 229, 249);
    visuals.widgets.active.bg_fill = Color32::from_rgb(203, 216, 250);
    if theme == Theme::Dark {
        visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(19, 23, 32);
        visuals.window_fill = Color32::from_rgb(27, 33, 48);
        visuals.override_text_color = Some(Color32::from_rgb(232, 236, 244));
        visuals.faint_bg_color = Color32::from_rgb(36, 45, 64);
        visuals.extreme_bg_color = Color32::from_rgb(14, 18, 27);
        visuals.selection.bg_fill = Color32::from_rgb(52, 75, 130);
        visuals.selection.stroke.color = Color32::WHITE;
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(39, 49, 69);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(33, 43, 63);
        visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(232, 236, 244);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(49, 64, 94);
        visuals.widgets.active.bg_fill = Color32::from_rgb(61, 80, 120);
    }
    visuals.hyperlink_color = if theme == Theme::Dark {
        Color32::from_rgb(156, 181, 255)
    } else {
        ACCENT
    };
    visuals.selection.stroke.color = if theme == Theme::Dark {
        Color32::WHITE
    } else {
        Color32::from_rgb(32, 39, 53)
    };
    // Cards are raised a step above the window and outlined by a quiet border.
    let (border, raised) = if theme == Theme::Dark {
        (Color32::from_rgb(45, 55, 76), Color32::from_rgb(27, 33, 48))
    } else {
        (Color32::from_rgb(222, 227, 237), Color32::WHITE)
    };
    visuals.window_fill = raised;
    visuals.window_stroke.color = border;
    visuals.widgets.noninteractive.bg_stroke.color = border;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(8);
    }
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    ctx.set_visuals(visuals);
}

fn accent(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(156, 181, 255)
    } else {
        ACCENT
    }
}
fn error_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(255, 151, 137)
    } else {
        Color32::DARK_RED
    }
}
fn muted(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(171, 181, 199)
    } else {
        Color32::from_rgb(86, 97, 118)
    }
}
/// The colour of a blocked website: the struck-through address on the block page.
fn stop_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(240, 154, 134)
    } else {
        Color32::from_rgb(200, 87, 62)
    }
}

/// One section of a page on a raised, outlined card.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(egui::Stroke::new(1.0_f32, ui.visuals().window_stroke.color))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(18.0).strong());
}

/// The app's mark: white focus rings on an accent tile, as in its icon.
fn brand(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 7.0, ACCENT);
    let center = rect.center();
    painter.circle_stroke(center, 7.4, egui::Stroke::new(1.9_f32, Color32::WHITE));
    painter.circle_filled(center, 2.9, Color32::WHITE);
    ui.label(RichText::new("WebsiteBlocker").size(18.0).strong());
}

/// The page switcher: a pill track with the current page filled in the accent.
fn nav(ui: &mut egui::Ui, items: &[(&str, bool)]) -> Option<usize> {
    let track = if ui.visuals().dark_mode {
        Color32::from_rgb(31, 38, 54)
    } else {
        Color32::from_rgb(234, 238, 246)
    };
    let mut clicked = None;
    egui::Frame::new()
        .fill(track)
        .corner_radius(11)
        .inner_margin(4.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                for (index, (label, selected)) in items.iter().enumerate() {
                    let text = if *selected {
                        RichText::new(*label).color(Color32::WHITE).strong()
                    } else {
                        RichText::new(*label)
                    };
                    let button = egui::Button::new(text)
                        .fill(if *selected {
                            ACCENT
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(8)
                        .min_size(egui::vec2(0.0, 30.0));
                    if ui.add(button).clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

/// A small no-entry sign in the blocked-website colour.
fn stop_icon(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let color = stop_color(ui);
    let center = rect.center();
    let radius = size * 0.4;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, egui::Stroke::new(1.6_f32, color));
    let d = radius * std::f32::consts::FRAC_1_SQRT_2;
    painter.line_segment(
        [center + egui::vec2(-d, -d), center + egui::vec2(d, d)],
        egui::Stroke::new(1.6_f32, color),
    );
}

/// A blocked website with how often it has been stopped.
fn site_chip(ui: &mut egui::Ui, site: &str, count: u64) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_rgb(33, 41, 58)
    } else {
        Color32::from_rgb(241, 244, 250)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, ui.visuals().window_stroke.color))
        .corner_radius(99)
        .inner_margin(egui::Margin {
            left: 9,
            right: 12,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal(|ui| {
                stop_icon(ui, 15.0);
                ui.label(site);
                if count > 0 {
                    ui.label(RichText::new(count.to_string()).small().color(accent(ui)));
                }
            });
        });
}

/// The session clock: the time left inside a ring that sweeps away each minute.
fn session_clock(ui: &mut egui::Ui, remaining: i64) {
    let size = 128.0;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let radius = size / 2.0 - 6.0;
    let accent = accent(ui);
    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(6.0_f32, ui.visuals().window_stroke.color),
    );
    let seconds = remaining.rem_euclid(60);
    let share = if seconds == 0 {
        1.0
    } else {
        seconds as f32 / 60.0
    };
    let points: Vec<egui::Pos2> = (0..=72)
        .map(|i| {
            let angle =
                -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * share * i as f32 / 72.0;
            center + egui::Vec2::angled(angle) * radius
        })
        .collect();
    let end = *points.last().unwrap();
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(6.0_f32, accent),
    ));
    painter.circle_filled(end, 5.0, accent);
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        format!("{:02}:{:02}", remaining / 60, seconds),
        egui::FontId::proportional(30.0),
        ui.visuals().text_color(),
    );
}

enum StateJob {
    Load,
    Apply(Change),
    SetupScan(bool),
    PrepareBrowser(Browser),
    OpenBrowser(Browser),
    CompanionFolder,
}
enum UpdateJob {
    Check,
    Install(Box<Update>),
}
enum Event {
    ExternalState(State),
    Activity(website_blocker::activity::Activity),
    State(Result<State, String>, bool),
    InstallResult(String),
    Update(Result<Option<Update>, String>),
    Progress(u64, Option<u64>),
    Install(Result<(), String>),
    Setup(Overview),
    SetupError(String),
    Prepared(Result<Overview, String>),
    BrowserOpened(Result<(), String>),
    CompanionFolder(Result<String, String>),
}

#[derive(Debug, PartialEq)]
enum Tab {
    Focus,
    Rules,
    Settings,
    Browser,
}

#[derive(Clone)]
struct ScheduleDraft {
    days: [bool; 7],
    start: String,
    end: String,
    timezone: String,
}
impl Default for ScheduleDraft {
    fn default() -> Self {
        Self {
            days: [true, true, true, true, true, false, false],
            start: "09:00".into(),
            end: "17:00".into(),
            timezone: "Europe/Minsk".into(),
        }
    }
}
impl ScheduleDraft {
    fn from_schedule(s: &Schedule) -> Self {
        Self {
            days: std::array::from_fn(|d| s.days.contains(&(d as u8))),
            start: time_text(s.start_minute),
            end: time_text(s.end_minute),
            timezone: s.timezone.clone(),
        }
    }
    fn parse(&self) -> Result<Schedule, String> {
        let value = Schedule {
            days: self
                .days
                .iter()
                .enumerate()
                .filter_map(|(day, enabled)| enabled.then_some(day as u8))
                .collect(),
            start_minute: parse_time(&self.start)?,
            end_minute: parse_time(&self.end)?,
            timezone: self.timezone.trim().into(),
        };
        value.validate()?;
        Ok(value)
    }
}
fn time_text(value: u16) -> String {
    format!("{:02}:{:02}", value / 60, value % 60)
}
fn parse_time(value: &str) -> Result<u16, String> {
    let (h, m) = value.trim().split_once(':').ok_or("Use HH:MM for times.")?;
    let h = h.parse::<u16>().map_err(|_| "Invalid hour.")?;
    let m = m.parse::<u16>().map_err(|_| "Invalid minute.")?;
    if h > 23 || m > 59 {
        return Err("Use a 24-hour time between 00:00 and 23:59.".into());
    }
    Ok(h * 60 + m)
}

pub struct App {
    store_dir: PathBuf,
    jobs: SyncSender<StateJob>,
    updates: SyncSender<UpdateJob>,
    events: Receiver<Event>,
    state: State,
    applied_theme: Theme,
    startup_pending: bool,
    splash: Option<Splash>,
    capture_splash: Option<SplashCapture>,
    capturing: bool,
    ready: bool,
    busy: bool,
    update_busy: bool,
    startup_checked: bool,
    tab: Tab,
    message: String,
    update_message: String,
    install_result: String,
    available: Option<Update>,
    progress: Option<(u64, Option<u64>)>,
    selected: u32,
    name: String,
    enabled: bool,
    patterns: String,
    allowlist: String,
    schedules: Vec<ScheduleDraft>,
    minutes: u32,
    custom_duration: bool,
    locked: bool,
    phrase: String,
    next_connection: Instant,
    setup: Overview,
    setup_loaded: bool,
    setup_working: bool,
    setup_browser: Browser,
    setup_message: String,
    setup_wait_until: Option<Instant>,
    companion_folder: Option<String>,
    pub close_requested: bool,
    pub diagnostic: bool,
    motion: Motion,
    editor_revision: u64,
    activity: website_blocker::activity::Activity,
}

impl App {
    pub fn with_context(
        ui_context: &egui::Context,
        store: Store,
        wake: impl Fn() + Clone + Send + 'static,
    ) -> Self {
        apply_theme(ui_context, Theme::default());
        ui_context.all_styles_mut(|style| {
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
            style
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(25.0));
            style.spacing.item_spacing = egui::vec2(12.0, 8.0);
            style.spacing.button_padding = egui::vec2(14.0, 8.0);
            style.spacing.interact_size.y = 34.0;
            style.animation_time = 0.0;
        });
        let (event_tx, events) = mpsc::sync_channel(32);
        let (jobs, state_rx) = mpsc::sync_channel(8);
        let (updates, update_rx) = mpsc::sync_channel(2);
        let capture = std::env::var("WEBSITEBLOCKER_CAPTURE").ok();
        let capture_screen = capture
            .as_deref()
            .and_then(|value| value.split_once('|'))
            .map(|(screen, _)| screen);
        let capture_splash = capture_screen.and_then(SplashCapture::from_screen);
        let state_wake = wake.clone();
        let state_store = store.clone();
        let state_events = event_tx.clone();
        std::thread::spawn(move || {
            let mut last_setup: Option<Result<Overview, String>> = None;
            let mut last_revision = None;
            let mut last_activity = website_blocker::activity::Activity::default();
            while let Ok(job) = state_rx.recv() {
                let event = match job {
                    StateJob::Load => {
                        if let Ok(bytes) = website_blocker::store::read_limited(
                            &state_store.dir.join("updates/install-result.txt"),
                            8192,
                        ) {
                            let _ = state_events
                                .send(Event::InstallResult(String::from_utf8_lossy(&bytes).into()));
                        }
                        let result = state_store.load();
                        if let Ok(state) = &result {
                            last_revision = Some(state.revision);
                        }
                        Event::State(result, true)
                    }
                    StateJob::Apply(change) => {
                        let reload_editor = matches!(&change, Change::Rules { .. });
                        let result = state_store.apply(change, Utc::now().timestamp());
                        if let Ok(state) = &result {
                            last_revision = Some(state.revision);
                        }
                        Event::State(result, reload_editor)
                    }
                    StateJob::SetupScan(force) => {
                        let activity = website_blocker::activity::summary(&state_store);
                        if activity != last_activity {
                            last_activity = activity.clone();
                            let _ = state_events.send(Event::Activity(activity));
                            state_wake();
                        }
                        if let Ok(state) = state_store.load()
                            && last_revision != Some(state.revision)
                        {
                            last_revision = Some(state.revision);
                            let _ = state_events.send(Event::ExternalState(state));
                            state_wake();
                        }
                        let result =
                            setup::inspect(&state_store, &UserRegistry, Utc::now().timestamp());
                        if !force && last_setup.as_ref() == Some(&result) {
                            continue;
                        }
                        last_setup = Some(result.clone());
                        match result {
                            Ok(overview) => Event::Setup(overview),
                            Err(error) => Event::SetupError(error),
                        }
                    }
                    StateJob::PrepareBrowser(browser) => {
                        let result = std::env::current_exe()
                            .map_err(|e| e.to_string())
                            .and_then(|exe| {
                                setup::prepare(&state_store, browser, &exe, &UserRegistry)
                            })
                            .and_then(|_| {
                                setup::inspect(&state_store, &UserRegistry, Utc::now().timestamp())
                            });
                        Event::Prepared(result)
                    }
                    StateJob::OpenBrowser(browser) => {
                        Event::BrowserOpened(setup::open_extensions(browser))
                    }
                    StateJob::CompanionFolder => {
                        Event::CompanionFolder(setup::companion_folder_text(&state_store))
                    }
                };
                if state_events.send(event).is_err() {
                    break;
                }
                state_wake();
            }
        });
        std::thread::spawn(move || {
            while let Ok(job) = update_rx.recv() {
                let event = match job {
                    UpdateJob::Check => Event::Update(updater::check()),
                    UpdateJob::Install(update) => {
                        let result = updater::download(&update, |done, total| {
                            let _ = event_tx.try_send(Event::Progress(done, total));
                            wake();
                        })
                        .and_then(updater::prepare_install);
                        Event::Install(result)
                    }
                };
                if event_tx.send(event).is_err() {
                    break;
                }
                wake();
            }
        });
        let mut app = Self {
            store_dir: store.dir,
            jobs,
            updates,
            events,
            state: State::default(),
            applied_theme: Theme::default(),
            startup_pending: true,
            splash: None,
            capture_splash,
            capturing: capture.is_some(),
            ready: false,
            busy: false,
            update_busy: false,
            startup_checked: false,
            tab: match capture_screen {
                Some("settings") => Tab::Settings,
                Some("rules") => Tab::Rules,
                Some("browser") => Tab::Browser,
                _ => Tab::Focus,
            },
            message: "Loading local settings…".into(),
            update_message: String::new(),
            install_result: String::new(),
            available: None,
            progress: None,
            selected: 1,
            name: String::new(),
            enabled: true,
            patterns: String::new(),
            allowlist: String::new(),
            schedules: vec![],
            minutes: 25,
            custom_duration: false,
            locked: false,
            phrase: String::new(),
            next_connection: Instant::now(),
            setup: Overview::default(),
            setup_loaded: false,
            setup_working: false,
            setup_browser: Browser::Chrome,
            setup_message: String::new(),
            setup_wait_until: None,
            companion_folder: None,
            motion: Motion::default(),
            editor_revision: 0,
            activity: website_blocker::activity::Activity::default(),
            close_requested: false,
            diagnostic: capture.is_some()
                || std::env::var_os("WEBSITEBLOCKER_RECORD_LAUNCH").is_some()
                || std::env::var_os("WEBSITEBLOCKER_DIAGNOSTICS").is_some(),
        };
        app.submit(StateJob::Load);
        app
    }

    fn submit(&mut self, job: StateJob) {
        match self.jobs.try_send(job) {
            Ok(()) => self.busy = true,
            Err(_) => {
                self.message = "The settings worker is busy or unavailable. Retry shortly.".into()
            }
        }
    }
    fn update_job(&mut self, job: UpdateJob) {
        match self.updates.try_send(job) {
            Ok(()) => {
                self.update_busy = true;
                self.update_message = "Working in the background…".into();
            }
            Err(_) => self.update_message = "The update worker is busy or unavailable.".into(),
        }
    }
    fn load_editor(&mut self) {
        self.editor_revision = self.state.revision;
        if let Some(g) = self.state.groups.iter().find(|g| g.id == self.selected) {
            self.name = g.name.clone();
            self.enabled = g.enabled;
            self.patterns = g
                .patterns
                .iter()
                .map(|p| p.text())
                .collect::<Vec<_>>()
                .join("\n");
            self.schedules = g
                .schedules
                .iter()
                .map(ScheduleDraft::from_schedule)
                .collect();
        }
        self.allowlist = self
            .state
            .allowlist
            .iter()
            .map(|p| p.text())
            .collect::<Vec<_>>()
            .join("\n");
    }
    pub fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Activity(activity) => {
                    self.activity = activity;
                }
                Event::ExternalState(state) => {
                    if state.revision != self.state.revision && !self.busy {
                        let clean = self.editor_clean();
                        if self.applied_theme != state.theme {
                            apply_theme(ctx, state.theme);
                            self.applied_theme = state.theme;
                        }
                        self.state = state;
                        if clean {
                            self.load_editor();
                        }
                        self.message = if clean {
                            "Changes from your browser are synced."
                        } else {
                            "Browser settings changed. Reload before saving your draft."
                        }
                        .into();
                    }
                }
                Event::State(result, mut reload_editor) => {
                    let initial_load = std::mem::take(&mut self.startup_pending);
                    self.busy = false;
                    match result {
                        Ok(state) => {
                            if initial_load
                                && state.show_splash_on_launch
                                && (!self.capturing || self.capture_splash.is_some())
                            {
                                let animate =
                                    self.capture_splash.map_or(self.motion.enabled(), |phase| {
                                        phase != SplashCapture::Reduced
                                    });
                                self.splash = Some(Splash::new(animate, state.theme));
                            }
                            let clean = self.editor_clean();
                            let compatible_draft = self.editor_revision == self.state.revision;
                            if state.revision != self.state.revision {
                                self.setup.chrome.up_to_date = false;
                                self.setup.edge.up_to_date = false;
                                self.next_connection = Instant::now();
                            }
                            if self.applied_theme != state.theme {
                                apply_theme(ctx, state.theme);
                                self.applied_theme = state.theme;
                            }
                            self.state = state;
                            if clean || (!reload_editor && compatible_draft) {
                                self.editor_revision = self.state.revision;
                            }
                            self.ready = true;
                            self.message = "Saved on this computer.".into();
                            if !self.state.groups.iter().any(|g| g.id == self.selected) {
                                self.selected = self.state.groups.first().map_or(0, |g| g.id);
                                reload_editor = true;
                            }
                            if reload_editor {
                                self.load_editor();
                            }
                            if !self.startup_checked {
                                self.startup_checked = true;
                                if self.state.startup_updates && !self.diagnostic {
                                    self.update_job(UpdateJob::Check);
                                }
                            }
                        }
                        Err(e) => self.message = e,
                    }
                }
                Event::Setup(overview) => {
                    if !self.setup_loaded && !overview.chrome.available && overview.edge.available {
                        self.setup_browser = Browser::Edge;
                    }
                    self.setup_loaded = true;
                    self.setup = overview;
                    if self.setup.get(self.setup_browser).connected {
                        self.setup_wait_until = None;
                    }
                }
                Event::SetupError(error) => {
                    self.setup_loaded = true;
                    self.setup_message = error;
                }
                Event::CompanionFolder(result) => {
                    self.setup_working = false;
                    match result {
                        Ok(path) => {
                            ctx.copy_text(path.clone());
                            self.companion_folder = Some(path);
                            self.setup_message = "Folder path sent to the clipboard. In Load unpacked, paste it into the address bar (Ctrl+L), press Enter, then choose Select folder.".into();
                        }
                        Err(error) => self.setup_message = error,
                    }
                }
                Event::Prepared(result) => {
                    self.setup_working = false;
                    match result {
                        Ok(overview) => {
                            self.setup = overview;
                            self.setup_loaded = true;
                            self.setup_message = "Desktop connection prepared. Add the companion in your browser below.".into();
                            self.setup_wait_until = Some(Instant::now() + Duration::from_secs(120));
                        }
                        Err(error) => self.setup_message = error,
                    }
                }
                Event::BrowserOpened(result) => {
                    self.setup_working = false;
                    match result {
                        Ok(()) => {
                            self.setup_message = "Complete the browser step, then return here. Connection is checked automatically.".into();
                            self.setup_wait_until = Some(Instant::now() + Duration::from_secs(120));
                        }
                        Err(error) => self.setup_message = error,
                    }
                }
                Event::InstallResult(result) => self.install_result = result,
                Event::Update(result) => {
                    self.update_busy = false;
                    match result {
                        Ok(Some(update)) => {
                            self.update_message =
                                format!("Version {} is available.", update.version);
                            self.available = Some(update);
                        }
                        Ok(None) => {
                            self.available = None;
                            self.update_message = "You are up to date.".into();
                        }
                        Err(e) => self.update_message = e,
                    }
                }
                Event::Progress(done, total) => self.progress = Some((done, total)),
                Event::Install(result) => {
                    self.update_busy = false;
                    self.progress = None;
                    match result {
                        Ok(()) => self.close_requested = true,
                        Err(e) => self.update_message = format!("Update was not installed: {e}"),
                    }
                }
            }
        }
    }

    fn focus(&mut self, ui: &mut egui::Ui) {
        let l = self.state.language;
        let now = Utc::now().timestamp();
        let session = self.state.focus.clone().filter(|f| f.end > now);
        let active = session.is_some();
        if active && self.setup_loaded && !self.setup.connected() {
            ui.horizontal_wrapped(|ui| {
                ui.label(l.t("Your current browser rules have not been confirmed yet."));
                if ui.button(l.t("Connect browser")).clicked() {
                    self.tab = Tab::Browser;
                }
            });
            ui.add_space(6.0);
        }
        card(ui, |ui| {
            if let Some(focus) = &session {
                ui.label(
                    RichText::new(l.t("FOCUS IN PROGRESS"))
                        .size(12.0)
                        .strong()
                        .color(accent(ui)),
                );
                ui.add_space(4.0);
                let name = self
                    .state
                    .groups
                    .iter()
                    .find(|g| g.id == focus.group_id)
                    .map_or(l.t("Website list"), |g| &g.name);
                ui.horizontal(|ui| {
                    session_clock(ui, focus.end - now);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.add_space(30.0);
                        ui.label(RichText::new(l.t("Your focus session")).size(24.0).strong());
                        ui.label(
                            RichText::new(format!(
                                "{name} · {}",
                                if focus.locked {
                                    l.t("Locked until the timer ends")
                                } else {
                                    l.t("Flexible session")
                                }
                            ))
                            .color(muted(ui)),
                        );
                    });
                });
            } else {
                ui.label(RichText::new(l.t("Ready to focus?")).size(26.0).strong());
                ui.add_space(8.0);
                let previous = self.selected;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.label(l.t("Website list"));
                        egui::ComboBox::from_id_salt("focus-list")
                            .width(260.0)
                            .selected_text(
                                self.state
                                    .groups
                                    .iter()
                                    .find(|g| g.id == self.selected)
                                    .map_or(l.t("Choose a list"), |g| &g.name),
                            )
                            .show_ui(ui, |ui| {
                                for group in self.state.groups.iter().filter(|g| g.enabled) {
                                    ui.selectable_value(&mut self.selected, group.id, &group.name);
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label(l.t("Duration"));
                        egui::ComboBox::from_id_salt("duration")
                            .width(160.0)
                            .selected_text(if self.custom_duration {
                                l.t("Custom duration").to_string()
                            } else {
                                localized!(l, "{} minutes", self.minutes)
                            })
                            .show_ui(ui, |ui| {
                                for minutes in [25, 50, 90] {
                                    if ui
                                        .selectable_label(
                                            !self.custom_duration && self.minutes == minutes,
                                            localized!(l, "{minutes} minutes"),
                                        )
                                        .clicked()
                                    {
                                        self.minutes = minutes;
                                        self.custom_duration = false;
                                    }
                                }
                                ui.selectable_value(
                                    &mut self.custom_duration,
                                    true,
                                    l.t("Custom duration"),
                                );
                            });
                        if self.custom_duration {
                            ui.add(
                                egui::DragValue::new(&mut self.minutes)
                                    .range(1..=240)
                                    .suffix(l.t(" min")),
                            );
                        }
                    });
                });
                if previous != self.selected {
                    self.load_editor();
                }
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.locked,
                    l.t("Lock session: no early stop or breaks"),
                );
                ui.add_space(4.0);
                if self.setup.connected() {
                    if primary(ui, localized!(l, "Start {}-minute focus", self.minutes)).clicked() {
                        self.submit(StateJob::Apply(Change::Start {
                            group_id: self.selected,
                            minutes: self.minutes,
                            locked: self.locked,
                        }));
                    }
                } else if primary(ui, l.t("Connect browser to start")).clicked() {
                    self.tab = Tab::Browser;
                    self.next_connection = Instant::now();
                }
            }
        });
        if self.state.pause_until > now {
            ui.add_space(12.0);
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(localized!(
                        l,
                        "Blocking paused · {} seconds remaining",
                        self.state.pause_until - now
                    ));
                    if ui.button(l.t("Resume blocking")).clicked() {
                        self.submit(StateJob::Apply(Change::Resume));
                    }
                });
            });
        }
        ui.add_space(12.0);
        self.blocked_overview(ui, session.as_ref().map_or(self.selected, |f| f.group_id));
        ui.add_space(12.0);
        card(ui, |ui| {
            egui::CollapsingHeader::new(l.t("Take a break or end a session")).default_open(active).show(ui, |ui| {
                if self.state.locked(now) { ui.label(l.t("This session is locked. Blocking ends when its timer runs out.")); return; }
                ui.small(l.t("Type TAKE A BREAK for a five-minute pause, or END FOCUS to stop a flexible session."));
                ui.add(egui::TextEdit::singleline(&mut self.phrase).margin(egui::Margin::symmetric(8, 8)).desired_width(300.0).hint_text(l.t("Confirmation phrase")));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(l.t("Take 5-minute break")).clicked() { self.submit(StateJob::Apply(Change::Break(self.phrase.clone()))); self.phrase.clear(); }
                    if ui.add_enabled(active, egui::Button::new(l.t("End session"))).clicked() { self.submit(StateJob::Apply(Change::Stop(self.phrase.clone()))); self.phrase.clear(); }
                });
                ui.small(l.t("One break per 30 minutes. Scheduled blocks continue after a focus session ends."));
            });
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(l.t("Schedules keep running when this window is closed."))
                .small()
                .color(muted(ui)),
        );
    }

    /// The websites a list keeps out during focus, with how often each has been stopped.
    fn blocked_overview(&self, ui: &mut egui::Ui, group_id: u32) {
        let l = self.state.language;
        let patterns = self
            .state
            .groups
            .iter()
            .find(|g| g.id == group_id)
            .map(|g| g.patterns.as_slice())
            .unwrap_or_default();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, l.t("Blocked during focus"));
                if self.activity.total > 0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(localized!(
                                l,
                                "{} distractions stopped",
                                self.activity.total
                            ))
                            .strong()
                            .color(accent(ui)),
                        );
                    });
                }
            });
            ui.add_space(4.0);
            if patterns.is_empty() {
                ui.label(
                    RichText::new(l.t("Add websites to this list in Websites.")).color(muted(ui)),
                );
                return;
            }
            const SHOWN: usize = 16;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for pattern in patterns.iter().take(SHOWN) {
                    let count = self
                        .activity
                        .sites
                        .get(&pattern.domain)
                        .copied()
                        .unwrap_or(0);
                    site_chip(ui, &pattern.text(), count);
                }
                if patterns.len() > SHOWN {
                    ui.label(
                        RichText::new(format!("+{}", patterns.len() - SHOWN)).color(muted(ui)),
                    );
                }
            });
        });
    }

    fn save_rules(&mut self, delete: bool) -> Result<(), String> {
        let mut groups = self.state.groups.clone();
        groups.retain(|g| g.id != self.selected);
        if !delete {
            groups.push(Group {
                id: self.selected,
                name: self.name.trim().into(),
                enabled: self.enabled,
                patterns: parse_patterns(&self.patterns)?,
                schedules: self
                    .schedules
                    .iter()
                    .map(ScheduleDraft::parse)
                    .collect::<Result<_, _>>()?,
            });
        }
        groups.sort_by_key(|g| g.id);
        let allowlist = parse_patterns(&self.allowlist)?;
        let mut candidate = self.state.clone();
        candidate.groups = groups.clone();
        candidate.allowlist = allowlist.clone();
        // Expired sessions no longer retain deleted rule sets.
        if candidate
            .focus
            .as_ref()
            .is_some_and(|f| f.end <= Utc::now().timestamp())
        {
            candidate.focus = None;
        }
        candidate.validate()?;
        self.submit(StateJob::Apply(Change::Rules {
            revision: self.editor_revision,
            groups,
            allowlist,
        }));
        Ok(())
    }

    fn rules(&mut self, ui: &mut egui::Ui) {
        let l = self.state.language;
        ui.heading(l.t("Websites"));
        if self.editor_revision != self.state.revision {
            ui.label(l.t("Browser settings changed. Reload before saving your draft."));
            if ui.button(l.t("Reload website rules")).clicked() {
                self.load_editor();
            }
        }
        if self.state.locked(Utc::now().timestamp()) {
            ui.colored_label(
                error_color(ui),
                l.t("Editing is locked until your focus timer ends."),
            );
        }
        ui.add_space(4.0);
        ui.add_enabled_ui(!self.state.locked(Utc::now().timestamp()), |ui| {
            card(ui, |ui| {
            let previous = self.selected;
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("rule-list").width(230.0)
                    .selected_text(self.state.groups.iter().find(|g| g.id == self.selected).map_or(l.t("New website list"), |g| &g.name))
                    .show_ui(ui, |ui| { for g in &self.state.groups { ui.selectable_value(&mut self.selected, g.id, &g.name); } });
                if ui.add_enabled(self.state.groups.len() < 20, egui::Button::new(l.t("New list"))).clicked() {
                    self.selected = self.state.groups.iter().map(|g| g.id).max().unwrap_or(0).saturating_add(1);
                    self.name = l.t("New focus list").into(); self.enabled = true; self.patterns.clear(); self.schedules.clear();
                } else if previous != self.selected { self.load_editor(); }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| { ui.label(l.t("Name")); ui.add(egui::TextEdit::singleline(&mut self.name).margin(egui::Margin::symmetric(8, 8)).desired_width(270.0)); ui.checkbox(&mut self.enabled, l.t("Enabled")); });
            });
            ui.add_space(12.0);
            card(ui, |ui| {
            section(ui, l.t("Websites to block"));
            ui.add(egui::TextEdit::multiline(&mut self.patterns).desired_rows(5).margin(egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY).hint_text("example.com\nvideo.example.com/shorts"));
            egui::CollapsingHeader::new(l.t("Website matching help")).show(ui, |ui| {
                ui.small(l.t("One website per line. example.com includes subdomains; =example.com is an exact host. /path is a case-sensitive prefix. Use domains without https://."));
            });
            });
            ui.add_space(12.0);
            card(ui, |ui| {
            egui::CollapsingHeader::new(localized!(l, "Weekly schedules ({})", self.schedules.len())).default_open(!self.schedules.is_empty()).show(ui, |ui| {
                let mut remove = None;
                for (index, schedule) in self.schedules.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (day, label) in [l.t("Mon"), l.t("Tue"), l.t("Wed"), l.t("Thu"), l.t("Fri"), l.t("Sat"), l.t("Sun")].iter().enumerate() { ui.toggle_value(&mut schedule.days[day], l.t(label)); }
                            if ui.small_button(l.t("Remove")).clicked() { remove = Some(index); }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut schedule.start).margin(egui::Margin::symmetric(8, 8)).desired_width(65.0)); ui.label(l.t("to"));
                            ui.add(egui::TextEdit::singleline(&mut schedule.end).margin(egui::Margin::symmetric(8, 8)).desired_width(65.0)); ui.label(l.t("in"));
                            ui.add(egui::TextEdit::singleline(&mut schedule.timezone).margin(egui::Margin::symmetric(8, 8)).desired_width(180.0));
                        });
                    });
                }
                if let Some(index) = remove { self.schedules.remove(index); }
                if ui.add_enabled(self.schedules.len() < 14, egui::Button::new(l.t("Add schedule"))).clicked() { self.schedules.push(ScheduleDraft::default()); }
                ui.small(l.t("Use a named timezone, e.g. Europe/Minsk. Overnight ranges belong to their start day."));
            });
            });
            ui.add_space(12.0);
            card(ui, |ui| {
            egui::CollapsingHeader::new(l.t("Always allowed websites")).default_open(!self.allowlist.is_empty()).show(ui, |ui| {
                ui.small(l.t("Exceptions take priority over every active list."));
                ui.add(egui::TextEdit::multiline(&mut self.allowlist).desired_rows(2).margin(egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY).hint_text("help.example.com"));
            });
            });
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                if primary(ui, l.t("Save changes")).clicked() && let Err(error) = self.save_rules(false) { self.message = error; }
                if ui.button(l.t("Discard edits")).clicked() { self.submit(StateJob::Load); }
                ui.add_space(16.0);
                if ui.button(RichText::new(l.t("Delete list")).color(error_color(ui))).clicked() && let Err(error) = self.save_rules(true) { self.message = error; }
            });
        });
    }

    fn setup_job(&mut self, job: StateJob) {
        if self.jobs.try_send(job).is_ok() {
            self.setup_working = true;
        } else {
            self.setup_message = "The connection worker is busy. Try again shortly.".into();
        }
    }
    fn connection_card(&mut self, ui: &mut egui::Ui) {
        let l = self.state.language;
        section(ui, l.t("Browser connection"));
        let label = if self.setup.chrome.connected && self.setup.edge.connected {
            l.t("Chrome and Edge are connected")
        } else if self.setup.chrome.connected {
            l.t("Chrome is connected")
        } else if self.setup.edge.connected {
            l.t("Edge is connected")
        } else if self.setup_loaded {
            l.t("No browser connected yet")
        } else {
            l.t("Checking browser connection…")
        };
        ui.label(label);
        if primary(
            ui,
            if self.setup.connected() {
                l.t("Manage connection")
            } else {
                l.t("Connect browser")
            },
        )
        .clicked()
        {
            self.tab = Tab::Browser;
            self.next_connection = Instant::now();
        }
    }
    fn browser_setup(&mut self, ui: &mut egui::Ui) {
        let l = self.state.language;
        if ui.small_button(l.t("Back to Settings")).clicked() {
            self.tab = Tab::Settings;
        }
        ui.heading(l.t("Connect your browser"));
        ui.horizontal(|ui| {
            for browser in [Browser::Chrome, Browser::Edge] {
                if ui
                    .selectable_value(&mut self.setup_browser, browser, browser.label())
                    .clicked()
                {
                    self.setup_message.clear();
                    self.next_connection = Instant::now();
                }
            }
        });
        let browser = self.setup_browser;
        let status = self.setup.get(browser).clone();
        if status.connected {
            ui.add_space(12.0);
            ui.colored_label(
                accent(ui),
                if status.up_to_date {
                    localized!(
                        l,
                        "{} is connected. Your current website rules have been applied.",
                        browser.label()
                    )
                } else {
                    localized!(
                        l,
                        "{} is connected. Your recent changes are syncing.",
                        browser.label()
                    )
                },
            );
            ui.small(l.t("You can close this window. The browser keeps your schedules running."));
            if primary(ui, l.t("Go to Focus")).clicked() {
                self.tab = Tab::Focus;
            }
            if !self.setup_message.is_empty() {
                ui.label(l.message(&self.setup_message));
            }
            egui::CollapsingHeader::new(l.t("Repair or move the app")).show(ui, |ui| {
                if ui
                    .add_enabled(
                        !self.setup_working,
                        egui::Button::new(l.t("Prepare connection again")),
                    )
                    .clicked()
                {
                    self.setup_job(StateJob::PrepareBrowser(browser));
                }
            });
            return;
        }
        if !status.available {
            ui.label(localized!(
                l,
                "{} was not found. Install it, then choose Check connection.",
                browser.label()
            ));
        }
        ui.add_space(8.0);
        ui.label(RichText::new(l.t("1. Prepare the desktop connection")).strong());
        if status.prepared {
            ui.colored_label(
                accent(ui),
                l.t("Ready. The companion files and browser connection are prepared."),
            );
            if ui
                .add_enabled(
                    !self.setup_working,
                    egui::Button::new(l.t("Update connection files")),
                )
                .clicked()
            {
                self.setup_job(StateJob::PrepareBrowser(browser));
            }
        } else {
            ui.small(l.t("WebsiteBlocker prepares the included companion automatically."));
            if ui
                .add_enabled(
                    status.available && !self.setup_working,
                    egui::Button::new(
                        RichText::new(localized!(l, "Connect {}", browser.label()))
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT),
                )
                .clicked()
            {
                self.setup_job(StateJob::PrepareBrowser(browser));
                self.next_connection = Instant::now();
            }
        }
        if !status.prepared {
            ui.add_space(8.0);
            ui.small(l.t("Next: add the companion in your browser, then confirm the connection."));
            if !status.error.is_empty() {
                ui.colored_label(error_color(ui), l.message(&status.error));
            }
            if !self.setup_message.is_empty() {
                ui.label(l.message(&self.setup_message));
            }
            if self.setup_working {
                ui.label(l.t("Preparing connection…"));
            }
            return;
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(localized!(l, "2. Add the companion in {}", browser.label())).strong(),
        );
        ui.small(l.t("Local preview: the companion is not in browser stores yet. This browser step is required once."));
        ui.add_enabled_ui(status.prepared && !self.setup_working, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(localized!(l, "Open {} extensions", browser.label()))
                    .clicked()
                {
                    self.setup_job(StateJob::OpenBrowser(browser));
                }
                if ui.button(l.t("Copy companion folder")).clicked() {
                    self.setup_job(StateJob::CompanionFolder);
                }
            });
        });
        ui.label(l.t("In the browser: turn on Developer mode, choose Load unpacked, then select the copied companion folder. Already added? Choose Reload on its card."));
        if let Some(path) = &self.companion_folder {
            ui.add(egui::TextEdit::singleline(&mut path.as_str()).desired_width(f32::INFINITY));
        }
        egui::CollapsingHeader::new(l.t("Added an older preview before?")).show(ui, |ui| {
            ui.small(l.t("Disable or remove the earlier WebsiteBlocker copy in the browser before adding this companion. Keep only one enabled copy in each profile."));
        });
        ui.add_space(8.0);
        ui.label(RichText::new(l.t("3. Verify the connection")).strong());
        ui.small(l.t("The companion connects automatically after it is added. This page confirms when your rules are actually applied."));
        if !status.error.is_empty() {
            ui.colored_label(error_color(ui), l.message(&status.error));
        }
        if self.setup_working {
            ui.label(l.t("Preparing connection…"));
        }
        if !self.setup_message.is_empty() {
            ui.label(l.message(&self.setup_message));
        }
        if ui
            .add_enabled(
                !self.setup_working,
                egui::Button::new(l.t("Check connection")),
            )
            .clicked()
        {
            let _ = self.jobs.try_send(StateJob::SetupScan(true));
            self.setup_wait_until = Some(Instant::now() + Duration::from_secs(120));
            self.next_connection = Instant::now();
            self.setup_message =
                "Waiting for the browser companion. Complete step 2 if it has not been added yet."
                    .into();
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let l = self.state.language;
        ui.horizontal(|ui| {
            ui.heading(l.t("Settings"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.small(format!("WebsiteBlocker {}", updater::VERSION));
            });
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            section(ui, l.t("Appearance"));
            let mut language = self.state.language;
            let mut theme = self.state.theme;
            ui.horizontal_wrapped(|ui| {
                ui.label(l.t("Language"));
                egui::ComboBox::from_id_salt("language")
                    .selected_text(language.native_name())
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for value in Language::ALL {
                            ui.selectable_value(&mut language, value, value.native_name());
                        }
                    });
                ui.label(l.t("Theme"));
                ui.selectable_value(&mut theme, Theme::Light, l.t("Light"));
                ui.selectable_value(&mut theme, Theme::Dark, l.t("Dark"));
            });
            if language != self.state.language || theme != self.state.theme {
                self.state.language = language;
                self.state.theme = theme;
                apply_theme(ui.ctx(), theme);
                self.applied_theme = theme;
                self.submit(StateJob::Apply(Change::Appearance { language, theme }));
            }
            ui.label(
                RichText::new(l.t(
                    "Language and theme also apply to the browser companion after its next sync.",
                ))
                .small()
                .color(muted(ui)),
            );
            let mut show_splash = self.state.show_splash_on_launch;
            if ui
                .checkbox(&mut show_splash, l.t("Show splash screen on launch"))
                .changed()
            {
                self.submit(StateJob::Apply(Change::ShowSplashOnLaunch(show_splash)));
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| self.connection_card(ui));
        ui.add_space(12.0);
        card(ui, |ui| {
            section(ui, l.t("Updates"));
            ui.horizontal_wrapped(|ui| {
                let mut startup = self.state.startup_updates;
                if ui
                    .checkbox(&mut startup, l.t("Check for updates on startup"))
                    .changed()
                {
                    self.submit(StateJob::Apply(Change::StartupUpdates(startup)));
                }
                if ui
                    .add_enabled(
                        !self.update_busy,
                        egui::Button::new(l.t("Check for updates")),
                    )
                    .clicked()
                {
                    self.update_job(UpdateJob::Check);
                }
            });
            if !self.update_message.is_empty() {
                ui.label(l.message(&self.update_message));
            }
            if let Some(update) = self.available.clone() {
                ui.label(localized!(
                l,
                "Version {} is available. Your settings will be preserved; the app will restart.",
                update.version
            ));
                if ui
                    .add_enabled(
                        !self.update_busy,
                        egui::Button::new(
                            RichText::new(l.t("Download and install")).color(Color32::WHITE),
                        )
                        .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.update_job(UpdateJob::Install(Box::new(update)));
                }
            }
            if let Some((done, total)) = self.progress {
                if let Some(total) = total.filter(|value| *value > 0) {
                    ui.add(egui::ProgressBar::new(done as f32 / total as f32).show_percentage());
                }
                ui.small(localized!(l, "Downloaded {} KiB", done / 1024));
            }
            if !self.install_result.is_empty() {
                ui.label(localized!(l, "Last installation: {}", self.install_result));
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            egui::CollapsingHeader::new(l.t("Local data & privacy")).show(ui, |ui| {
            ui.label(localized!(l, "Settings: {}", self.store_dir.display()));
            ui.label(l.t("Browsing history and page content are not recorded. Update checks contact GitHub. Rules stay local."));
            ui.small(l.t("Chrome works independently. Connect the desktop to sync lists, schedules, sessions and appearance. This is a voluntary focus tool."));
        });
        });
    }
}

impl App {
    fn editor_clean(&self) -> bool {
        let group = self.state.groups.iter().find(|g| g.id == self.selected);
        group.is_some_and(|g| {
            g.name == self.name
                && g.enabled == self.enabled
                && g.patterns
                    .iter()
                    .map(|p| p.text())
                    .collect::<Vec<_>>()
                    .join("\n")
                    == self.patterns
                && g.schedules.len() == self.schedules.len()
                && g.schedules.iter().zip(&self.schedules).all(|(a, b)| {
                    b.parse().ok().is_some_and(|s| {
                        serde_json::to_value(a).ok() == serde_json::to_value(s).ok()
                    })
                })
        }) && self
            .state
            .allowlist
            .iter()
            .map(|p| p.text())
            .collect::<Vec<_>>()
            .join("\n")
            == self.allowlist
    }

    pub fn capture_ready(&self) -> bool {
        self.ready && !self.busy && self.setup_loaded
    }
    pub fn startup_pending(&self) -> bool {
        self.startup_pending
    }
    pub fn diagnostic_connection_scene(&mut self) {
        if self.diagnostic {
            self.tab = Tab::Browser;
        }
    }
    pub fn maintenance_deadline(&self) -> Option<Instant> {
        Some(self.next_connection)
    }
    pub fn maintenance_tick(&mut self) {
        if self.next_connection <= Instant::now() {
            let _ = self.jobs.try_send(StateJob::SetupScan(false));
            let waiting = self.tab == Tab::Browser
                && self
                    .setup_wait_until
                    .is_some_and(|until| until > Instant::now());
            self.next_connection =
                Instant::now() + Duration::from_secs(if waiting { 1 } else { 30 });
        }
    }
    fn draw_scene(&mut self, ui: &mut egui::Ui, progress: f32, l: Language) {
        let labels = self
            .state
            .groups
            .iter()
            .flat_map(|g| &g.patterns)
            .take(2)
            .map(|p| p.domain.clone())
            .collect::<Vec<_>>();
        let replay = crate::ui_motion::scene(
            ui,
            progress,
            self.tab == Tab::Browser,
            self.setup.connected(),
            &labels,
            l.t(if self.tab == Tab::Browser {
                if self.setup.connected() {
                    "Connected. Changes travel both ways."
                } else {
                    "Chrome works on its own. Connect to sync."
                }
            } else {
                "Less distraction. More intention."
            }),
            l.t("Replay animation"),
        );
        if replay {
            self.motion.replay(ui.ctx());
        }
    }

    pub fn filter_splash_input(&mut self, input: &mut egui::RawInput) {
        if let Some(splash) = &mut self.splash
            && input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::Key { pressed: true, .. }
                        | egui::Event::Touch {
                            phase: egui::TouchPhase::Start,
                            ..
                        }
                )
            })
        {
            // Run the ending at once and keep the press away from the work surface.
            splash.dismiss(Instant::now());
            input.events.clear();
        }
    }

    pub fn splash_presented(&mut self, now: Instant) {
        if let Some(splash) = &mut self.splash {
            splash.presented(now);
        }
    }

    pub fn next_splash_frame(&self, now: Instant) -> Option<Instant> {
        self.splash
            .as_ref()
            .and_then(|splash| splash.next_frame(now))
    }

    pub fn render(&mut self, ctx: &egui::Context) -> Option<Duration> {
        self.receive(ctx);
        let l = self.state.language;
        let now = Utc::now().timestamp();
        if self.tab == Tab::Focus
            && (self.state.focus.as_ref().is_some_and(|f| f.end > now)
                || self.state.pause_until > now)
        {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        let header = if ctx.style().visuals.dark_mode {
            Color32::from_rgb(23, 28, 39)
        } else {
            Color32::WHITE
        };
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(header)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    brand(ui);
                    ui.add_space(12.0);
                    let pages = [
                        (l.t("Focus"), self.tab == Tab::Focus),
                        (l.t("Websites"), self.tab == Tab::Rules),
                        (
                            l.t("Settings"),
                            matches!(self.tab, Tab::Settings | Tab::Browser),
                        ),
                    ];
                    match nav(ui, &pages) {
                        Some(0) => self.tab = Tab::Focus,
                        Some(1) => self.tab = Tab::Rules,
                        Some(_) => self.tab = Tab::Settings,
                        None => {}
                    }
                });
                if let Some(update) = &self.available {
                    ui.label(localized!(
                        l,
                        "Update {} available — open Settings to install.",
                        update.version
                    ));
                }
            });
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(18, 6)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(l.message(&self.message))
                        .small()
                        .color(muted(ui)),
                );
                if self.busy {
                    ui.small(l.t("Saving or loading…"));
                }
                if !self.ready && ui.button(l.t("Retry loading settings")).clicked() {
                    self.submit(StateJob::Load);
                }
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(18.0),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(790.0));
                    let key = format!(
                        "{:?}-{}-{}-{}-{}-{}",
                        self.tab,
                        self.setup.chrome.connected,
                        self.setup.edge.connected,
                        self.setup.chrome.prepared,
                        self.setup.edge.prepared,
                        self.setup_working
                    );
                    let progress =
                        self.motion
                            .progress(ui, key, self.capturing || self.splash.is_some());
                    if self.tab == Tab::Browser {
                        self.draw_scene(ui, progress, l);
                    }
                    ui.add_enabled_ui(self.ready && !self.busy, |ui| match self.tab {
                        Tab::Focus => self.focus(ui),
                        Tab::Rules => self.rules(ui),
                        Tab::Settings => self.settings(ui),
                        Tab::Browser => self.browser_setup(ui),
                    });
                });
            });
        let painted = self
            .splash
            .as_mut()?
            .paint(ctx, l.t("Less distraction. More intention."));
        if painted.is_none() {
            self.splash = None;
            splash::release(ctx);
        }
        painted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settle(app: &mut App, context: &egui::Context) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.busy && Instant::now() < deadline {
            app.receive(context);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.busy, "{}", app.message);
        assert!(app.ready, "{}", app.message);
    }

    #[test]
    fn saved_splash_preference_controls_each_launch() {
        std::fs::create_dir_all(".test-output").unwrap();
        let temp = tempfile::tempdir_in(".test-output").unwrap();
        let store = Store {
            dir: temp.path().into(),
        };
        store
            .apply(Change::StartupUpdates(false), Utc::now().timestamp())
            .unwrap();

        for enabled in [true, false, true] {
            let ctx = egui::Context::default();
            let mut app = App::with_context(&ctx, store.clone(), || {});
            settle(&mut app, &ctx);
            assert!(!app.startup_pending());
            assert_eq!(app.state.show_splash_on_launch, enabled);
            assert_eq!(app.splash.take().is_some(), enabled);
            app.submit(StateJob::Apply(Change::ShowSplashOnLaunch(!enabled)));
            settle(&mut app, &ctx);
            assert_ne!(app.state.show_splash_on_launch, enabled);
            assert!(app.splash.is_none());
            assert!(!app.state.startup_updates);
        }
    }

    #[test]
    fn settings_and_focus_actions_preserve_unsaved_website_edits() {
        std::fs::create_dir_all(".test-output").unwrap();
        let temp = tempfile::tempdir_in(".test-output").unwrap();
        let store = Store {
            dir: temp.path().into(),
        };
        store
            .apply(Change::StartupUpdates(false), Utc::now().timestamp())
            .unwrap();
        let context = egui::Context::default();
        let mut app = App::with_context(&context, store, || {});
        settle(&mut app, &context);
        app.name = "Unsaved list name".into();
        app.patterns = "work.example.com".into();
        app.allowlist = "help.example.com".into();
        app.submit(StateJob::Apply(Change::StartupUpdates(true)));
        settle(&mut app, &context);
        app.submit(StateJob::Apply(Change::Appearance {
            language: Language::Ru,
            theme: Theme::Dark,
        }));
        settle(&mut app, &context);
        assert_eq!(app.state.language, Language::Ru);
        assert!(context.style().visuals.dark_mode);
        app.submit(StateJob::Apply(Change::Start {
            group_id: 1,
            minutes: 1,
            locked: false,
        }));
        settle(&mut app, &context);
        assert_eq!(app.name, "Unsaved list name");
        assert_eq!(app.patterns, "work.example.com");
        assert_eq!(app.allowlist, "help.example.com");
        app.submit(StateJob::Load);
        settle(&mut app, &context);
        assert_eq!(app.name, "Distractions");
        assert_ne!(app.patterns, "work.example.com");
    }

    #[test]
    fn a_press_runs_the_splash_ending_and_never_reaches_the_workspace() {
        let context = egui::Context::default();
        std::fs::create_dir_all(".test-output").unwrap();
        let data = tempfile::tempdir_in(".test-output").unwrap();
        let store = Store {
            dir: data.path().into(),
        };
        store
            .apply(Change::StartupUpdates(false), Utc::now().timestamp())
            .unwrap();
        let mut app = App::with_context(&context, store, || {});
        settle(&mut app, &context);

        for event in [
            egui::Event::PointerButton {
                pos: egui::pos2(40.0, 40.0),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase: egui::TouchPhase::Start,
                pos: egui::pos2(40.0, 40.0),
                force: None,
            },
        ] {
            let mut splash = Splash::new(true, Theme::Dark);
            splash.presented(Instant::now());
            app.splash = Some(splash);
            let press = |event: &egui::Event| egui::RawInput {
                events: vec![event.clone()],
                ..Default::default()
            };
            let mut input = press(&event);
            app.filter_splash_input(&mut input);
            assert!(input.events.is_empty());
            // The ending plays over the still covered workspace before it hands over.
            let _ = context.run(input, |ctx| assert!(app.render(ctx).is_some()));
            let mut again = press(&event);
            app.filter_splash_input(&mut again);
            assert!(again.events.is_empty());
            app.splash
                .as_mut()
                .unwrap()
                .rewind(Duration::from_millis(340));
            let _ = context.run(egui::RawInput::default(), |ctx| {
                assert!(app.render(ctx).is_none())
            });
            assert!(app.splash.is_none());
            assert!(
                context
                    .layer_transform_to_global(egui::LayerId::background())
                    .is_none()
            );
        }
    }

    #[test]
    fn time_input_bounds() {
        assert_eq!(parse_time("23:59").unwrap(), 1439);
        for value in ["24:00", "12:60", "noon", "-1:00"] {
            assert!(parse_time(value).is_err());
        }
    }

    #[test]
    fn incoming_browser_edits_preserve_drafts_and_reject_stale_saving() {
        std::fs::create_dir_all(".test-output").unwrap();
        let temp = tempfile::tempdir_in(".test-output").unwrap();
        let store = Store {
            dir: temp.path().into(),
        };
        store
            .apply(Change::StartupUpdates(false), Utc::now().timestamp())
            .unwrap();
        let ctx = egui::Context::default();
        let mut app = App::with_context(&ctx, store.clone(), || {});
        settle(&mut app, &ctx);
        app.name = "Unsaved desktop draft".into();
        let old_revision = app.editor_revision;
        let mut state = store.load().unwrap();
        state.groups[0].name = "Incoming browser list".into();
        let updated = store
            .synchronize(Some(state.revision), Some(state), Utc::now().timestamp())
            .unwrap()
            .0;
        app.jobs.send(StateJob::SetupScan(true)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.state.revision != updated.revision && Instant::now() < deadline {
            app.receive(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.state.revision, updated.revision);
        assert_eq!(app.name, "Unsaved desktop draft");
        assert_eq!(app.editor_revision, old_revision);
        app.save_rules(false).unwrap();
        settle(&mut app, &ctx);
        assert!(app.message.contains("another window"));
        assert_eq!(
            store.load().unwrap().groups[0].name,
            "Incoming browser list"
        );
        app.load_editor();
        assert_eq!(app.name, "Incoming browser list");
    }

    #[test]
    fn saved_theme_and_typography_survive_opposite_system_theme_events() {
        std::fs::create_dir_all(".test-output").unwrap();
        let temp = tempfile::tempdir_in(".test-output").unwrap();
        let store = Store {
            dir: temp.path().into(),
        };
        store
            .apply(Change::StartupUpdates(false), Utc::now().timestamp())
            .unwrap();
        let context = egui::Context::default();
        let mut app = App::with_context(&context, store, || {});
        settle(&mut app, &context);
        for (saved, system) in [
            (Theme::Dark, egui::Theme::Light),
            (Theme::Light, egui::Theme::Dark),
        ] {
            app.submit(StateJob::Apply(Change::Appearance {
                language: Language::En,
                theme: saved,
            }));
            settle(&mut app, &context);
            let _ = context.run(
                egui::RawInput {
                    system_theme: Some(system),
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(ctx.style().visuals.dark_mode, saved == Theme::Dark);
                    assert_eq!(ctx.style().text_styles[&egui::TextStyle::Body].size, 15.0);
                    assert_eq!(ctx.style().spacing.interact_size.y, 34.0);
                },
            );
        }
    }
}
