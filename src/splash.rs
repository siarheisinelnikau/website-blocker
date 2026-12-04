//! Startup intro: a browser opens a feed of videos and the pointer reaches for one. As the click
//! lands, a steel shutter drops over the page, a no-entry sign stamps onto it and the address is
//! struck through; the steel charges, two pulses leave the sign and the iris opens from it onto
//! the workspace.
//!
//! Everything is drawn procedurally as vertex-coloured egui meshes: gradients are sampled per
//! vertex and every outer edge gets a one-pixel feather, so the CPU renderer draws the mark crisp
//! at any scale.
use egui::{
    Align2, Color32, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Vec2,
    emath::TSTransform, pos2, vec2,
};
use std::{
    f32::consts::{PI, TAU},
    time::{Duration, Instant},
};
use website_blocker::i18n::Theme;

/// The intro in milliseconds of wall-clock time.
const END: f32 = 1720.;
/// A press runs the ending over this time.
const DISMISS: f32 = 340.;
const OPEN_START: f32 = 1380.;
const LEAVE: (f32, f32) = (1320., 1640.);
const TEXT_LEAVE: (f32, f32) = (1210., OPEN_START);
const REVEAL: (f32, f32) = (0., 300.);
const RISE: (f32, f32) = (0., 480.);
/// The address is typed while the page starts to load.
const TYPING: (f32, f32) = (110., 400.);
const LOADING: (f32, f32) = (150., 600.);
/// The feed comes in card by card and scrolls up by one row.
const FEED: f32 = 140.;
const SCROLL: (f32, f32) = (80., 500.);
/// The pointer travels to the first video, hovers it and clicks.
const POINTER: (f32, f32) = (240., 480.);
const HOVER: (f32, f32) = (420., 510.);
const CLICK: f32 = 510.;
const POINTER_GONE: (f32, f32) = (700., 820.);
/// The shutter falls onto the page, lands, hops once and settles.
const SHUTTER: (f32, f32) = (550., 650.);
const SETTLE: f32 = 200.;
const THUMP: (f32, f32) = (650., 870.);
/// The sign stamps onto the shutter and the address is struck through.
const STAMP: (f32, f32) = (680., 780.);
const STRIKE: (f32, f32) = (700., 860.);
const POWER: (f32, f32) = (740., 900.);
const GLINT: (f32, f32) = (380., 1080.);
const PULSES: [(f32, f32); 2] = [(760., 1.), (880., 0.7)];
const PULSE_LENGTH: f32 = 420.;
const TITLE: (f32, f32) = (300., 560.);
const TRACK: (f32, f32) = (380., 660.);
const NOW: (f32, f32) = (430., 820.);
const CAPTION: (f32, f32) = (480., 740.);
/// The composed still shown when Windows animations are off: every part is in place.
const STILL: f32 = 1180.;
const FRAME_MICROS: u64 = 16_667;
/// Frames in a row within two frame times of each other before the intro clock starts.
const STEADY_FRAMES: u32 = 3;
/// The intro starts after this time on screen even if frames never come steadily.
const SETTLE_LIMIT: Duration = Duration::from_millis(450);
/// The most a single late frame moves the intro on, in milliseconds.
const MAX_STEP: f32 = 50.;

/// The share of the iris that is clear; the rest is a soft edge.
const IRIS_CLEAR: f32 = 0.68;
/// How much the mark grows as it flies past the viewer.
const FLIGHT: f32 = 0.32;
/// How far the workspace stands back behind the splash, as a share of its size.
const CONTENT_DEPTH: f32 = 0.08;
/// The charge stops short of a full tint so the bevels stay readable under the accent.
const CHARGE_DEPTH: f32 = 0.82;
/// How bright the sign's glass stays once the block is on; the charge lights it fully for a moment.
const SIGN_ON: f32 = 0.62;

// The mark in its own units: a browser window 168 wide and 112 tall. The page fills it below the
// toolbar, and the sign lands in the middle of the page.
const MARK_HEIGHT: f32 = 112.;
const WINDOW_HALF: Vec2 = vec2(84., 56.);
const WINDOW_CENTER: Pos2 = pos2(0., 56.);
/// Insets of the frame's ridge, inner bevel and face from the outer edge.
const FRAME: [f32; 4] = [0., 1.8, 3.6, 4.6];
const PANE: Rect = Rect {
    min: pos2(-79.4, 22.5),
    max: pos2(79.4, 107.4),
};
/// The centre of the sign: the focal point of the pulses, the flight and the iris.
const FOCAL: Pos2 = pos2(0., 65.);
const SIGN_RADIUS: f32 = 21.;
const BAR_HALF_WIDTH: f32 = 16.4;
const BAR_HALF_HEIGHT: f32 = 3.4;
const ADDRESS: Pos2 = pos2(6., 12.6);
/// The typed address as words, `(from, to)` in mark units; the path is dimmer.
const WORDS: [(f32, f32); 3] = [(-36., -14.), (-11., 9.), (12., 24.)];
/// Keystrokes of the typed address, so it appears a character at a time.
const KEYSTROKES: f32 = 19.;
const LIGHT: Vec2 = vec2(-0.55, -0.83);
/// Feed cards: a thumbnail with two title lines under it, in two columns.
const CARD: Vec2 = vec2(71.5, 26.);
const ROW: f32 = 40.;
const COLUMNS: [f32; 2] = [-75.4, 3.9];
const CARD_TOP: f32 = 4.5;
const THUMBS: [u32; 8] = [
    0xe5866d, 0x7aa2f7, 0xd7b46a, 0xc69be6, 0x6fc7b3, 0xe58fb4, 0x8fb8e8, 0xe5a46d,
];
/// Where the pointer's tip lands on the first card.
const TARGET: Pos2 = pos2(-36., 41.);
/// The shutter's slats and its heavier bottom rail, shaded down their height.
const SLAT: f32 = 6.4;
const RAIL: f32 = 6.2;
const SLAT_PROFILE: [(f32, f32); 5] = [
    (0., 0.7),
    (0.2, 0.96),
    (0.45, 0.62),
    (0.82, 0.36),
    (1., 0.2),
];
const RAIL_PROFILE: [(f32, f32); 6] = [
    (0., 0.3),
    (0.14, 0.98),
    (0.42, 0.74),
    (0.75, 0.48),
    (0.92, 0.3),
    (1., 0.55),
];

const COOL: Rgb = rgb(0xb5cfff);
const WARM: Rgb = rgb(0xe1c992);
const WHITE: Rgb = rgb(0xffffff);
const BLACK: Rgb = rgb(0x000000);
/// The struck-through address.
const STOP: Rgb = rgb(0xf09a86);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Opening,
    Reveal,
    Handoff,
    Reduced,
}

impl Capture {
    pub fn from_screen(screen: &str) -> Option<Self> {
        match screen {
            "splash" => Some(Self::Opening),
            "splash-reveal" => Some(Self::Reveal),
            "splash-handoff" => Some(Self::Handoff),
            "splash-reduced" => Some(Self::Reduced),
            _ => None,
        }
    }

    pub fn time(self) -> Duration {
        Duration::from_millis(match self {
            Self::Reduced => 0,
            Self::Opening => 500,
            Self::Reveal => 900,
            Self::Handoff => 1540,
        })
    }
}

pub struct Splash {
    /// The first presented frame of the splash.
    shown_at: Option<Instant>,
    /// When the intro clock started: once frames came steadily after the window showed.
    started_at: Option<Instant>,
    last_frame: Option<Instant>,
    steady: u32,
    /// Intro time in milliseconds.
    t: f32,
    dismissed_at: Option<Instant>,
    animate: bool,
    palette: Palette,
}

impl Splash {
    pub fn new(animate: bool, theme: Theme) -> Self {
        Self {
            shown_at: None,
            started_at: None,
            last_frame: None,
            steady: 0,
            t: 0.,
            dismissed_at: None,
            animate,
            palette: Palette::new(theme),
        }
    }

    /// Called after each presented splash frame.
    pub fn presented(&mut self, now: Instant) {
        self.shown_at.get_or_insert(now);
    }

    /// Runs the ending at once, as a press does in the reference intros.
    pub fn dismiss(&mut self, now: Instant) {
        self.dismissed_at.get_or_insert(now);
    }

    pub fn next_frame(&self, now: Instant) -> Option<Instant> {
        self.shown_at?;
        if !self.animate {
            return Some(now);
        }
        // Keep to the frame grid of the clock, so raster time stays out of the cadence.
        let Some(first) = self.started_at else {
            return Some(now + frames(1.));
        };
        let elapsed = now.saturating_duration_since(first).as_micros() as u64;
        let next = first + Duration::from_micros((elapsed / FRAME_MICROS + 1) * FRAME_MICROS);
        Some(
            self.dismissed_at
                .map_or(next, |at| next.min(at + millis(DISMISS))),
        )
    }

    /// Moves the intro to `now` and answers where it stands, or `None` once it has ended.
    /// A late frame skips ahead by up to `MAX_STEP`; a longer stall shows as a short pause
    /// instead of a jump over a stage, and the intro never falls more than half its plan
    /// behind the wall clock.
    fn advance(&mut self, now: Instant) -> Option<Moment> {
        if !self.animate {
            return self.shown_at.is_none().then_some(Moment {
                t: STILL,
                dismissed: 0.,
            });
        }
        match (self.shown_at, self.started_at, self.last_frame) {
            // The clock starts once frames come steadily after the window showed, so the
            // first frames of a new window (fonts, layout, a busy machine) do not eat into it.
            (Some(shown), None, last) => {
                let steady =
                    last.is_some_and(|last| now.saturating_duration_since(last) <= frames(2.25));
                self.steady = if steady { self.steady + 1 } else { 0 };
                self.last_frame = Some(now);
                if self.steady >= STEADY_FRAMES
                    || now.saturating_duration_since(shown) >= SETTLE_LIMIT
                {
                    self.started_at = Some(now);
                }
            }
            (_, Some(started), Some(last)) => {
                let gap = since(last, now).min(MAX_STEP);
                self.t = (self.t + gap).max(since(started, now) - END / 2.);
                self.last_frame = Some(now.max(last));
            }
            _ => {}
        }
        let dismissed = self
            .dismissed_at
            .map_or(0., |at| span(since(at, now), 0., DISMISS));
        (self.t < END && dismissed < 1.).then_some(Moment {
            t: self.t,
            dismissed,
        })
    }

    pub fn paint(&mut self, ctx: &egui::Context, tagline: &str) -> Option<Duration> {
        self.paint_at(ctx, tagline, Instant::now())
    }

    fn paint_at(&mut self, ctx: &egui::Context, tagline: &str, now: Instant) -> Option<Duration> {
        let moment = self.advance(now)?;
        let rect = ctx.content_rect();
        let scene = Scene::new(moment, Layout::new(rect), &self.palette);
        // The workspace lays itself out underneath, stepped back until the iris brings it
        // forward. While the backdrop still covers it, it waits off-screen, so its shapes are
        // not rasterized under the splash.
        let scale = scene.content_scale();
        let shift = if scene.open > 0. {
            scene.layout.focal.to_vec2() * (1. - scale)
        } else {
            vec2(0., -2. * rect.bottom() - 1000.)
        };
        ctx.set_transform_layer(LayerId::background(), TSTransform::new(shift, scale));
        let painter = ctx
            .layer_painter(LayerId::new(Order::Foreground, Id::new("launch_splash")))
            .with_clip_rect(rect);
        scene.draw(&painter, tagline, 1. / ctx.pixels_per_point());
        // The intro time, which screenshots of a phase wait for; the still has none.
        Some(if self.animate {
            millis(moment.t)
        } else {
            Duration::ZERO
        })
    }

    #[cfg(test)]
    pub fn rewind(&mut self, by: Duration) {
        for at in [
            &mut self.shown_at,
            &mut self.started_at,
            &mut self.dismissed_at,
        ]
        .into_iter()
        .flatten()
        {
            *at -= by;
        }
    }
}

/// Puts the workspace back in place once the splash is gone.
pub fn release(ctx: &egui::Context) {
    ctx.set_transform_layer(LayerId::background(), TSTransform::IDENTITY);
}

fn millis(value: f32) -> Duration {
    Duration::from_micros((value * 1000.) as u64)
}

fn frames(count: f32) -> Duration {
    Duration::from_micros((count * FRAME_MICROS as f32) as u64)
}

fn since(from: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(from).as_secs_f32() * 1000.
}

#[derive(Clone, Copy)]
struct Moment {
    /// Milliseconds since the first presented frame.
    t: f32,
    /// How far a press has run the ending, 0..1.
    dismissed: f32,
}

// ---------------------------------------------------------------------------------------------
// Pacing

const STANDARD: Curve = Curve(0.4, 0., 0.2, 1.);
const DECELERATE: Curve = Curve(0., 0., 0.2, 1.);
const ACCELERATE: Curve = Curve(0.4, 0., 1., 1.);
const SPRING: Curve = Curve(0.22, 1.18, 0.36, 1.);
const BACK: Curve = Curve(0.34, 1.56, 0.64, 1.);

#[derive(Clone, Copy)]
struct Curve(f32, f32, f32, f32);

impl Curve {
    fn at(self, x: f32) -> f32 {
        if x <= 0. || x >= 1. {
            return x.clamp(0., 1.);
        }
        let value = |t: f32, p: f32, q: f32| {
            let u = 1. - t;
            3. * u * u * t * p + 3. * u * t * t * q + t * t * t
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..17 {
            let mid = (lo + hi) * 0.5;
            if value(mid, self.0, self.2) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        value((lo + hi) * 0.5, self.1, self.3)
    }
}

fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

fn ease(t: f32, (from, to): (f32, f32)) -> f32 {
    STANDARD.at(span(t, from, to))
}

fn charge(t: f32) -> f32 {
    ease(t, (740., 860.)) * (1. - ease(t, (940., 1120.)))
}

/// A quick rise and a slower fall over 0..1, for a beat.
fn bump(x: f32) -> f32 {
    if x <= 0. || x >= 1. {
        0.
    } else if x < 0.3 {
        STANDARD.at(x / 0.3)
    } else {
        ((1. - x) / 0.7).powi(2)
    }
}

/// Piecewise-linear lookup through `(position, value)` stops.
fn ramp(x: f32, stops: &[(f32, f32)]) -> f32 {
    let mut value = stops[0].1;
    for pair in stops.windows(2) {
        let ((a, va), (b, vb)) = (pair[0], pair[1]);
        if x >= a {
            value = va + (vb - va) * span(x, a, b);
        }
    }
    value
}

fn ramp_rgb(x: f32, stops: &[(f32, Rgb)]) -> Rgb {
    let mut value = stops[0].1;
    for pair in stops.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if x >= a {
            value = ca.mix(cb, span(x, a, b));
        }
    }
    value
}

// ---------------------------------------------------------------------------------------------
// Colour

#[derive(Clone, Copy)]
struct Rgb([f32; 3]);

const fn rgb(hex: u32) -> Rgb {
    Rgb([
        ((hex >> 16) & 255) as f32,
        ((hex >> 8) & 255) as f32,
        (hex & 255) as f32,
    ])
}

impl Rgb {
    fn mix(self, to: Rgb, fraction: f32) -> Rgb {
        let f = fraction.clamp(0., 1.);
        Rgb(std::array::from_fn(|i| {
            self.0[i] + (to.0[i] - self.0[i]) * f
        }))
    }

    /// Multiplies like a lighting filter: the bevels stay, the hue becomes the accent's.
    fn times(self, by: Rgb) -> Rgb {
        Rgb(std::array::from_fn(|i| self.0[i] * by.0[i] / 255.))
    }

    fn alpha(self, opacity: f32) -> Color32 {
        let a = opacity.clamp(0., 1.);
        let [r, g, b] = self.0.map(|c| (c * a).round().clamp(0., 255.) as u8);
        Color32::from_rgba_premultiplied(r, g, b, (a * 255.).round() as u8)
    }
}

struct Palette {
    window: Rgb,
    text: Rgb,
    muted: Rgb,
    accent: Rgb,
    cool: Rgb,
    light: bool,
    // The steel: deepest shadow, body and brightest edge.
    shade: Rgb,
    body: Rgb,
    bright: Rgb,
}

impl Palette {
    /// The workspace's own window, text and accent colours (see `ui::apply_theme`).
    fn new(theme: Theme) -> Self {
        if theme == Theme::Light {
            let window = rgb(0xf5f6fa);
            let text = rgb(0x202735);
            let muted = rgb(0x58647c);
            let accent = rgb(0x365cce);
            return Self {
                window,
                text,
                muted,
                accent,
                cool: accent,
                light: true,
                shade: text.mix(accent, 0.25),
                body: muted.mix(accent, 0.30),
                bright: accent.mix(window, 0.48),
            };
        }
        let window = rgb(0x131720);
        let muted = rgb(0xb0bdd6);
        let accent = rgb(0x9cb5ff);
        let steel = muted.mix(rgb(0x2c3b51), 0.30);
        Self {
            window,
            text: rgb(0xe8ecf4),
            muted,
            accent,
            cool: COOL,
            light: false,
            shade: steel.mix(window, 0.78).mix(accent, 0.12),
            body: steel.mix(window, 0.32),
            bright: steel.mix(WHITE, 0.86),
        }
    }

    /// A three-point steel ramp: 0 is the deepest shadow and 1 the brightest edge.
    fn tone(&self, level: f32) -> Rgb {
        if level < 0.5 {
            self.shade.mix(self.body, level * 2.)
        } else {
            self.body.mix(self.bright, (level - 0.5) * 2.)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Layout

struct Layout {
    rect: Rect,
    /// Points per mark unit.
    k: f32,
    mark_height: f32,
    /// The globe centre: the focal point of the pulses, the flight and the iris.
    focal: Pos2,
    title_top: f32,
    rule_y: f32,
    caption_top: f32,
}

const TITLE_GAP: f32 = 22.;
const TITLE_HEIGHT: f32 = 30.;
const RULE_GAP: f32 = 15.;
const CAPTION_HEIGHT: f32 = 17.;

impl Layout {
    fn new(rect: Rect) -> Self {
        let mark_height = (rect.height() * 0.28)
            .min(rect.width() * 0.2)
            .clamp(56., 140.);
        let k = mark_height / MARK_HEIGHT;
        let block = mark_height + TITLE_GAP + TITLE_HEIGHT + RULE_GAP + RULE_GAP + CAPTION_HEIGHT;
        let top = rect.top() + ((rect.height() - block) * 0.5).max(0.);
        let title_top = top + mark_height + TITLE_GAP;
        let rule_y = title_top + TITLE_HEIGHT + RULE_GAP;
        Self {
            rect,
            k,
            mark_height,
            focal: pos2(rect.center().x, top + FOCAL.y * k),
            title_top,
            rule_y,
            caption_top: rule_y + RULE_GAP,
        }
    }
}

/// Maps mark units to screen points: scaled and turned around `pivot`, which lands on `at`.
#[derive(Clone, Copy)]
struct Xf {
    pivot: Pos2,
    at: Pos2,
    scale: f32,
    turn: Vec2,
}

impl Xf {
    fn new(pivot: Pos2, at: Pos2, scale: f32) -> Self {
        Self {
            pivot,
            at,
            scale,
            turn: vec2(1., 0.),
        }
    }

    fn apply(&self, p: Pos2) -> Pos2 {
        let d = (p - self.pivot) * self.scale;
        self.at
            + vec2(
                d.x * self.turn.x - d.y * self.turn.y,
                d.x * self.turn.y + d.y * self.turn.x,
            )
    }
}

// ---------------------------------------------------------------------------------------------
// Scene

struct Scene<'a> {
    p: &'a Palette,
    layout: Layout,
    t: f32,
    dismissed: f32,
    /// 0 while the mark is on stage, 1 once it has flown past the viewer.
    leave: f32,
    out: f32,
    open: f32,
    reveal: f32,
}

impl<'a> Scene<'a> {
    fn new(moment: Moment, layout: Layout, p: &'a Palette) -> Self {
        let Moment { t, dismissed } = moment;
        let leave = span(t, LEAVE.0, LEAVE.1).max(dismissed);
        Self {
            p,
            layout,
            t,
            dismissed,
            leave,
            out: 1. - STANDARD.at(leave),
            open: STANDARD.at(span(t, OPEN_START, END).max(dismissed)),
            reveal: ease(t, REVEAL),
        }
    }

    /// The scale of the workspace: stepped back until the iris opens, then forward into place.
    fn content_scale(&self) -> f32 {
        let opened = DECELERATE.at(span(self.t, OPEN_START, END).max(self.dismissed));
        1. - CONTENT_DEPTH * (1. - opened)
    }

    fn draw(&self, painter: &Painter, tagline: &str, pixel: f32) {
        self.emit(painter, pixel, None, &|pen| self.backdrop(pen));
        if self.out > 0. {
            self.mark(painter, pixel);
        }
        let text = (1. - ease(self.t, TEXT_LEAVE)) * self.out;
        if text > 0. {
            self.typography(painter, tagline, text, pixel);
            self.emit(painter, pixel, None, &|pen| self.rule(pen, text));
        }
    }

    /// Draws one part of the scene into its own pen and sends it out as its own primitive,
    /// clipped to its own bounds and to `clip`: the CPU renderer caches primitives that did not
    /// change and redraws only the tiles that did, so the still backdrop is rasterized once
    /// while the mark moves over it.
    fn emit(&self, painter: &Painter, pixel: f32, clip: Option<Rect>, draw: &dyn Fn(&mut Pen)) {
        let mut pen = Pen::new(pixel);
        draw(&mut pen);
        if !pen.mesh.is_empty() {
            let mut bounds = painter
                .clip_rect()
                .intersect(pen.mesh.calc_bounds().expand(1.));
            if let Some(clip) = clip {
                bounds = bounds.intersect(clip);
            }
            painter.with_clip_rect(bounds).add(Shape::mesh(pen.mesh));
        }
    }

    /// The backdrop with its corner lights, and the iris: one mesh of rings around the globe,
    /// opaque outside the iris and still between the reveal and the exit.
    fn backdrop(&self, pen: &mut Pen) {
        let (p, layout) = (self.p, &self.layout);
        let rect = layout.rect;
        let focal = layout.focal;
        let reach = [
            rect.left_top(),
            rect.right_top(),
            rect.left_bottom(),
            rect.right_bottom(),
        ]
        .into_iter()
        .map(|corner| corner.distance(focal))
        .fold(1., f32::max);
        // The lights are part of the room from the first frame and leave with the text, so the
        // iris opens on a plain backdrop.
        let lights = (1. - ease(self.t, TEXT_LEAVE)) * self.out;
        let edge = rect.width().min(rect.height());
        let cool = rect.lerp_inside(vec2(0.94, 0.06));
        let warm = rect.lerp_inside(vec2(0.03, 0.98));
        let color = |q: Pos2| {
            let d = q.distance(cool) / (edge * 1.1);
            let c = p.window.mix(
                p.cool,
                lights * ramp(d, &[(0., 0.09), (0.5, 0.025), (1., 0.)]),
            );
            let d = q.distance(warm) / (edge * 0.85);
            c.mix(WARM, lights * ramp(d, &[(0., 0.035), (1., 0.)]))
        };
        // Ring radii with their opacity: the iris is clear inside and solid from its edge out.
        let mut radii = vec![];
        let mut solid_from = 0.;
        if self.open > 0. {
            let opening = reach * self.open / IRIS_CLEAR;
            radii.extend([(opening * IRIS_CLEAR, 0.), (opening, 1.)]);
            solid_from = opening;
        }
        let mut r = 0.;
        while r < reach * 1.03 {
            if r > solid_from || (r == 0. && self.open <= 0.) {
                radii.push((r, 1.));
            }
            r += 6. + 0.16 * r;
        }
        radii.push((reach * 1.03, 1.));
        if radii.len() < 2 || solid_from >= reach * 1.03 {
            return;
        }
        let rings: Vec<Vec<(Pos2, Color32)>> = radii
            .iter()
            .map(|&(r, alpha)| {
                circle(focal, r, 96)
                    .into_iter()
                    .map(|q| (q, color(q).alpha(alpha)))
                    .collect()
            })
            .collect();
        pen.join_rings(&rings);
    }

    fn mark(&self, painter: &Painter, pixel: f32) {
        let (t, p, layout) = (self.t, self.p, &self.layout);
        let part = |clip: Option<Rect>, draw: &dyn Fn(&mut Pen)| {
            self.emit(painter, pixel, clip, draw);
        };
        let flight = 1. + FLIGHT * ACCELERATE.at(self.leave);
        let opacity = self.reveal * self.out;
        part(None, &|pen| self.halo(pen, flight));
        part(None, &|pen| self.bloom(pen, flight));

        // The window rises into place and gives under the shutter's weight as it lands; the
        // whole mark flies toward the viewer as it leaves.
        let rise = SPRING.at(span(t, RISE.0, RISE.1));
        let thump = bump(span(t, THUMP.0, THUMP.1));
        let xf = Xf::new(
            FOCAL,
            layout.focal + vec2(0., layout.k * (12. * (1. - rise) + 2.2 * thump)),
            layout.k * flight * (0.92 + 0.08 * rise) * (1. + 0.016 * thump),
        );
        let pane = Rect::from_two_pos(xf.apply(PANE.min), xf.apply(PANE.max));
        let shadow_alpha = if p.light { 0.2 } else { 0.6 } * opacity;
        part(None, &|pen| {
            pen.glow(
                xf.apply(pos2(0., MARK_HEIGHT + 3.)),
                vec2(76., 5.5) * xf.scale,
                &[(0., BLACK.alpha(shadow_alpha)), (1., Color32::TRANSPARENT)],
            );
            self.frame(pen, &xf, opacity);
        });
        part(None, &|pen| self.toolbar(pen, &xf, opacity));
        part(Some(pane), &|pen| self.page(pen, &xf, opacity));
        part(Some(pane), &|pen| self.shutter(pen, &xf, opacity));
        part(None, &|pen| self.sign(pen, &xf, opacity));
        part(None, &|pen| self.pulses(pen, flight));
        for side in [-1., 1.] {
            part(None, &|pen| self.spark(pen, &xf, side));
        }
        part(None, &|pen| self.pointer(pen, &xf));
    }

    /// The halo behind the mark.
    fn halo(&self, pen: &mut Pen, flight: f32) {
        let (p, focal) = (self.p, self.layout.focal);
        let opacity = self.reveal * self.out;
        let radius = self.layout.mark_height * 1.3 * flight;
        pen.glow(
            focal,
            vec2(1.25, 1.) * radius,
            &[
                (0., p.window.mix(p.accent, 0.26).alpha(opacity)),
                (0.5, p.window.mix(p.accent, 0.11).alpha(0.64 * opacity)),
                (1., Color32::TRANSPARENT),
            ],
        );
    }

    /// The bloom of the charge, held lower while the sign stays lit.
    fn bloom(&self, pen: &mut Pen, flight: f32) {
        let (p, focal) = (self.p, self.layout.focal);
        let radius = self.layout.mark_height * 0.95 * flight;
        let bloom = charge(self.t).max(self.sign_power() * 0.35) * self.out;
        if bloom > 0. {
            pen.glow(
                focal,
                Vec2::splat(radius),
                &[
                    (0., p.accent.alpha(0.42 * bloom)),
                    (0.45, p.accent.alpha(0.12 * bloom)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
    }

    /// How far the block lights the sign: on with the charge, then held a little lower.
    fn sign_power(&self) -> f32 {
        (SIGN_ON * ease(self.t, POWER)).max(charge(self.t)) * self.out
    }

    /// The finished steel colour at a point of the mark, tinted by the charge (`delay` lets the
    /// charge spread outward from the sign) and crossed by the glint.
    fn steel(&self, at: Pos2, level: f32, delay: f32) -> Rgb {
        let p = self.p;
        let base = p.tone(level);
        let charged = charge(self.t - delay);
        // The light theme's steel is already blue; a full charge would sink it.
        let depth = if p.light { 0.45 } else { CHARGE_DEPTH };
        let tinted = base.mix(base.times(p.accent), charged * depth);
        let glint = self.glint(at) * (0.66 - 0.30 * charged);
        tinted.mix(WHITE.mix(p.accent, 0.10), glint)
    }

    /// One diagonal stripe of light that sweeps across all the metal.
    fn glint(&self, at: Pos2) -> f32 {
        if !(GLINT.0..=GLINT.1).contains(&self.t) {
            return 0.;
        }
        let axis = vec2(30., -17.).normalized();
        let along = (at - FOCAL).dot(axis);
        let center = -112. + 224. * span(self.t, GLINT.0, GLINT.1);
        let x = (along - center) / 18.;
        (1. - x * x).max(0.).powi(2)
    }

    /// The charge reaches a point of the steel this long after it starts at the sign.
    fn delay(at: Pos2) -> f32 {
        (at - FOCAL).length() * 0.9
    }

    /// The window's steel frame: an outer bevel lit from the top left, a flat band with the
    /// sheen along the diagonal, an inner bevel and the face behind the toolbar and the page.
    fn frame(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        if opacity <= 0. {
            return;
        }
        let outline: Vec<Pos2> = rounded_rect(WINDOW_HALF, 8.)
            .into_iter()
            .map(|q| q + WINDOW_CENTER.to_vec2())
            .collect();
        let normals = unit_normals(&outline);
        let rings: Vec<Vec<Pos2>> = FRAME
            .into_iter()
            .map(|inset| {
                outline
                    .iter()
                    .zip(&normals)
                    .map(|(q, (normal, miter))| *q - *normal * inset * *miter)
                    .collect()
            })
            .collect();
        let facing: Vec<f32> = normals.iter().map(|(n, _)| n.dot(LIGHT)).collect();
        let color = |q: Pos2, level: f32| self.steel(q, level, Self::delay(q)).alpha(opacity);
        let band = |ring: usize, level: &dyn Fn(usize, Pos2) -> f32| -> Vec<(Pos2, Color32)> {
            rings[ring]
                .iter()
                .enumerate()
                .map(|(i, q)| (xf.apply(*q), color(*q, level(i, *q))))
                .collect()
        };
        let outer = |i: usize, q: Pos2| 0.62 + 0.36 * facing[i] - 0.1 * diagonal(q);
        let flat = |_: usize, q: Pos2| {
            ramp(
                diagonal(q),
                &[(0., 0.96), (0.3, 0.76), (0.68, 0.32), (1., 0.6)],
            )
        };
        let inner = |i: usize, q: Pos2| 0.34 - 0.28 * facing[i] + 0.1 * (1. - diagonal(q));
        pen.fill(&[band(0, &outer), band(1, &outer)]);
        pen.join_rings(&[band(1, &flat), band(2, &flat)]);
        pen.join_rings(&[band(2, &inner), band(3, &inner)]);
        let face: Vec<Vec<(Pos2, Color32)>> = (0..=5)
            .map(|step| {
                let f = step as f32 / 5.;
                rings[3]
                    .iter()
                    .map(|q| {
                        let at = *q + (pos2(q.x.clamp(-28., 28.), WINDOW_CENTER.y) - *q) * f;
                        let level =
                            0.12 + 0.14 * (1. - at.y / MARK_HEIGHT) + 0.05 * (1. - diagonal(at));
                        (xf.apply(at), color(at, level))
                    })
                    .collect()
            })
            .collect();
        pen.join_rings(&face);
        // A thin bright line on the outer edge, strongest where the light falls.
        let edge: Vec<_> = outline
            .iter()
            .zip(&facing)
            .map(|(q, facing)| {
                let c = self
                    .steel(*q, 1., Self::delay(*q))
                    .alpha((0.2 + 0.5 * facing.max(0.)) * opacity);
                (xf.apply(*q), [c; 3])
            })
            .collect();
        pen.stroke(&edge, true, 0.45 * xf.scale);
    }

    /// The toolbar: three buttons and the address field, where the address is typed and then
    /// struck through.
    fn toolbar(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        if opacity <= 0. {
            return;
        }
        let (t, p) = (self.t, self.p);
        for x in [-73., -66.6, -60.2] {
            let c = pos2(x, ADDRESS.y);
            pen.fan(
                &circle(c, 2., 16),
                c,
                xf,
                self.steel(c, 0.3, Self::delay(c)).alpha(opacity),
                self.steel(c, 0.66, Self::delay(c)).alpha(opacity),
            );
        }
        // A recessed field, darker under its top edge.
        const FIELD_HALF_WIDTH: f32 = 54.5;
        const FIELD_HALF_HEIGHT: f32 = 4.8;
        let field = capsule(ADDRESS, FIELD_HALF_WIDTH, FIELD_HALF_HEIGHT);
        let (deep, lip) = if p.light {
            (p.window.mix(p.tone(0.4), 0.22), p.window.mix(WHITE, 0.7))
        } else {
            (p.tone(0.).mix(BLACK, 0.25), p.tone(0.16))
        };
        let shade = |y: f32| {
            let v = span(
                y,
                ADDRESS.y - FIELD_HALF_HEIGHT,
                ADDRESS.y + FIELD_HALF_HEIGHT,
            );
            deep.mix(lip, v * v).alpha(opacity)
        };
        let straight = FIELD_HALF_WIDTH - FIELD_HALF_HEIGHT;
        pen.fill(&[
            field.iter().map(|q| (xf.apply(*q), shade(q.y))).collect(),
            field
                .iter()
                .map(|q| {
                    let at = pos2(
                        q.x.clamp(ADDRESS.x - straight, ADDRESS.x + straight),
                        ADDRESS.y,
                    );
                    (xf.apply(at), shade(at.y))
                })
                .collect(),
        ]);
        let strike = ease(t, STRIKE);
        // The site's icon, greyed once the block is on.
        let pop = BACK.at(span(t, TYPING.0 - 50., TYPING.0 + 110.));
        if pop > 0. {
            let icon = pos2(-41.6, ADDRESS.y);
            let hue = rgb(THUMBS[0]).mix(p.tone(0.5), 0.75 * strike);
            pen.fan(
                &circle(icon, 2.3 * pop, 16),
                icon,
                xf,
                hue.alpha(opacity),
                hue.mix(WHITE, 0.3).alpha(opacity),
            );
        }
        // The address, a keystroke at a time.
        let typed = (span(t, TYPING.0, TYPING.1) * KEYSTROKES).floor() / KEYSTROKES;
        let end = WORDS[0].0 + (WORDS[2].1 - WORDS[0].0) * typed;
        for (i, (from, to)) in WORDS.into_iter().enumerate() {
            let to = to.min(end);
            if to <= from {
                continue;
            }
            let ink = p
                .text
                .mix(p.muted, if i == 2 { 0.7 } else { 0.1 } + 0.5 * strike)
                .alpha(0.85 * opacity);
            pen.stroke(
                &[
                    (xf.apply(pos2(from, ADDRESS.y)), [ink; 3]),
                    (xf.apply(pos2(to, ADDRESS.y)), [ink; 3]),
                ],
                false,
                2.3 * xf.scale,
            );
        }
        // The caret blinks after the address until the block.
        let blink = t < TYPING.1 || ((t - TYPING.1) / 240.) as i32 % 2 == 0;
        if t > TYPING.0 && t < SHUTTER.1 && blink {
            let x = end + 1.6;
            let caret = p.accent.mix(WHITE, 0.2).alpha(opacity);
            pen.stroke(
                &[
                    (xf.apply(pos2(x, ADDRESS.y - 3.)), [caret; 3]),
                    (xf.apply(pos2(x, ADDRESS.y + 3.)), [caret; 3]),
                ],
                false,
                0.9 * xf.scale,
            );
        }
        if strike > 0. {
            let from = WORDS[0].0 - 2.;
            let to = from + (WORDS[2].1 + 4. - from) * strike;
            let line = STOP.alpha(opacity);
            pen.stroke(
                &[
                    (xf.apply(pos2(from, ADDRESS.y)), [line; 3]),
                    (xf.apply(pos2(to, ADDRESS.y)), [line; 3]),
                ],
                false,
                1.3 * xf.scale,
            );
        }
    }

    /// The page: a feed of videos that loads card by card, scrolls up a row and waits for a
    /// click. It is skipped once the shutter has settled over it.
    fn page(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        let (t, p) = (self.t, self.p);
        if opacity <= 0. || t > SHUTTER.1 + SETTLE {
            return;
        }
        let page = if p.light {
            p.window.mix(WHITE, 0.55)
        } else {
            p.tone(0.).mix(p.window, 0.5)
        };
        let outline: Vec<Pos2> = rounded_rect(PANE.size() / 2., 2.2)
            .into_iter()
            .map(|q| q + PANE.center().to_vec2())
            .collect();
        pen.fan(
            &outline,
            PANE.center(),
            xf,
            page.alpha(opacity),
            page.alpha(opacity),
        );
        let scroll = ROW * (1. - DECELERATE.at(span(t, SCROLL.0, SCROLL.1)));
        let hover = ease(t, HOVER) * (1. - ease(t, (SHUTTER.0, SHUTTER.1)));
        for row in -1..3 {
            for (column, left) in COLUMNS.into_iter().enumerate() {
                let index = ((row + 1) * 2) as usize + column;
                let start = FEED + 35. * index as f32;
                let appear = ease(t, (start, start + 220.)) * opacity;
                let top = PANE.top() + CARD_TOP + row as f32 * ROW + scroll + 6. * (1. - appear);
                if appear <= 0. || top > PANE.bottom() || top + ROW < PANE.top() {
                    continue;
                }
                let lift = if row == 0 && column == 0 { hover } else { 0. };
                self.card(pen, xf, pos2(left, top), THUMBS[index], appear, lift);
            }
        }
        // The page's load bar runs most of the way before the block.
        let load = 0.86 * DECELERATE.at(span(t, LOADING.0, LOADING.1));
        let shown =
            ease(t, (LOADING.0, LOADING.0 + 80.)) * (1. - ease(t, (SHUTTER.0, SHUTTER.0 + 60.)));
        if load > 0. && shown > 0. {
            let y = PANE.top() + 0.9;
            let tip = PANE.left() + PANE.width() * load;
            let c = p.accent.mix(WHITE, 0.15);
            segment_in(pen, xf, PANE.left(), tip, y, 1.5, |x| {
                c.alpha(shown * opacity * (0.35 + 0.65 * span(x, PANE.left(), tip)))
            });
            pen.glow(
                xf.apply(pos2(tip, y)),
                vec2(7., 2.6) * xf.scale,
                &[
                    (0., c.alpha(0.6 * shown * opacity)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
    }

    /// One video in the feed: a thumbnail with a play button and a duration, and its title.
    /// `lift` raises and outlines the card under the pointer.
    fn card(&self, pen: &mut Pen, xf: &Xf, at: Pos2, hue: u32, opacity: f32, lift: f32) {
        let p = self.p;
        let half = CARD / 2.;
        let cx = Xf {
            pivot: Pos2::ZERO,
            at: xf.apply(at + half),
            scale: xf.scale * (1. + 0.04 * lift),
            turn: xf.turn,
        };
        let hue = rgb(hue);
        let top = hue.mix(WHITE, 0.14 + 0.12 * lift);
        let bottom = if p.light {
            hue.mix(p.text, 0.18)
        } else {
            hue.mix(BLACK, 0.42).mix(p.window, 0.2)
        };
        let shade = |y: f32| top.mix(bottom, y / CARD.y + 0.5).alpha(opacity);
        let outline = rounded_rect(half, 2.6);
        let straight = half.x - half.y;
        pen.fill(&[
            outline.iter().map(|q| (cx.apply(*q), shade(q.y))).collect(),
            outline
                .iter()
                .map(|q| {
                    (
                        cx.apply(pos2(q.x.clamp(-straight, straight), 0.)),
                        shade(0.),
                    )
                })
                .collect(),
        ]);
        if lift > 0. {
            let c = p.accent.mix(WHITE, 0.25).alpha(0.9 * lift * opacity);
            let ring: Vec<_> = rounded_rect(half + Vec2::splat(1.3), 3.6)
                .into_iter()
                .map(|q| (cx.apply(q), [c; 3]))
                .collect();
            pen.stroke(&ring, true, 1.1 * cx.scale);
        }
        pen.fan(
            &circle(Pos2::ZERO, 5.4, 24),
            Pos2::ZERO,
            &cx,
            BLACK.alpha(0.32 * opacity),
            BLACK.alpha(0.42 * opacity),
        );
        let play = [pos2(-1.7, -3.), pos2(3.3, 0.), pos2(-1.7, 3.)];
        let white = WHITE.alpha(0.92 * opacity);
        pen.fan(&play, pos2(-0.1, 0.), &cx, white, white);
        let chip_at = pos2(half.x - 6.6, half.y - 3.8);
        let chip: Vec<Pos2> = rounded_rect(vec2(4.6, 1.9), 1.)
            .into_iter()
            .map(|q| q + chip_at.to_vec2())
            .collect();
        let dark = BLACK.alpha(0.46 * opacity);
        pen.fan(&chip, chip_at, &cx, dark, dark);
        for (y, length, ink) in [(half.y + 4., 54., p.text), (half.y + 8., 32., p.muted)] {
            let c = ink.alpha(if p.light { 0.5 } else { 0.42 } * opacity);
            pen.stroke(
                &[
                    (cx.apply(pos2(-half.x + 0.5, y)), [c; 3]),
                    (cx.apply(pos2(-half.x + 0.5 + length, y)), [c; 3]),
                ],
                false,
                2. * cx.scale,
            );
        }
    }

    /// The shutter: slats of brushed steel that fall from the top of the page with a heavy rail
    /// at the bottom, land, hop once and settle; the impact lights the rail's lower edge.
    fn shutter(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        let drop = shutter_drop(self.t);
        if drop <= 0. || opacity <= 0. {
            return;
        }
        let p = self.p;
        let bottom = PANE.top() + PANE.height() * drop;
        // The rail's shadow on the page below it.
        let shadow = BLACK.alpha(if p.light { 0.22 } else { 0.5 } * opacity);
        let near = pen.row(&[
            (xf.apply(pos2(PANE.left(), bottom)), shadow),
            (xf.apply(pos2(PANE.right(), bottom)), shadow),
        ]);
        let far = pen.row(&[
            (
                xf.apply(pos2(PANE.left(), bottom + 7.)),
                Color32::TRANSPARENT,
            ),
            (
                xf.apply(pos2(PANE.right(), bottom + 7.)),
                Color32::TRANSPARENT,
            ),
        ]);
        pen.join(&near, &far, false);
        let mut y = bottom - RAIL;
        while y > PANE.top() {
            self.strip(pen, xf, (y - SLAT, y), &SLAT_PROFILE, opacity);
            y -= SLAT;
        }
        self.strip(pen, xf, (bottom - RAIL, bottom), &RAIL_PROFILE, opacity);
        // The handle's slot in the middle of the rail.
        let slot_at = pos2(0., bottom - 3.);
        let slot: Vec<Pos2> = rounded_rect(vec2(10., 1.), 1.)
            .into_iter()
            .map(|q| q + slot_at.to_vec2())
            .collect();
        pen.fan(
            &slot,
            slot_at,
            xf,
            self.steel(slot_at, 0.02, Self::delay(slot_at))
                .alpha(opacity),
            self.steel(slot_at, 0.1, Self::delay(slot_at))
                .alpha(opacity),
        );
        if self.t >= SHUTTER.1 {
            let flash = (1. - span(self.t, SHUTTER.1, SHUTTER.1 + 280.)).powi(2);
            let hot = WHITE.mix(p.accent, if p.light { 0.7 } else { 0.3 });
            segment_in(pen, xf, PANE.left(), PANE.right(), bottom - 0.8, 1.8, |x| {
                let edge = 1. - (2. * span(x, PANE.left(), PANE.right()) - 1.).powi(4);
                hot.alpha(flash * edge * opacity)
            });
        }
    }

    /// A full-width steel strip of the shutter between `top` and `bottom`, shaded down its
    /// height through `(position, level)` stops.
    fn strip(
        &self,
        pen: &mut Pen,
        xf: &Xf,
        (top, bottom): (f32, f32),
        profile: &[(f32, f32)],
        opacity: f32,
    ) {
        const STEPS: usize = 12;
        let mut previous: Option<Vec<u32>> = None;
        for &(v, level) in profile {
            let y = top + (bottom - top) * v;
            let row: Vec<(Pos2, Color32)> = (0..=STEPS)
                .map(|i| {
                    let f = i as f32 / STEPS as f32;
                    let at = pos2(PANE.left() + PANE.width() * f, y);
                    // Brushed steel catches a little more light toward the light's side.
                    let level = level + 0.07 * (0.5 - f);
                    let color = self.steel(at, level, Self::delay(at)).alpha(opacity);
                    (xf.apply(at), color)
                })
                .collect();
            let ids = pen.row(&row);
            if let Some(previous) = &previous {
                pen.join(previous, &ids, false);
            }
            previous = Some(ids);
        }
    }

    /// The no-entry sign: it stamps down onto the shutter from above, gives a little as it lands
    /// and its glass lights with the charge.
    fn sign(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        let t = self.t;
        let shown = ease(t, (STAMP.0, STAMP.0 + 60.)) * opacity;
        if shown <= 0. {
            return;
        }
        let p = self.p;
        let fall = ACCELERATE.at(span(t, STAMP.0, STAMP.1));
        let give = 1. - 0.05 * bump(span(t, STAMP.1, STAMP.1 + 220.));
        let lift = 1. - fall;
        let sx = Xf::new(FOCAL, xf.apply(FOCAL), xf.scale * (1. + 0.5 * lift) * give);
        let shadow = if p.light { 0.32 } else { 0.6 } * shown * (1. - 0.5 * lift);
        pen.glow(
            xf.apply(FOCAL + vec2(1., 2.5 + 7. * lift)),
            Vec2::splat((SIGN_RADIUS + 3. + 7. * lift) * xf.scale),
            &[(0., BLACK.alpha(shadow)), (1., Color32::TRANSPARENT)],
        );
        self.glass(pen, &sx, shown, self.sign_power());
        self.bar(pen, &sx, shown);
        self.ring(pen, &sx, shown);
    }

    /// Dark glass inside the ring with a soft highlight at the top left; the block lights it in
    /// the accent.
    fn glass(&self, pen: &mut Pen, xf: &Xf, opacity: f32, lit: f32) {
        let p = self.p;
        let r = SIGN_RADIUS - 3.;
        let highlight = FOCAL + vec2(-0.36, -0.42) * r;
        let disc = circle(FOCAL, r, 64);
        let rings: Vec<Vec<(Pos2, Color32)>> = (0..=8)
            .map(|step| {
                let f = step as f32 / 8.;
                disc.iter()
                    .map(|q| {
                        let at = *q + (FOCAL - *q) * f;
                        let u = (at - highlight).length() / (1.5 * r);
                        let dark = ramp_rgb(
                            u,
                            &[
                                (0., p.tone(0.24)),
                                (0.5, p.tone(0.08)),
                                (1., p.tone(0.).mix(BLACK, 0.35)),
                            ],
                        );
                        let bright = ramp_rgb(
                            u,
                            &[
                                (0., p.accent.mix(WHITE, 0.4)),
                                (0.42, p.accent),
                                (1., p.accent.mix(BLACK, 0.5)),
                            ],
                        );
                        (xf.apply(at), dark.mix(bright, lit).alpha(opacity))
                    })
                    .collect()
            })
            .collect();
        pen.fill(&rings);
    }

    /// The sign's polished ring.
    fn ring(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        let r = SIGN_RADIUS - 2.4;
        let points: Vec<_> = (0..120)
            .map(|i| {
                let a = TAU * i as f32 / 120.;
                let at = FOCAL + Vec2::angled(a) * r;
                let facing = Vec2::angled(a).dot(LIGHT);
                let tones = [0.5 + 0.3 * facing, 0.97, 0.42 - 0.25 * facing]
                    .map(|level| self.steel(at, level, 0.).alpha(opacity));
                (xf.apply(at), tones)
            })
            .collect();
        pen.stroke(&points, true, 4.8 * xf.scale);
    }

    /// The bar across the sign, from the top left to the bottom right; it slides out from the
    /// centre while the sign comes down.
    fn bar(&self, pen: &mut Pen, xf: &Xf, opacity: f32) {
        let reach = BACK.at(span(self.t, STAMP.0 + 10., STAMP.1 + 70.));
        if reach <= 0. {
            return;
        }
        let p = self.p;
        let xf = &Xf {
            turn: Vec2::angled(PI / 4.),
            ..*xf
        };
        let half_height = BAR_HALF_HEIGHT;
        let half_width = half_height + (BAR_HALF_WIDTH - half_height) * reach;
        let outline = capsule(FOCAL, half_width, half_height);
        let straight = half_width - half_height;
        let spine = |q: Pos2| pos2(q.x.clamp(-straight, straight), FOCAL.y);
        let rings = |levels: usize, color: &dyn Fn(Pos2) -> Color32, xf: &Xf| {
            (0..=levels)
                .map(|step| {
                    let f = step as f32 / levels as f32;
                    outline
                        .iter()
                        .map(|q| {
                            let at = *q + (spine(*q) - *q) * f;
                            (xf.apply(at), color(at))
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        // A soft shadow on the glass under the bar.
        let shadow = Xf {
            at: xf.at + vec2(0.6, 2.) * xf.scale,
            ..*xf
        };
        let dark = BLACK.alpha(if p.light { 0.3 } else { 0.5 } * opacity);
        pen.fill_soft(&rings(2, &|_| dark, &shadow), 2. * xf.scale);
        let profile = [
            (-1., 0.98),
            (-0.55, 0.86),
            (-0.1, 0.62),
            (0.35, 0.38),
            (0.8, 0.5),
            (1., 0.72),
        ];
        let body = |at: Pos2| {
            let v = (at.y - FOCAL.y) / BAR_HALF_HEIGHT;
            let level = ramp(v, &profile) + 0.04 * (at.x - FOCAL.x) / BAR_HALF_WIDTH;
            self.steel(at, level, 0.).alpha(opacity)
        };
        pen.fill(&rings(6, &body, xf));
    }

    /// Two pulses leave the sign as it charges.
    fn pulses(&self, pen: &mut Pen, flight: f32) {
        let (t, p, layout) = (self.t, self.p, &self.layout);
        for (start, brightness) in PULSES {
            let pulse = span(t, start, start + PULSE_LENGTH);
            if pulse > 0. && pulse < 1. {
                let radius = SIGN_RADIUS * layout.k * flight * (1. + 2. * STANDARD.at(pulse));
                let color = p
                    .accent
                    .alpha(0.5 * (1. - pulse).powi(2) * brightness * self.out);
                let ring: Vec<_> = circle(layout.focal, radius, 96)
                    .into_iter()
                    .map(|q| (q, [color; 3]))
                    .collect();
                pen.stroke(&ring, true, 1.5);
            }
        }
    }

    /// The flash and the sparks where the shutter's rail hits the bottom of the page.
    fn spark(&self, pen: &mut Pen, xf: &Xf, side: f32) {
        let hit = SHUTTER.1;
        let s = span(self.t, hit, hit + 260.);
        if self.t < hit || s >= 1. {
            return;
        }
        let p = self.p;
        let contact = pos2(side * (PANE.width() / 2. - 2.), PANE.bottom() - 1.);
        let hot = WHITE.mix(p.accent, if p.light { 0.75 } else { 0.3 });
        let fade = (1. - s).powi(2) * self.out;
        pen.glow(
            xf.apply(contact),
            Vec2::splat(10. * xf.scale * (0.6 + 0.4 * DECELERATE.at(s))),
            &[
                (0., hot.alpha(0.85 * fade)),
                (0.35, p.accent.alpha(0.32 * fade)),
                (1., Color32::TRANSPARENT),
            ],
        );
        let burst = DECELERATE.at(s);
        for i in 0..7 {
            let jitter = ((side * 3.1 + i as f32 * 2.3).sin() * 0.5 + 0.5) * 0.35;
            let angle = -0.62 + (i as f32 / 6. - 0.5) * 1.8 + jitter;
            let direction = vec2(side * angle.cos(), angle.sin());
            let length = 7. + 6. * jitter;
            let from = contact + direction * (2. + length * burst * 0.85);
            let to = contact + direction * (3.5 + length * burst * 1.6);
            pen.stroke(
                &[
                    (xf.apply(from), [Color32::TRANSPARENT; 3]),
                    (xf.apply(to), [hot.alpha(0.95 * fade); 3]),
                ],
                false,
                0.9 * xf.scale,
            );
        }
    }

    /// The pointer: it glides in, hovers the first video and clicks; the block arrives before
    /// the video can open, and the pointer fades away.
    fn pointer(&self, pen: &mut Pen, xf: &Xf) {
        let t = self.t;
        let shown =
            ease(t, (POINTER.0, POINTER.0 + 120.)) * (1. - ease(t, POINTER_GONE)) * self.out;
        if shown <= 0. {
            return;
        }
        let p = self.p;
        let travel = DECELERATE.at(span(t, POINTER.0, POINTER.1));
        let from = pos2(66., 128.);
        let tip = from + (TARGET - from) * travel + vec2(9., 5.) * (PI * travel).sin();
        let press = 1. - 0.16 * bump(span(t, CLICK - 40., CLICK + 170.));
        let ripple = span(t, CLICK, CLICK + 380.);
        if t >= CLICK && ripple < 1. {
            let radius = (2. + 12. * DECELERATE.at(ripple)) * xf.scale;
            let c = WHITE
                .mix(p.accent, 0.45)
                .alpha(0.75 * (1. - ripple).powi(2) * self.out);
            let ring: Vec<_> = circle(xf.apply(TARGET), radius, 48)
                .into_iter()
                .map(|q| (q, [c; 3]))
                .collect();
            pen.stroke(&ring, true, 1.4);
        }
        let px = Xf::new(Pos2::ZERO, xf.apply(tip), xf.scale * 1.08 * press);
        let arrow = pointer_outline();
        let hub = pos2(2.8, 8.);
        let shadow = Xf {
            at: px.at + vec2(1.1, 1.8) * px.scale,
            ..px
        };
        pen.fan(
            &arrow,
            hub,
            &shadow,
            BLACK.alpha(0.2 * shown),
            BLACK.alpha(0.32 * shown),
        );
        let body = WHITE.alpha(shown);
        pen.fan(&arrow, hub, &px, body, body);
        let ink = rgb(0x111620).alpha(0.9 * shown);
        let outline: Vec<_> = arrow.iter().map(|q| (px.apply(*q), [ink; 3])).collect();
        pen.stroke(&outline, true, 0.8 * px.scale.min(1.5));
    }

    fn typography(&self, painter: &Painter, tagline: &str, opacity: f32, pixel: f32) {
        let (t, p, layout) = (self.t, self.p, &self.layout);
        let center = layout.rect.center().x;
        let title = ease(t, TITLE);
        if title > 0. {
            let color = p
                .text
                .mix(p.accent, charge(t) * 0.85)
                .alpha(title * opacity);
            let top = layout.title_top + 6. * (1. - title);
            // The bundled font has one weight; two passes a pixel apart give the name its weight.
            for dx in [-0.5, 0.5] {
                painter.text(
                    pos2(center + dx * pixel.max(0.6), top),
                    Align2::CENTER_TOP,
                    "WebsiteBlocker",
                    FontId::proportional(25.),
                    color,
                );
            }
        }
        let caption = ease(t, CAPTION);
        if caption > 0. {
            painter.text(
                pos2(center, layout.caption_top + 6. * (1. - caption)),
                Align2::CENTER_TOP,
                tagline,
                FontId::proportional(14.),
                p.muted.alpha(caption * opacity),
            );
        }
    }

    /// The rule: a focus-session track of sessions and breaks with a moving "now" marker.
    fn rule(&self, pen: &mut Pen, opacity: f32) {
        const HALF: f32 = 104.;
        const SESSIONS: [(f32, f32); 4] = [(0., 0.22), (0.26, 0.48), (0.52, 0.74), (0.78, 1.)];
        let (t, p) = (self.t, self.p);
        let drawn = ease(t, TRACK);
        if drawn <= 0. {
            return;
        }
        let charge_now = charge(t);
        let center = self.layout.rect.center().x;
        let y = self.layout.rule_y;
        let left = center - HALF;
        let thickness = 3. + 1.4 * charge_now;
        let falloff = |x: f32| 1. - 0.55 * ((x - center) / HALF).powi(2);
        let track = p.tone(0.9);
        let now = 0.04 + 0.6 * BACK.at(span(t, NOW.0, NOW.1));
        let marker = ease(t, (NOW.0, NOW.0 + 160.)) * opacity;
        let now_x = left + 2. * HALF * now;
        for (from, to) in SESSIONS {
            let a = (left + 2. * HALF * from).max(center - HALF * drawn);
            let b = (left + 2. * HALF * to).min(center + HALF * drawn);
            if b <= a {
                continue;
            }
            segment(pen, a, b, y, thickness, |x| {
                track.alpha(0.2 * falloff(x) * opacity)
            });
            if marker > 0. && now_x.min(b) > a {
                segment(pen, a, now_x.min(b), y, thickness, |x| {
                    p.accent
                        .alpha((0.8 + 0.2 * charge_now) * falloff(x) * marker)
                });
            }
        }
        // The breaks between sessions.
        for (_, to) in &SESSIONS[..3] {
            let x = left + 2. * HALF * (to + 0.02);
            if (x - center).abs() <= HALF * drawn {
                let c = track.alpha(0.42 * falloff(x) * opacity);
                pen.glow(
                    pos2(x, y),
                    Vec2::splat(1.7),
                    &[(0., c), (0.55, c), (1., Color32::TRANSPARENT)],
                );
            }
        }
        if marker <= 0. {
            return;
        }
        pen.glow(
            pos2(now_x, y - 2.),
            Vec2::splat(16.),
            &[
                (
                    0.,
                    p.accent.alpha(0.45 * (0.45 + 0.55 * charge_now) * marker),
                ),
                (1., Color32::TRANSPARENT),
            ],
        );
        let needle = WHITE
            .mix(
                p.accent,
                if p.light { 0.85 } else { 0.55 } + 0.15 * charge_now,
            )
            .alpha(marker);
        pen.stroke(
            &[
                (pos2(now_x, y - 9.), [needle; 3]),
                (pos2(now_x, y + 6.), [needle; 3]),
            ],
            false,
            2.,
        );
        let knob = pos2(now_x, y - 9.);
        let flat = Xf::new(Pos2::ZERO, Pos2::ZERO, 1.);
        pen.fan(&circle(knob, 2.6, 20), knob, &flat, needle, needle);
    }
}

fn segment(pen: &mut Pen, a: f32, b: f32, y: f32, thickness: f32, color: impl Fn(f32) -> Color32) {
    let steps = ((b - a) / 6.).ceil().max(1.) as usize;
    let points: Vec<_> = (0..=steps)
        .map(|i| {
            let x = a + (b - a) * i as f32 / steps as f32;
            (pos2(x, y), [color(x); 3])
        })
        .collect();
    pen.stroke(&points, false, thickness);
}

/// Along the diagonal from the top left (0) to the bottom right (1) of the window.
fn diagonal(q: Pos2) -> f32 {
    ((q.x + WINDOW_HALF.x) / (2. * WINDOW_HALF.x) * 0.55 + q.y / MARK_HEIGHT * 0.45).clamp(0., 1.)
}

/// How far down the page the shutter has come: it falls, lands, hops once and settles.
fn shutter_drop(t: f32) -> f32 {
    if t < SHUTTER.1 {
        ACCELERATE.at(span(t, SHUTTER.0, SHUTTER.1))
    } else {
        let s = span(t, SHUTTER.1, SHUTTER.1 + SETTLE);
        1. - 0.07 * (PI * s).sin() * (1. - s)
    }
}

/// A horizontal line in mark units with its colour sampled along x.
fn segment_in(
    pen: &mut Pen,
    xf: &Xf,
    a: f32,
    b: f32,
    y: f32,
    thickness: f32,
    color: impl Fn(f32) -> Color32,
) {
    let steps = ((b - a) / 4.).ceil().max(1.) as usize;
    let points: Vec<_> = (0..=steps)
        .map(|i| {
            let x = a + (b - a) * i as f32 / steps as f32;
            (xf.apply(pos2(x, y)), [color(x); 3])
        })
        .collect();
    pen.stroke(&points, false, thickness * xf.scale);
}

// ---------------------------------------------------------------------------------------------
// Geometry in mark units

/// An arrow pointer with its tip at the origin, star-shaped around (2.8, 8).
fn pointer_outline() -> [Pos2; 7] {
    [
        pos2(0., 0.),
        pos2(0., 12.6),
        pos2(3., 9.7),
        pos2(5.2, 14.4),
        pos2(7.3, 13.5),
        pos2(5.2, 8.9),
        pos2(9.1, 8.9),
    ]
}

fn circle(center: Pos2, radius: f32, segments: usize) -> Vec<Pos2> {
    (0..segments)
        .map(|i| center + Vec2::angled(i as f32 / segments as f32 * TAU) * radius)
        .collect()
}

fn rounded_rect(half: Vec2, radius: f32) -> Vec<Pos2> {
    let corners = [
        (vec2(half.x - radius, -half.y + radius), -PI / 2.),
        (vec2(half.x - radius, half.y - radius), 0.),
        (vec2(-half.x + radius, half.y - radius), PI / 2.),
        (vec2(-half.x + radius, -half.y + radius), PI),
    ];
    corners
        .into_iter()
        .flat_map(|(center, start)| {
            (0..=6).map(move |i| {
                (center + Vec2::angled(start + PI / 2. * i as f32 / 6.) * radius).to_pos2()
            })
        })
        .collect()
}

fn capsule(center: Pos2, half_width: f32, half_height: f32) -> Vec<Pos2> {
    let reach = (half_width - half_height).max(0.);
    let right = (0..=16).map(|i| {
        center + vec2(reach, 0.) + Vec2::angled(-PI / 2. + PI * i as f32 / 16.) * half_height
    });
    let left = (0..=16).map(|i| {
        center - vec2(reach, 0.) + Vec2::angled(PI / 2. + PI * i as f32 / 16.) * half_height
    });
    right.chain(left).collect()
}

/// The outward normal of each vertex of a closed convex outline, with the miter factor that
/// keeps an inset parallel to both neighbouring edges.
fn unit_normals(outline: &[Pos2]) -> Vec<(Vec2, f32)> {
    let n = outline.len();
    // Positive when the points run clockwise on screen, where y points down.
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let outward = |d: Vec2| {
        let d = d.normalized();
        if area > 0. {
            vec2(d.y, -d.x)
        } else {
            vec2(-d.y, d.x)
        }
    };
    (0..n)
        .map(|i| {
            let here = outline[i];
            let before = outward(here - outline[(i + n - 1) % n]);
            let after = outward(outline[(i + 1) % n] - here);
            let normal = (before + after).normalized();
            (normal, 1. / normal.dot(before).max(0.35))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Meshes

/// Builds one vertex-coloured mesh. `feather` is one physical pixel in points.
struct Pen {
    mesh: Mesh,
    feather: f32,
}

impl Pen {
    fn new(feather: f32) -> Self {
        Self {
            mesh: Mesh::default(),
            feather,
        }
    }

    fn vertex(&mut self, pos: Pos2, color: Color32) -> u32 {
        let index = self.mesh.vertices.len() as u32;
        self.mesh.colored_vertex(pos, color);
        index
    }

    fn row(&mut self, points: &[(Pos2, Color32)]) -> Vec<u32> {
        points
            .iter()
            .map(|(pos, color)| self.vertex(*pos, *color))
            .collect()
    }

    /// Quads between two rows of equal length.
    fn join(&mut self, a: &[u32], b: &[u32], closed: bool) {
        let n = a.len();
        let count = if closed { n } else { n - 1 };
        for i in 0..count {
            let j = (i + 1) % n;
            self.mesh.add_triangle(a[i], a[j], b[j]);
            self.mesh.add_triangle(a[i], b[j], b[i]);
        }
    }

    /// Closed rings, outermost first, each joined to the next. Returns the outer ring.
    fn join_rings(&mut self, rings: &[Vec<(Pos2, Color32)>]) -> Vec<u32> {
        let first = self.row(&rings[0]);
        let mut previous = first.clone();
        for ring in &rings[1..] {
            let next = self.row(ring);
            self.join(&previous, &next, true);
            previous = next;
        }
        first
    }

    /// Fills a convex shape given as rings from its outline inward, feathered by one pixel.
    fn fill(&mut self, rings: &[Vec<(Pos2, Color32)>]) {
        self.fill_soft(rings, self.feather);
    }

    /// Like `fill`, with a wider soft edge for shadows.
    fn fill_soft(&mut self, rings: &[Vec<(Pos2, Color32)>], softness: f32) {
        let outline = self.join_rings(rings);
        let points: Vec<Pos2> = rings[0].iter().map(|(p, _)| *p).collect();
        let width = softness.max(self.feather);
        let outer: Vec<(Pos2, Color32)> = unit_normals(&points)
            .into_iter()
            .zip(&points)
            .map(|((normal, _), p)| (*p + normal * width, Color32::TRANSPARENT))
            .collect();
        let outer = self.row(&outer);
        self.join(&outline, &outer, true);
    }

    /// A convex shape in mark units shaded from its edge to a centre colour.
    fn fan(&mut self, outline: &[Pos2], center: Pos2, xf: &Xf, edge: Color32, middle: Color32) {
        let hub = xf.apply(center);
        self.fill(&[
            outline.iter().map(|q| (xf.apply(*q), edge)).collect(),
            vec![(hub, middle); outline.len()],
        ]);
    }

    /// A radial gradient through `(position, colour)` stops over an ellipse.
    fn glow(&mut self, center: Pos2, radius: Vec2, stops: &[(f32, Color32)]) {
        if radius.min_elem() <= 0. || stops.iter().all(|(_, c)| c.a() == 0) {
            return;
        }
        let segments = (radius.max_elem() * 0.6).clamp(24., 96.) as usize;
        let rings: Vec<Vec<(Pos2, Color32)>> = stops
            .iter()
            .rev()
            .map(|&(position, color)| {
                (0..segments)
                    .map(|i| {
                        let a = Vec2::angled(i as f32 / segments as f32 * TAU);
                        (center + a * radius * position, color)
                    })
                    .collect()
            })
            .collect();
        self.join_rings(&rings);
    }

    /// A stroke through `points` with colours for its two edges and its middle.
    fn stroke(&mut self, points: &[(Pos2, [Color32; 3])], closed: bool, width: f32) {
        let n = points.len();
        if n < 2 {
            return;
        }
        let f = self.feather;
        let (core, fade) = if width >= f {
            ((width - f) * 0.5, 1.)
        } else {
            (0., width / f)
        };
        let dir = |i: usize, j: usize| (points[j].0 - points[i].0).normalized();
        let mut rows: Vec<[(Pos2, Color32); 5]> = Vec::with_capacity(n + 2);
        for (i, (p, colors)) in points.iter().enumerate() {
            let (before, after) = if closed {
                (dir((i + n - 1) % n, i), dir(i, (i + 1) % n))
            } else {
                (
                    dir(i.max(1) - 1, i.max(1)),
                    dir(i.min(n - 2), i.min(n - 2) + 1),
                )
            };
            let tangent = (before + after).normalized();
            let normal = if tangent.length_sq() > 0. {
                let base = tangent.rot90();
                base / base.dot(before.rot90()).max(0.5)
            } else {
                before.rot90()
            };
            let p = *p;
            let [a, m, b] = colors.map(|c| c.gamma_multiply(fade));
            rows.push([
                (p - normal * (core + f), Color32::TRANSPARENT),
                (p - normal * core, a),
                (p, m),
                (p + normal * core, b),
                (p + normal * (core + f), Color32::TRANSPARENT),
            ]);
        }
        if !closed {
            // Soft ends.
            let cap = |row: &[(Pos2, Color32); 5], offset: Vec2| {
                row.map(|(p, _)| (p + offset, Color32::TRANSPARENT))
            };
            let first = cap(&rows[0], -dir(0, 1) * f);
            let last = cap(&rows[n - 1], dir(n - 2, n - 1) * f);
            rows.insert(0, first);
            rows.push(last);
        }
        let ids: Vec<[u32; 5]> = rows
            .iter()
            .map(|row| row.map(|(p, c)| self.vertex(p, c)))
            .collect();
        let count = if closed { ids.len() } else { ids.len() - 1 };
        for i in 0..count {
            let j = (i + 1) % ids.len();
            for band in 0..4 {
                let (a, b) = (ids[i][band], ids[i][band + 1]);
                let (c, d) = (ids[j][band + 1], ids[j][band]);
                self.mesh.add_triangle(a, b, c);
                self.mesh.add_triangle(a, c, d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(740., 520.)))
    }

    /// Paints and presents a frame at each of `times` (milliseconds after `start`).
    fn play(splash: &mut Splash, start: Instant, times: &[f32]) -> Vec<Option<Moment>> {
        times
            .iter()
            .map(|ms| {
                let at = start + millis(*ms);
                let moment = splash.advance(at);
                splash.presented(at);
                moment
            })
            .collect()
    }

    fn steady(from: f32, to: f32) -> Vec<f32> {
        (0..)
            .map(|i| from + i as f32 * 16.667)
            .take_while(|ms| *ms <= to)
            .collect()
    }

    #[test]
    fn first_frame_waits_for_presentation() {
        let ctx = egui::Context::default();
        for animate in [false, true] {
            let mut splash = Splash::new(animate, Theme::Dark);
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    assert_eq!(splash.paint(ctx, "Focus"), Some(Duration::ZERO));
                });
            }
            let start = Instant::now() - Duration::from_secs(3);
            let last = play(&mut splash, start, &steady(0., 2900.));
            assert!(last.last().unwrap().is_none());
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                assert!(splash.paint(ctx, "Focus").is_none());
            });
        }
    }

    #[test]
    fn intro_starts_on_steady_frames_and_hides_the_workspace_until_the_iris() {
        let start = Instant::now();
        let mut splash = Splash::new(true, Theme::Dark);
        let palette = Palette::new(Theme::Dark);
        let moments = play(&mut splash, start, &steady(0., 2000.));
        // After the first presented frame and three steady ones, the clock starts at zero.
        let started = 4. * 16.667;
        assert_eq!(splash.started_at, Some(start + millis(started)));
        let mut opened = false;
        for (i, moment) in moments.iter().enumerate() {
            let wall = i as f32 * 16.667;
            let Some(moment) = moment else {
                assert!(wall - started >= END - 1., "ended early at {wall}");
                continue;
            };
            assert!((moment.t - (wall - started).max(0.)).abs() < 0.1, "{wall}");
            let scene = Scene::new(*moment, layout(), &palette);
            if moment.t <= OPEN_START {
                assert_eq!(scene.open, 0.);
                assert_eq!(scene.content_scale(), 1. - CONTENT_DEPTH);
            } else {
                opened = true;
                assert!((1. - CONTENT_DEPTH..=1.).contains(&scene.content_scale()));
            }
        }
        assert!(opened && moments.last().unwrap().is_none());
    }

    #[test]
    fn a_busy_start_waits_no_longer_than_the_settle_limit() {
        let start = Instant::now();
        let mut splash = Splash::new(true, Theme::Light);
        let times: Vec<f32> = (0..8).map(|i| i as f32 * 100.).collect();
        play(&mut splash, start, &times);
        assert_eq!(splash.started_at, Some(start + millis(500.)));
    }

    #[test]
    fn a_late_frame_skips_ahead_and_a_stall_only_pauses() {
        let start = Instant::now();
        let mut splash = Splash::new(true, Theme::Dark);
        let frames = steady(0., 350.);
        play(&mut splash, start, &frames);
        let t = splash.t;
        // One frame late: the intro skips the missed frame.
        let at = frames.last().unwrap() + 2. * 16.667;
        let late = play(&mut splash, start, &[at])[0].unwrap();
        assert!((late.t - t - 2. * 16.667).abs() < 0.1);
        // A long stall moves the intro on by a few frames only.
        let stalled = play(&mut splash, start, &[at + 900.])[0].unwrap();
        assert!((stalled.t - late.t - MAX_STEP).abs() < 0.1);
        // However slow the frames, it ends within one and a half times its plan.
        let started = since(start, splash.started_at.unwrap());
        let slow: Vec<f32> = (1..40).map(|i| at + 900. + i as f32 * 120.).collect();
        let moments = play(&mut splash, start, &slow);
        let end = slow
            .iter()
            .zip(&moments)
            .find(|(_, moment)| moment.is_none())
            .map(|(ms, _)| *ms)
            .unwrap();
        assert!(end - started <= END * 1.5 + 120.);
    }

    #[test]
    fn a_press_runs_the_ending_at_once() {
        let start = Instant::now();
        let mut splash = Splash::new(true, Theme::Dark);
        play(&mut splash, start, &steady(0., 300.));
        let pressed = start + millis(300.);
        splash.dismiss(pressed);
        let palette = Palette::new(Theme::Dark);
        let halfway = play(&mut splash, start, &[300. + DISMISS / 2.])[0].unwrap();
        let scene = Scene::new(halfway, layout(), &palette);
        assert!(scene.open > 0. && scene.open < 1.);
        assert!(scene.out > 0. && scene.out < 1.);
        assert!(scene.content_scale() > 1. - CONTENT_DEPTH && scene.content_scale() < 1.);
        // A second press does not restart the ending.
        splash.dismiss(pressed + millis(200.));
        assert!(play(&mut splash, start, &[300. + DISMISS])[0].is_none());
        let next = splash.next_frame(pressed + millis(DISMISS - 1.)).unwrap();
        assert!(next <= pressed + millis(DISMISS));
    }

    #[test]
    fn mark_is_centred_for_every_window_size() {
        for size in [
            vec2(680., 460.),
            vec2(740., 520.),
            vec2(1280., 900.),
            vec2(2400., 1350.),
        ] {
            let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, size));
            assert_eq!(layout.focal.x, size.x / 2.);
            let top = layout.focal.y - FOCAL.y * layout.k;
            let bottom = layout.caption_top + CAPTION_HEIGHT;
            assert!(top >= 0. && bottom <= size.y, "{size:?}");
            assert!((top - (size.y - bottom)).abs() < 1., "{size:?}");
        }
    }

    #[test]
    fn shutter_falls_lands_and_settles() {
        assert_eq!(shutter_drop(0.), 0.);
        assert_eq!(shutter_drop(SHUTTER.0), 0.);
        assert!((shutter_drop(SHUTTER.1) - 1.).abs() < 1e-4);
        let lowest = (0..=40)
            .map(|i| shutter_drop(SHUTTER.1 + i as f32 * SETTLE / 40.))
            .fold(1., f32::min);
        assert!(lowest > 0.9 && lowest < 1.);
        assert!((shutter_drop(SHUTTER.1 + SETTLE) - 1.).abs() < 1e-4);
        assert_eq!(shutter_drop(END), 1.);
    }

    #[test]
    fn the_click_lands_on_the_first_video_before_the_block() {
        let card = Rect::from_min_size(pos2(COLUMNS[0], PANE.top() + CARD_TOP), CARD);
        assert!(card.contains(TARGET) && PANE.contains_rect(card));
        assert!(POINTER.1 <= CLICK && CLICK < SHUTTER.0);
        assert!(PANE.contains(FOCAL) && (FOCAL.y - PANE.center().y).abs() < 0.5);
        assert!(SIGN_RADIUS * 2. < PANE.height());
    }

    /// Renders the intro with the production CPU rasterizer into PNG frames, for review:
    /// `SPLASH_FRAMES_DIR=... cargo test --release -- --ignored render_frames`.
    #[test]
    #[ignore]
    fn render_frames() {
        use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
        let Some(dir) = std::env::var_os("SPLASH_FRAMES_DIR").map(std::path::PathBuf::from) else {
            return;
        };
        let scale: f32 = std::env::var("SPLASH_SCALE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.5);
        let size = vec2(740., 520.);
        let (width, height) = ((size.x * scale) as usize, (size.y * scale) as usize);
        for theme in [Theme::Dark, Theme::Light] {
            let name = if theme == Theme::Dark {
                "dark"
            } else {
                "light"
            };
            std::fs::create_dir_all(dir.join(name)).unwrap();
            let ctx = egui::Context::default();
            let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
            let mut splash = Splash::new(true, theme);
            let start = Instant::now();
            let window = Palette::new(theme).window.alpha(1.).to_array();
            let mut pixels = vec![[0u8; 4]; width * height];
            let mut costs = vec![];
            for frame in 0..=(END / 16.667) as usize + 4 {
                let began = Instant::now();
                let at = start + Duration::from_micros(frame as u64 * FRAME_MICROS);
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                input
                    .viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(scale);
                let output = ctx.run(input, |ctx| {
                    let _ = splash.paint_at(ctx, "Less distraction. More intention.", at);
                });
                splash.presented(at);
                let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                pixels.fill(window);
                renderer.render(
                    &mut BufferMutRef::new(&mut pixels, width, height),
                    &primitives,
                    &output.textures_delta,
                    output.pixels_per_point,
                );
                costs.push(began.elapsed().as_secs_f32() * 1000.);
                let image = image::RgbaImage::from_raw(
                    width as u32,
                    height as u32,
                    pixels.as_flattened().to_vec(),
                )
                .unwrap();
                image
                    .save(dir.join(name).join(format!("{frame:04}.png")))
                    .unwrap();
            }
            let worst = costs.iter().copied().fold(0., f32::max);
            let mean = costs.iter().sum::<f32>() / costs.len() as f32;
            println!("{name}: frame cost mean {mean:.1} ms, worst {worst:.1} ms");
        }
    }
}
