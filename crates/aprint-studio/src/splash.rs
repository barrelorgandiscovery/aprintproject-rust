//! Startup splash for APrint Studio, Pierre Louis edition.
//!
//! The picture puts Pierre Louis on the front of the card as the brand and
//! version name, with APrint Studio as the product line. The footer names
//! Patrice Freydiere as the original creator, and this generation: tested
//! and built with AI. It covers the book window on the first frames of a
//! launch, then leaves. A click or Escape closes it sooner.

use std::time::Duration;

use eframe::egui;
use web_time::Instant;

/// Pierre Louis splash: the edition name is the front title.
const JPEG: &[u8] = include_bytes!("../assets/splash.jpg");

/// Same hold as the Java studio: three seconds, then the window is free.
const HOLD: Duration = Duration::from_secs(3);

const TEXTURE: &str = "pierre-louis-splash";

/// One launch of the splash. Tests that never draw a window leave this idle.
pub struct Splash {
    started: Instant,
    texture: Option<egui::TextureHandle>,
    done: bool,
}

impl Splash {
    pub fn start() -> Self {
        Self {
            started: Instant::now(),
            texture: None,
            done: false,
        }
    }

    /// Cover `ui` while the hold is still running. Returns whether the splash
    /// is still on screen.
    pub fn show(&mut self, ui: &mut egui::Ui) -> bool {
        if self.done {
            return false;
        }
        let ctx = ui.ctx().clone();
        if dismiss_requested(&ctx) || self.started.elapsed() >= HOLD {
            self.done = true;
            return false;
        }
        self.ensure_texture(&ctx);
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("pierre-louis-splash"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .movable(false)
            .constrain(false)
            .interactable(true)
            .show(&ctx, |ui| {
                ui.set_min_size(screen.size());
                let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(rect, 0.0, crate::theme::WINDOW);
                if let Some(texture) = &self.texture {
                    let image = fit_image(rect, texture.resolution_vec2());
                    ui.painter().image(
                        texture.id(),
                        image,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    paint_credits(ui, image);
                }
                if response.clicked() {
                    self.done = true;
                }
            });
        if self.done {
            return false;
        }
        let left = HOLD.saturating_sub(self.started.elapsed());
        ctx.request_repaint_after(left);
        true
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        if self.texture.is_some() {
            return;
        }
        let Some(image) = decode(JPEG) else {
            self.done = true;
            return;
        };
        self.texture = Some(ctx.load_texture(TEXTURE, image, egui::TextureOptions::LINEAR));
    }
}

fn dismiss_requested(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input.key_pressed(egui::Key::Escape)
            || input.key_pressed(egui::Key::Enter)
            || input.key_pressed(egui::Key::Space)
    })
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        image.as_raw(),
    ))
}

/// Footer lines on the white band of the 1280×720 card.
fn paint_credits(ui: &egui::Ui, image: egui::Rect) {
    let scale = (image.width() / 1280.0).max(0.55);
    let text = crate::i18n::t();
    let right = image.right() - 28.0 * scale;
    let font = egui::FontId::proportional(15.0 * scale);
    for (label, y) in [
        (text.splash_brand_version, 652.0),
        (text.splash_creator, 674.0),
        (text.splash_generation, 696.0),
    ] {
        ui.painter().text(
            egui::pos2(right, image.top() + image.height() * (y / 720.0)),
            egui::Align2::RIGHT_CENTER,
            label,
            font.clone(),
            crate::theme::TEXT,
        );
    }
}

fn fit_image(screen: egui::Rect, image: egui::Vec2) -> egui::Rect {
    if image.x <= 0.0 || image.y <= 0.0 {
        return screen;
    }
    let scale = (screen.width() / image.x)
        .min(screen.height() / image.y)
        .min(1.0);
    let size = image * scale;
    egui::Rect::from_center_size(screen.center(), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pierre_louis_splash_decodes_to_the_front_card_size() {
        let image = decode(JPEG).expect("splash jpeg");
        assert_eq!(image.resolution(), [1280, 720]);
    }

    #[test]
    fn splash_holds_for_three_seconds() {
        assert_eq!(HOLD, Duration::from_secs(3));
        let splash = Splash::start();
        assert!(!splash.done);
        assert!(splash.started.elapsed() < HOLD);
    }

    #[test]
    fn splash_image_fits_inside_the_window() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
        let fitted = fit_image(screen, egui::vec2(1280.0, 720.0));
        assert_eq!(fitted.size(), egui::vec2(1280.0, 720.0));
        assert_eq!(fitted.center(), screen.center());

        let small = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(356.0, 400.0));
        let fitted = fit_image(small, egui::vec2(1280.0, 720.0));
        assert!(fitted.width() <= small.width() + 0.01);
        assert!(fitted.height() <= small.height() + 0.01);
        assert!((fitted.width() / fitted.height() - 1280.0 / 720.0).abs() < 0.01);
    }
}
