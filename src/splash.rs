//'! Browser tabs are blocked, leaving a focused workspace that opens into the application.
use egui::{Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use std::time::{Duration, Instant};
use website_blocker::i18n::Theme;

const INK: Color32 = Color32::from_rgb(240, 244, 252);
const MUTED: Color32 = Color32::from_rgb(185, 201, 231);
const BACKDROP: Color32 = Color32::from_rgb(6, 8, 18);
const CHROME: Color32 = Color32::from_rgb(27, 35, 54);
const EDGE: Color32 = Color32::from_rgb(98, 115, 150);
const FOCUS: Color32 = Color32::from_rgb(161, 197, 250);
const BLOCKED: Color32 = Color32::from_rgb(247, 185, 155);
const DURATION: Duration = Duration::from_millis(1930);
const FRAME_MICROS: u64 = 16_667;
const STATIC_TIME: f32 = 1.14;
const FULL_UV: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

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
            Self::Opening | Self::Reduced => 0,
            Self::Reveal => 620,
            Self::Handoff => 1680,
        })
    }
}

pub struct Artwork {
    stage: ColorImage,
    pages: ColorImage,
}

pub fn artwork(theme: Theme) -> Option<Artwork> {
    fn decode(bytes: &[u8]) -> Option<ColorImage> {
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .ok()?
            .into_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
    }
    Some(Artwork {
        stage: decode(match theme {
            Theme::Light => include_bytes!("../assets/splash-stage-light.png"),
            Theme::Dark => include_bytes!("../assets/splash-stage.png"),
        })?,
        pages: decode(include_bytes!("../assets/splash-art.png"))?,
    })
}

pub struct Splash {
    presented_at: Option<Instant>,
    animate: bool,
    theme: Theme,
    stage: Option<TextureHandle>,
    pages: Option<TextureHandle>,
}

impl Splash {
    pub fn new(ctx: &egui::Context, animate: bool, theme: Theme, artwork: Option<Artwork>) -> Self {
        let (stage, pages) = artwork.map_or((None, None), |art| {
            let options = egui::TextureOptions::LINEAR;
            (
                Some(ctx.load_texture("launch_stage", art.stage, options)),
                Some(ctx.load_texture("launch_pages", art.pages, options)),
            )
        });
        Self {
            presented_at: None,
            animate,
            theme,
            stage,
            pages,
        }
    }

    pub fn presented(&mut self, now: Instant) {
        self.presented_at.get_or_insert(now);
    }

    pub fn next_frame(&self, now: Instant) -> Option<Instant> {
        self.presented_at.map(|first| {
            if self.animate {
                // Schedule against the first presentation, keeping raster time out of the cadence.
                let elapsed = now.saturating_duration_since(first).as_micros() as u64;
                let next = (elapsed / FRAME_MICROS + 1) * FRAME_MICROS;
                first + Duration::from_micros(next).min(DURATION)
            } else {
                now
            }
        })
    }

    pub fn paint(&self, ctx: &egui::Context, tagline: &str) -> Option<Duration> {
        let elapsed = self.presented_at.map_or(Duration::ZERO, |at| at.elapsed());
        if (!self.animate && self.presented_at.is_some()) || elapsed >= DURATION {
            return None;
        }
        let seconds = if self.animate {
            elapsed.as_secs_f32()
        } else {
            STATIC_TIME
        };
        self.scene(ctx, tagline, seconds);
        Some(elapsed)
    }

    fn scene(&self, ctx: &egui::Context, tagline: &str, seconds: f32) {
        let rect = ctx.content_rect();
        let at = |x, y| rect.left_top() + rect.size() * Vec2::new(x, y);
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("launch_splash"),
            ))
            .with_clip_rect(rect);

        let arrive = phase(seconds, 0.0, 0.29);
        let select = phase(seconds, 0.21, 0.47);
        let block = phase(seconds, 0.39, 0.63);
        let close = phase(seconds, 0.66, 1.04);
        let expand = phase(seconds, 0.72, 1.28);
        let open = phase(seconds, 1.28, 1.83);
        let reveal = phase(seconds, 1.50, DURATION.as_secs_f32());
        let background_opacity = 1.0 - reveal;
        let (sky_fill, title, caption) = match self.theme {
            Theme::Dark => (BACKDROP, INK, MUTED),
            Theme::Light => (
                Color32::from_rgb(226, 233, 248),
                Color32::from_rgb(29, 46, 77),
                Color32::from_rgb(64, 82, 116),
            ),
        };
        let floor = Rect::from_min_max(at(0.0, 0.545), rect.right_bottom());
        if let Some(stage) = &self.stage {
            let sky = Rect::from_min_max(rect.left_top(), Pos2::new(rect.right(), floor.top()));
            painter.rect_filled(sky, 0.0, tint(sky_fill, background_opacity));
            painter.image(
                stage.id(),
                floor,
                FULL_UV,
                tint(Color32::WHITE, background_opacity),
            );
        } else {
            painter.rect_filled(rect, 0.0, tint(sky_fill, background_opacity));
        }

        let brand = (1.0 - phase(seconds, 1.20, 1.48)) * background_opacity;
        if brand > 0.0 {
            painter.text(
                at(0.5, 0.115),
                Align2::CENTER_CENTER,
                "WebsiteBlocker",
                FontId::proportional(27.0),
                tint(title, brand),
            );
            painter.text(
                at(0.5, 0.167),
                Align2::CENTER_CENTER,
                tagline,
                FontId::proportional(15.0),
                tint(caption, brand),
            );
        }

        for (page, direction) in [(Page::Watch, -1.0), (Page::Shop, 1.0)] {
            if close < 1.0 {
                let x = 0.50 + direction * (0.30 + arrive * 0.014 + select * 0.006 + close * 0.30);
                let y = 0.59 - arrive * 0.03 + direction * 0.035 + close * 0.19;
                let size = rect.size() * Vec2::new(0.32, 0.45) * (1.0 - close * 0.29);
                let pane = Rect::from_center_size(at(x, y), size);
                let opacity = 1.0 - phase(seconds, 0.80, 1.04);
                page.paint(&painter, self.pages.as_ref(), pane, opacity, 0.0, 10.0);
                if block > 0.0 {
                    blocked(&painter, pane.shrink(4.0), block, opacity);
                }
            }
        }

        let selected = Rect::from_center_size(
            at(
                0.5 - 0.021 * (1.0 - select),
                0.565 - 0.020 * arrive - 0.052 * expand - 0.003 * open,
            ),
            rect.size()
                * Vec2::new(
                    0.37 + 0.24 * expand + 0.44 * open,
                    0.49 + 0.19 * expand + 0.42 * open,
                ),
        );
        let card_opacity = 1.0 - phase(seconds, 1.53, 1.87);
        if card_opacity > 0.0 {
            let corners = 11.0 * (1.0 - open);
            Page::Work.paint(
                &painter,
                self.pages.as_ref(),
                selected,
                card_opacity,
                select,
                corners,
            );
            let lock = phase(seconds, 0.85, 1.12);
            let lock_opacity = phase(seconds, 0.73, 1.01) * (1.0 - phase(seconds, 1.27, 1.53));
            if lock_opacity > 0.0 {
                let center = selected.center() + Vec2::new(0.0, 12.0);
                lock_mark(&painter, center, lock, lock_opacity);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Page {
    Watch,
    Work,
    Shop,
}

impl Page {
    fn paint(
        self,
        painter: &Painter,
        atlas: Option<&TextureHandle>,
        pane: Rect,
        opacity: f32,
        selected: f32,
        corners: f32,
    ) {
        let (index, address, marker) = match self {
            Self::Watch => (0, "watch.example", BLOCKED),
            Self::Work => (1, "work.example", FOCUS),
            Self::Shop => (2, "shop.example", Color32::from_rgb(211, 186, 239)),
        };
        painter.rect_filled(
            pane.translate(Vec2::new(0.0, 7.0)).expand(4.0),
            corners + 4.0,
            tint(BACKDROP, opacity * 0.60),
        );
        painter.rect_filled(pane, corners, tint(CHROME, opacity));
        let header = 36.0_f32.min(pane.height() * 0.24);
        let inset = 5.0;
        let photo = Rect::from_min_max(
            pane.left_top() + Vec2::new(inset, header),
            pane.right_bottom() - Vec2::splat(inset),
        );
        let page_uv = Rect::from_min_max(
            Pos2::new((index as f32 * 310.0 + 1.0) / 930.0, 0.0),
            Pos2::new(((index + 1) as f32 * 310.0 - 1.0) / 930.0, 1.0),
        );
        if let Some(atlas) = atlas {
            painter.image(
                atlas.id(),
                photo,
                cover_uv(photo, page_uv, 308.0 / 205.0),
                tint(Color32::WHITE, opacity),
            );
        } else {
            painter.rect_filled(photo, 3.0, tint(marker, 0.27 * opacity));
        }
        let chrome = pane.left_top() + Vec2::new(15.0, header * 0.5 + 0.5);
        painter.circle_filled(chrome, 3.4, tint(marker, opacity));
        painter.text(
            chrome + Vec2::new(11.0, 0.0),
            Align2::LEFT_CENTER,
            address,
            FontId::proportional(13.0),
            tint(INK, opacity),
        );
        let x = pane.right_top() + Vec2::new(-16.0, header * 0.5);
        for slope in [-1.0, 1.0] {
            let arm = Vec2::new(3.2, slope * 3.2);
            painter.line_segment(
                [x - arm, x + arm],
                Stroke::new(1.25_f32, tint(MUTED, opacity)),
            );
        }
        painter.rect_stroke(
            pane,
            corners,
            Stroke::new(
                1.1 + 1.6 * selected,
                tint(mix(EDGE, FOCUS, selected), opacity),
            ),
            egui::StrokeKind::Inside,
        );
    }
}

fn phase(time: f32, start: f32, end: f32) -> f32 {
    let t = ((time - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tint(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity)
}

fn mix(from: Color32, to: Color32, fraction: f32) -> Color32 {
    let channel = |a: u8, b: u8| egui::lerp(a as f32..=b as f32, fraction) as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

fn cover_uv(bounds: Rect, uv: Rect, aspect: f32) -> Rect {
    let target = bounds.aspect_ratio();
    Rect::from_center_size(
        uv.center(),
        uv.size() * Vec2::new((target / aspect).min(1.0), (aspect / target).min(1.0)),
    )
}

fn blocked(painter: &Painter, area: Rect, amount: f32, opacity: f32) {
    let center = area.center() + Vec2::new(0.0, 15.0);
    let alpha = amount * opacity;
    let overlay = painter.with_clip_rect(area);
    overlay.rect_filled(area, 5.0, tint(BACKDROP, 0.35 * alpha));
    let radius = 23.0 + 9.0 * amount;
    let color = tint(BLOCKED, alpha);
    overlay.circle_filled(center, radius, tint(BACKDROP, 0.87 * alpha));
    overlay.circle_stroke(center, radius - 4.0, Stroke::new(2.7_f32, color));
    let slash = Vec2::new(0.64, -0.64) * (radius - 4.0) * amount;
    overlay.line_segment(
        [center - slash, center + slash],
        Stroke::new(2.7_f32, color),
    );
}

fn lock_mark(painter: &Painter, center: Pos2, closed: f32, opacity: f32) {
    let line = Stroke::new(2.8_f32, tint(FOCUS, opacity));
    let radius = 35.0 + 4.0 * closed;
    painter.circle_filled(center, radius, tint(BACKDROP, 0.89 * opacity));
    painter.circle_stroke(center, radius, line);
    let upper = center - Vec2::new(0.0, 4.0);
    let lift = Vec2::new(0.0, -6.0 * (1.0 - closed));
    let shackle = [
        upper + Vec2::new(-9.0, 5.0),
        upper + Vec2::new(-9.0, -5.0) + lift,
        upper + Vec2::new(-5.5, -12.0) + lift,
        upper + Vec2::new(5.5, -12.0) + lift,
        upper + Vec2::new(9.0, -5.0) + lift,
        upper + Vec2::new(9.0, 5.0) + lift,
    ];
    painter.add(egui::Shape::line(shackle.to_vec(), line));
    let body = Rect::from_center_size(center + Vec2::new(0.0, 7.0), Vec2::new(26.0, 20.0));
    painter.rect_filled(body, 3.5, tint(FOCUS, opacity));
    painter.circle_filled(body.center(), 2.6, tint(BACKDROP, opacity));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_artwork_decodes() {
        for theme in [Theme::Light, Theme::Dark] {
            let art = artwork(theme).expect("embedded splash artwork decodes");
            assert_eq!(art.stage.size, [740, 237]);
            assert_eq!(art.pages.size, [930, 205]);
        }
    }

    #[test]
    fn first_frame_waits_for_presentation() {
        let ctx = egui::Context::default();
        for animate in [false, true] {
            let mut splash = Splash::new(&ctx, animate, Theme::Dark, None);
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    assert_eq!(splash.paint(ctx, "Focus"), Some(Duration::ZERO));
                });
            }
            splash.presented(Instant::now() - DURATION);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                assert!(splash.paint(ctx, "Focus").is_none());
            });
        }
    }
}
