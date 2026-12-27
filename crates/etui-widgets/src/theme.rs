//! Theme tokens used by built-in widgets.

use etui_core::color::Color;
use etui_render::text::TextStyle;

/// Colors and metrics for built-in widgets.
///
/// Applications can replace a theme wholesale, keep separate light and dark
/// instances, and derive custom themes from either. A token-based style system
/// will extend this without changing the widget tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Window background.
    pub background: Color,
    /// Control and panel surface.
    pub surface: Color,
    /// Primary text.
    pub text: Color,
    /// Secondary text.
    pub muted_text: Color,
    /// Accent color for selection, focus and primary buttons.
    pub accent: Color,
    /// Text drawn on the accent color.
    pub accent_text: Color,
    /// Borders and separators.
    pub border: Color,
    /// Base font size in logical pixels.
    pub font_size: f32,
    /// Base line height in logical pixels.
    pub line_height: f32,
    /// Default gap between elements.
    pub spacing: f32,
    /// Default corner radius.
    pub radius: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// The default light theme.
    #[must_use]
    pub fn light() -> Self {
        Self {
            background: Color::rgb(243, 244, 246),
            surface: Color::WHITE,
            text: Color::rgb(31, 41, 55),
            muted_text: Color::rgb(107, 114, 128),
            accent: Color::rgb(37, 99, 235),
            accent_text: Color::WHITE,
            border: Color::rgb(209, 213, 219),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 4.0,
        }
    }

    /// The default dark theme.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            background: Color::rgb(17, 24, 39),
            surface: Color::rgb(31, 41, 55),
            text: Color::rgb(249, 250, 251),
            muted_text: Color::rgb(156, 163, 175),
            accent: Color::rgb(96, 165, 250),
            accent_text: Color::rgb(17, 24, 39),
            border: Color::rgb(55, 65, 81),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 4.0,
        }
    }

    /// The base text style.
    #[must_use]
    pub fn text_style(&self) -> TextStyle {
        TextStyle::new(self.font_size)
            .with_color(self.text)
            .with_line_height(self.line_height)
    }

    /// A secondary text style.
    #[must_use]
    pub fn muted_text_style(&self) -> TextStyle {
        self.text_style().with_color(self.muted_text)
    }

    /// Material-inspired light theme.
    #[must_use]
    pub fn material_light() -> Self {
        Self {
            background: Color::rgb(250, 248, 255),
            surface: Color::rgb(255, 255, 255),
            text: Color::rgb(28, 27, 31),
            muted_text: Color::rgb(73, 69, 79),
            accent: Color::rgb(103, 80, 164),
            accent_text: Color::WHITE,
            border: Color::rgb(202, 196, 208),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 8.0,
        }
    }

    /// Material-inspired dark theme.
    #[must_use]
    pub fn material_dark() -> Self {
        Self {
            background: Color::rgb(28, 27, 31),
            surface: Color::rgb(44, 44, 48),
            text: Color::rgb(230, 225, 229),
            muted_text: Color::rgb(202, 196, 208),
            accent: Color::rgb(208, 188, 255),
            accent_text: Color::rgb(56, 30, 114),
            border: Color::rgb(73, 69, 79),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 8.0,
        }
    }

    /// Cupertino-inspired light theme.
    #[must_use]
    pub fn cupertino_light() -> Self {
        Self {
            background: Color::rgb(242, 242, 247),
            surface: Color::WHITE,
            text: Color::rgb(28, 28, 30),
            muted_text: Color::rgb(142, 142, 147),
            accent: Color::rgb(0, 122, 255),
            accent_text: Color::WHITE,
            border: Color::rgb(209, 209, 214),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 10.0,
        }
    }

    /// Cupertino-inspired dark theme.
    #[must_use]
    pub fn cupertino_dark() -> Self {
        Self {
            background: Color::rgb(28, 28, 30),
            surface: Color::rgb(44, 44, 46),
            text: Color::rgb(242, 242, 247),
            muted_text: Color::rgb(142, 142, 147),
            accent: Color::rgb(10, 132, 255),
            accent_text: Color::WHITE,
            border: Color::rgb(72, 72, 74),
            font_size: 14.0,
            line_height: 20.0,
            spacing: 8.0,
            radius: 10.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_expose_text_styles() {
        let light = Theme::light();
        assert_eq!(light.text_style().size, light.font_size);
        assert_eq!(light.muted_text_style().color, light.muted_text);
        assert_ne!(Theme::dark().background, light.background);
    }

    #[test]
    fn material_and_cupertino_presets_differ() {
        let m = Theme::material_light();
        let c = Theme::cupertino_light();
        assert_ne!(m.accent, c.accent);
        assert_ne!(m.radius, c.radius);
        assert_ne!(Theme::material_dark().background, Theme::material_light().background);
        assert_ne!(Theme::cupertino_dark().background, Theme::cupertino_light().background);
    }
}
