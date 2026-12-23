//! Studio chrome. Tokens and install live in `aprint-theme`.
//!
//! Panels read these roles. The book canvas keeps its own ink.

pub use aprint_theme::{
    floating, section_title, sidebar_heading, status_text, toolbar_visuals, ACCENT, ERROR_PLATE,
    FIELD, PANEL, RADIUS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, STROKE, TEXT, WINDOW, WORKSPACE,
};

/// Loads Inter, the light theme, Phosphor, and the score face.
pub fn install(ctx: &eframe::egui::Context) {
    aprint_theme::install(ctx);
    crate::icons::install(ctx);
    crate::score_symbols::install(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_theme::{apply, title_frame, visuals, ERROR, SPACE_XL};

    #[test]
    fn spacing_scale_is_the_steps() {
        assert_eq!(
            [SPACE_XS, SPACE_SM, SPACE_MD, SPACE_LG, SPACE_XL],
            [4, 8, 12, 16, 24]
        );
    }

    #[test]
    fn visuals_are_the_light_theme() {
        let visuals = visuals();
        assert!(!visuals.dark_mode);
        assert!(visuals.button_frame);
        assert!(visuals.interact_cursor.is_none());
        assert_eq!(visuals.panel_fill, PANEL);
        assert_eq!(visuals.window_fill, WINDOW);
        assert_eq!(visuals.error_fg_color, ERROR);
        assert_eq!(visuals.selection.stroke.color, ACCENT);
        assert_eq!(visuals.widgets.inactive.expansion, 0.0);
        assert!(!visuals.grid.striped);
    }

    #[test]
    fn scroll_edges_are_not_faded() {
        let mut style = eframe::egui::Style::default();
        apply(&mut style);
        assert_eq!(style.spacing.scroll.fade.strength, 0.0);
    }

    #[test]
    fn title_bar_is_shorter_than_the_window_body() {
        let mut style = eframe::egui::Style {
            visuals: visuals(),
            ..Default::default()
        };
        apply(&mut style);
        let title = title_frame(&style);
        let body = eframe::egui::Frame::window(&style);
        assert_eq!(title.inner_margin.top, SPACE_XS);
        assert_eq!(title.inner_margin.bottom, SPACE_XS);
        assert_eq!(title.inner_margin.left, SPACE_MD);
        assert_eq!(title.inner_margin.right, SPACE_MD);
        assert!(title.inner_margin.top < body.inner_margin.top);
        assert_eq!(title.fill, body.fill);
    }
}
