#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub fn channels(self) -> (u8, u8, u8) {
        (
            ((self.0 >> 16) & 0xff) as u8,
            ((self.0 >> 8) & 0xff) as u8,
            (self.0 & 0xff) as u8,
        )
    }

    pub fn relative_luminance(self) -> f32 {
        let channel = |value: u8| {
            let normalized = value as f32 / 255.0;
            if normalized <= 0.03928 {
                normalized / 12.92
            } else {
                ((normalized + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = self.channels();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    pub fn contrast_with(self, other: Color) -> f32 {
        let (lighter, darker) = {
            let a = self.relative_luminance();
            let b = other.relative_luminance();
            if a >= b { (a, b) } else { (b, a) }
        };
        (lighter + 0.05) / (darker + 0.05)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub sidebar: Color,
    pub card: Color,
    pub border: Color,
    pub subtle: Color,
    pub hover: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_hover: Color,
    pub accent_text: Color,
    pub green: Color,
    pub green_soft: Color,
    pub amber: Color,
    pub red: Color,
    pub red_soft: Color,
    pub chip: Color,
    pub pad: Color,
    pub pad_line: Color,
    pub white: Color,
    pub focus: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: Color(0x0E1014),
            sidebar: Color(0x12151B),
            card: Color(0x171B22),
            border: Color(0x272E3A),
            subtle: Color(0x1D222B),
            hover: Color(0x242B36),
            text: Color(0xE8ECF2),
            muted: Color(0x98A2B3),
            accent: Color(0x4C8DFF),
            accent_soft: Color(0x16233A),
            accent_hover: Color(0x6E9FFF),
            accent_text: Color(0x0E1014),
            green: Color(0x45C48C),
            green_soft: Color(0x17352A),
            amber: Color(0xE0A84C),
            red: Color(0xE5645E),
            red_soft: Color(0x2A1516),
            chip: Color(0x1E242E),
            pad: Color(0x11151B),
            pad_line: Color(0x2B3442),
            white: Color(0xFFFFFF),
            focus: Color(0xFFFFFF),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: Color(0xF4F6F9),
            sidebar: Color(0xECEEF3),
            card: Color(0xFFFFFF),
            border: Color(0xDCE0E8),
            subtle: Color(0xEEF1F5),
            hover: Color(0xE7EBF2),
            text: Color(0x1B1F27),
            muted: Color(0x667085),
            accent: Color(0x1D4FC4),
            accent_soft: Color(0xE3ECFD),
            accent_hover: Color(0x1846B0),
            accent_text: Color(0xFFFFFF),
            green: Color(0x146C50),
            green_soft: Color(0xE2F4EC),
            amber: Color(0x9A6505),
            red: Color(0xC43D36),
            red_soft: Color(0xFCEFEE),
            chip: Color(0xF0F3F7),
            pad: Color(0xF7F8FA),
            pad_line: Color(0xD5DAE3),
            white: Color(0xFFFFFF),
            focus: Color(0x1D4FC4),
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            bg: Color(0x000000),
            sidebar: Color(0x000000),
            card: Color(0x000000),
            border: Color(0xFFFF00),
            subtle: Color(0x000000),
            hover: Color(0x1F1F1F),
            text: Color(0xFFFFFF),
            muted: Color(0xFFFF00),
            accent: Color(0x00FFFF),
            accent_soft: Color(0x000000),
            accent_hover: Color(0x66FFFF),
            accent_text: Color(0x000000),
            green: Color(0x00FF00),
            green_soft: Color(0x000000),
            amber: Color(0xFFFF00),
            red: Color(0xFF6B6B),
            red_soft: Color(0x000000),
            chip: Color(0x000000),
            pad: Color(0x000000),
            pad_line: Color(0xFFFFFF),
            white: Color(0xFFFFFF),
            focus: Color(0x00FFFF),
        }
    }

    pub fn for_state(dark: bool, high_contrast: bool) -> Self {
        if high_contrast {
            Self::high_contrast()
        } else if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn for_theme(dark: bool) -> Self {
        Self::for_state(dark, false)
    }
}

pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const CONTENT_X: f32 = 244.0;
pub const CONTENT_RIGHT_MARGIN: f32 = 20.0;
pub const CARD_GAP: f32 = 12.0;
pub const RIGHT_COLUMN_WIDTH: f32 = 340.0;
pub const PREVIEW_DOCK_WIDTH: f32 = 280.0;
pub const PREVIEW_DOCK_MIN_CLIENT_WIDTH: f32 = 1040.0;
pub const PREVIEW_DOCK_HEIGHT: f32 = 366.0;
pub const CONTENT_TOP: f32 = 104.0;
pub const RADIUS_NONE: f32 = 0.0;
pub const RADIUS_CONTROL: f32 = 2.0;
pub const RADIUS_CARD: f32 = 4.0;
pub const RADIUS_OVERLAY: f32 = 4.0;
pub const RADIUS_DIALOG: f32 = 6.0;
pub const TOGGLE_RADIUS: f32 = 12.0;
pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_EXPAND: f32 = 2.0;
pub const CARD_RADIUS: f32 = RADIUS_CARD;
pub const TYPE_TITLE: f32 = 21.0;
pub const TYPE_CARD: f32 = 14.0;
pub const TYPE_SECTION: f32 = 12.5;
pub const TYPE_BODY: f32 = 11.0;
pub const TYPE_META: f32 = 10.0;
pub const TYPE_META_SMALL: f32 = 9.5;

#[cfg(test)]
mod tests {
    use super::{
        CARD_RADIUS, Palette, RADIUS_CARD, RADIUS_CONTROL, RADIUS_DIALOG, RADIUS_OVERLAY,
        TOGGLE_RADIUS, TYPE_BODY, TYPE_CARD, TYPE_META, TYPE_META_SMALL, TYPE_SECTION, TYPE_TITLE,
    };

    #[test]
    fn geometry_tokens_use_square_windows_scale() {
        const { assert!(RADIUS_CONTROL <= 2.0) };
        const { assert!(RADIUS_CARD <= 4.0) };
        const { assert!(CARD_RADIUS == RADIUS_CARD) };
        const { assert!(RADIUS_OVERLAY == RADIUS_CARD) };
        const { assert!(RADIUS_DIALOG > RADIUS_CARD) };
        const { assert!(RADIUS_DIALOG <= 6.0) };
        const { assert!(TOGGLE_RADIUS >= 12.0) };
    }

    #[test]
    fn typography_tokens_keep_a_compact_windows_scale() {
        const { assert!(TYPE_TITLE > TYPE_CARD) };
        const { assert!(TYPE_CARD > TYPE_SECTION) };
        const { assert!(TYPE_SECTION > TYPE_BODY) };
        const { assert!(TYPE_BODY > TYPE_META) };
        const { assert!(TYPE_META > TYPE_META_SMALL) };
        const { assert!(TYPE_META_SMALL >= 9.5) };
    }

    #[test]
    fn native_ui_palettes_meet_contrast_thresholds() {
        for palette in [Palette::dark(), Palette::light(), Palette::high_contrast()] {
            let pairs = [
                (palette.text, palette.bg),
                (palette.text, palette.card),
                (palette.muted, palette.bg),
                (palette.muted, palette.card),
                (palette.accent, palette.card),
                (palette.accent, palette.accent_soft),
                (palette.accent_text, palette.accent),
                (palette.accent_text, palette.accent_hover),
                (palette.green, palette.card),
                (palette.green, palette.green_soft),
                (palette.amber, palette.card),
                (palette.red, palette.card),
                (palette.red, palette.red_soft),
            ];
            for (foreground, background) in pairs {
                let ratio = foreground.contrast_with(background);
                assert!(
                    ratio >= 4.5,
                    "contrast {ratio:.2} is below AA for {foreground:?} on {background:?}"
                );
            }
        }
    }
}
