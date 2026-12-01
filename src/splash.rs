//! The desktop launch composition and its bounded three-part timeline.
use crate::ui_motion::ACCENT;
use egui::{Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use std::time::{Duration, Instant};

const INK: Color32 = Color32::from_rgb(240, 244, 252);
const MUTED: Color32 = Color32::from_rgb(175, 192, 220);
const BACKDROP: Color32 = Color32::from_rgb(19, 26, 44);
const SURFACE: Color32 = Color32::from_rgb(22, 32, 54);
const RAIL: Color32 = Color32::from_rgb(135, 165, 221);
const GLINT: Color32 = Color32::from_rgb(224, 172, 110);
const DURATION: Duration = Duration::from_millis(1280);
const FRAME_INTERVAL: Duration = Duration::from_millis(33);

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
            Self::Reveal => 720,
            Self::Handoff => 1100,
        })
    }
}

pub fn artwork() -> Option<ColorImage> {
    let image = image::load_from_memory_with_format(
        include_bytes!("../assets/splash-art.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

pub struct Splash {
    started: Option<(u64, Instant)>,
    animate: bool,
    artwork: Option<TextureHandle>,
}

impl Splash {
    pub fn new(ctx: &egui::Context, animate: bool, artwork: Option<ColorImage>) -> Self {
        Self {
            started: None,
            animate,
            artwork: artwork
                .map(|image| ctx.load_texture("launch_art", image, egui::TextureOptions::LINEAR)),
        }
    }

    pub fn paint(&mut self, ctx: &egui::Context, tagline: &str) -> Option<Duration> {
        // The composition has no widgets. The first input dismisses it and goes to the main UI.
        if ctx.input(|input| {
            input.pointer.any_pressed()
                || input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key { pressed: true, .. }
                            | egui::Event::Touch {
                                phase: egui::TouchPhase::Start,
                                ..
                            }
                    )
                })
        }) {
            return None;
        }
        let frame = ctx.cumulative_frame_nr();
        let (first, started) = *self.started.get_or_insert_with(|| (frame, Instant::now()));
        let elapsed = if frame == first {
            Duration::ZERO
        } else {
            started.elapsed()
        };
        if (!self.animate && frame != first) || elapsed >= DURATION {
            return None;
        }
        let seconds = if self.animate {
            ctx.request_repaint_after(FRAME_INTERVAL);
            elapsed.as_secs_f32()
        } else {
            ctx.request_repaint();
            0.82
        };
        self.scene(ctx, tagline, seconds);
        Some(elapsed)
    }

    fn scene(&self, ctx: &egui::Context, tagline: &str, seconds: f32) {
        let rect = ctx.content_rect();
        let opening = phase(seconds, 0.0, 0.42);
        let focus = phase(seconds, 0.28, 0.85);
        let handoff = phase(seconds, 0.90, DURATION.as_secs_f32());
        // A shutter follows the focus sweep and uncovers the already interactive workspace.
        let edge = rect.left() + rect.width() * handoff;
        let clip = Rect::from_min_max(Pos2::new(edge, rect.top()), rect.right_bottom());
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("launch_splash"),
            ))
            .with_clip_rect(clip);
        painter.rect_filled(rect, 0.0, BACKDROP);
        let drift = Vec2::new(rect.width() * handoff * 0.13, 0.0);
        let left = Pos2::new(rect.left() + rect.width() * 0.061, rect.center().y - 66.0) + drift;
        brand(&painter, left, tagline, rect.width() * 0.41);

        let side = (rect.width() * 0.48).min(rect.height() * 0.83);
        let center = Pos2::new(rect.left() + rect.width() * 0.72, rect.center().y) + drift;
        let panel = Rect::from_center_size(center, Vec2::splat(side));
        painter.rect_filled(panel, 0.0, SURFACE);
        let aperture =
            Rect::from_center_size(center, Vec2::new(side * (0.73 + 0.27 * opening), side));
        let view = painter.with_clip_rect(aperture);
        if let Some(artwork) = &self.artwork {
            let image = Rect::from_center_size(
                center + Vec2::new((1.0 - opening) * 14.0, 0.0),
                Vec2::splat(side * (1.09 - opening * 0.09)),
            );
            view.image(
                artwork.id(),
                image,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            panel,
            0.0,
            Stroke::new(1.0_f32, RAIL.gamma_multiply(0.25)),
            egui::StrokeKind::Inside,
        );
        optics(&painter.with_clip_rect(panel), panel, focus, seconds);

        if handoff > 0.0 {
            painter.vline(
                edge + 1.0,
                rect.y_range(),
                Stroke::new(2.0_f32, RAIL.gamma_multiply(0.58)),
            );
        }
    }
}

fn phase(time: f32, start: f32, end: f32) -> f32 {
    let t = ((time - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn brand(painter: &Painter, position: Pos2, tagline: &str, width: f32) {
    let mark = position + Vec2::new(21.0, 0.0);
    painter.rect_filled(Rect::from_center_size(mark, Vec2::splat(42.0)), 9.0, ACCENT);
    for (radius, fill) in [
        (16.0, INK),
        (13.0, ACCENT),
        (9.5, INK),
        (7.0, ACCENT),
        (3.0, INK),
    ] {
        painter.circle_filled(mark, radius, fill);
    }
    painter.text(
        position + Vec2::new(0.0, 42.0),
        Align2::LEFT_TOP,
        "WebsiteBlocker",
        FontId::proportional(35.0),
        INK,
    );
    let label = painter.layout(tagline.into(), FontId::proportional(17.0), MUTED, width);
    painter.galley(position + Vec2::new(0.0, 93.0), label, MUTED);
}

fn optics(painter: &Painter, panel: Rect, focus: f32, seconds: f32) {
    let target = panel.left_top() + panel.size() * Vec2::new(0.54, 0.51);
    let radius = panel.width() * (0.40 - 0.105 * focus);
    let stroke = Stroke::new(1.5_f32, RAIL.gamma_multiply(0.55 + focus * 0.33));
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = target + Vec2::new(x, y) * radius;
        painter.line_segment([corner, corner - Vec2::new(x * 13.0, 0.0)], stroke);
        painter.line_segment([corner, corner - Vec2::new(0.0, y * 13.0)], stroke);
    }
    let sweep = phase(seconds, 0.23, 0.72);
    if (0.0..1.0).contains(&sweep) && sweep > 0.0 {
        let x = panel.left() + panel.width() * sweep;
        let alpha = (sweep * std::f32::consts::PI).sin();
        painter.vline(
            x,
            panel.y_range().shrink(16.0),
            Stroke::new(1.25_f32, RAIL.gamma_multiply(alpha * 0.70)),
        );
    }
    painter.circle_filled(
        target + Vec2::new(radius, -radius),
        3.2 * focus,
        GLINT.gamma_multiply(focus),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_artwork_decodes() {
        let art = artwork().expect("embedded splash artwork decodes");
        assert_eq!(art.size[0], art.size[1]);
        assert!(art.size[0] >= 350 && art.size[0] <= 600);
    }

    #[test]
    fn reduced_motion_keeps_one_static_frame_across_layout_passes() {
        let ctx = egui::Context::default();
        let mut splash = Splash::new(&ctx, false, None);
        let mut passes = 0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            passes += 1;
            assert_eq!(splash.paint(ctx, "Focus"), Some(Duration::ZERO));
            if ctx.current_pass_index() == 0 {
                ctx.request_discard("exercise another layout pass");
            }
        });
        assert_eq!(passes, 2);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(splash.paint(ctx, "Focus").is_none())
        });
    }

    #[test]
    fn input_dismisses_without_waiting_for_the_timeline() {
        for event in [
            egui::Event::PointerButton {
                pos: Pos2::new(40.0, 40.0),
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
                pos: Pos2::new(40.0, 40.0),
                force: None,
            },
        ] {
            let ctx = egui::Context::default();
            let mut splash = Splash::new(&ctx, true, None);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                assert!(splash.paint(ctx, "Focus").is_some())
            });
            let input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| assert!(splash.paint(ctx, "Focus").is_none()));
        }
    }
}
