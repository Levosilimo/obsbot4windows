use crate::model::{Hit, RectF, State};
use crate::painter::{Painter, TextAlign, TextStyle};
use crate::theme::{
    Color, FOCUS_RING_EXPAND, FOCUS_RING_WIDTH, Palette, RADIUS_CARD, RADIUS_CONTROL,
};

pub struct View<'a> {
    pub painter: &'a mut dyn Painter,
    pub pal: Palette,
    pub state: &'a mut State,
}

impl<'a> View<'a> {
    pub fn new(painter: &'a mut dyn Painter, state: &'a mut State) -> Self {
        let pal = Palette::for_state(state.dark, state.high_contrast);
        Self {
            painter,
            pal,
            state,
        }
    }

    pub fn fill_round(&mut self, rect: RectF, radius: f32, color: Color) {
        self.painter.fill_round(rect, radius, color);
    }

    pub fn stroke_round(&mut self, rect: RectF, radius: f32, color: Color, width: f32) {
        self.painter.stroke_round(rect, radius, color, width);
    }

    pub fn circle(&mut self, center: (f32, f32), radius: f32, color: Color) {
        self.painter.circle(center, radius, color);
    }

    pub fn ring(&mut self, center: (f32, f32), radius: f32, color: Color, width: f32) {
        self.painter.ring(center, radius, color, width);
    }

    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Color, width: f32) {
        self.painter.line(from, to, color, width);
    }

    pub fn text(
        &mut self,
        rect: RectF,
        value: &str,
        style: TextStyle,
        color: Color,
        align: TextAlign,
    ) {
        let fitted = fit_text_width(self.painter, value, style, rect.w);
        if fitted.is_empty() && !value.is_empty() {
            return;
        }
        self.painter.text(rect, &fitted, style, color, align);
    }

    pub fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        self.painter.measure_text(value, style)
    }

    pub fn preview_frame(&mut self, pixels: &[u8], size: (u32, u32), seq: u64, rect: RectF) {
        self.painter.preview_frame(pixels, size, seq, rect);
    }

    pub fn thumbnail(&mut self, path: &str, rect: RectF) {
        self.painter.thumbnail(path, rect);
    }

    pub fn push_clip(&mut self, rect: RectF) {
        self.painter.push_clip(rect);
    }

    pub fn pop_clip(&mut self) {
        self.painter.pop_clip();
    }

    pub fn hit(&mut self, hit: Hit, rect: RectF) {
        self.state.hits.push((hit, rect));
    }

    pub fn register_hit(&mut self, hit: Hit, rect: RectF) {
        let disabled = self.state.hit_disabled_reason(hit).is_some();
        self.record_a11y(hit, rect, disabled);
        self.focus_ring(hit, rect, RADIUS_CONTROL);
        if !disabled {
            self.hit(hit, rect);
        }
    }

    pub fn a11y_hit(&mut self, hit: Hit, rect: RectF, disabled: bool) {
        self.state.a11y_hits.push((hit, rect, disabled));
    }

    fn record_a11y(&mut self, hit: Hit, rect: RectF, disabled: bool) {
        self.state.a11y_hits.push((hit, rect, disabled));
    }

    pub fn focus_ring(&mut self, hit: Hit, rect: RectF, radius: f32) {
        if self.state.focus == Some(hit) && self.state.focus_visible {
            let ring = RectF::new(
                rect.x - FOCUS_RING_EXPAND,
                rect.y - FOCUS_RING_EXPAND,
                rect.w + FOCUS_RING_EXPAND * 2.0,
                rect.h + FOCUS_RING_EXPAND * 2.0,
            );
            self.stroke_round(ring, radius + 1.0, self.pal.focus, FOCUS_RING_WIDTH);
        }
    }

    pub fn hit_disabled_reason(&self, hit: Hit) -> Option<String> {
        self.state.hit_disabled_reason(hit)
    }

    pub fn is_hover(&self, hit: Hit) -> bool {
        self.state.hover == Some(hit)
    }

    pub fn button(&mut self, hit: Hit, rect: RectF, label: &str, primary: bool) {
        let disabled = self.state.hit_disabled_reason(hit);
        let hovered = !disabled.is_some() && self.is_hover(hit);
        let (bg, border, text) = if disabled.is_some() {
            (self.pal.subtle, self.pal.border, self.pal.muted)
        } else if primary {
            (
                if hovered {
                    self.pal.accent_hover
                } else {
                    self.pal.accent
                },
                self.pal.accent,
                self.pal.accent_text,
            )
        } else {
            (
                if hovered {
                    self.pal.hover
                } else {
                    self.pal.subtle
                },
                self.pal.border,
                self.pal.text,
            )
        };
        self.fill_round(rect, RADIUS_CONTROL, bg);
        if !primary {
            self.stroke_round(rect, RADIUS_CONTROL, border, 1.0);
        }
        let size = if rect.h <= 26.0 { 11.5 } else { 12.5 };
        let top = rect.y + (rect.h - size * 1.45) * 0.5;
        let text_rect = RectF::new(rect.x, top, rect.w, rect.h);
        self.text(
            text_rect,
            label,
            TextStyle::new(size, 600),
            text,
            TextAlign::Center,
        );
        self.record_a11y(hit, rect, disabled.is_some());
        self.focus_ring(hit, rect, RADIUS_CONTROL);
        if disabled.is_none() {
            self.hit(hit, rect);
        }
    }

    pub fn scrolled_button(
        &mut self,
        hit: Hit,
        rect: RectF,
        clip: RectF,
        label: &str,
        primary: bool,
    ) {
        let before = self.state.hits.len();
        let before_a11y = self.state.a11y_hits.len();
        self.button(hit, rect, label, primary);
        if rect.y < clip.y || rect.y + rect.h > clip.y + clip.h {
            self.state.hits.truncate(before);
            self.state.a11y_hits.truncate(before_a11y);
        }
    }

    pub fn pill(&mut self, rect: RectF, label: &str, color: Color, dot: Option<Color>) {
        self.fill_round(rect, RADIUS_CONTROL, self.pal.chip);
        let mut tx = rect.x + 10.0;
        if let Some(dot_color) = dot {
            self.circle((tx + 3.0, rect.y + rect.h * 0.5), 3.0, dot_color);
            tx += 12.0;
        }
        let effective = if dot.is_some() { rect.w - 12.0 } else { rect.w };
        let top = rect.y + (rect.h - 11.0 * 1.45) * 0.5;
        let text_rect = RectF::new(tx, top, effective, rect.h);
        self.text(
            text_rect,
            label,
            TextStyle::new(11.0, 600),
            color,
            TextAlign::Left,
        );
    }

    pub fn card(&mut self, rect: RectF, title: &str, badge: Option<&str>) {
        self.fill_round(rect, RADIUS_CARD, self.pal.card);
        self.stroke_round(rect, RADIUS_CARD, self.pal.border, 1.0);
        self.text(
            RectF::new(rect.x + 16.0, rect.y + 12.0, rect.w - 90.0, 24.0),
            title,
            TextStyle::new(14.5, 650),
            self.pal.text,
            TextAlign::Left,
        );
        if let Some(text) = badge {
            let (measured, _) = self.measure_text(text, TextStyle::new(10.0, 650));
            let bw = (measured + 20.0).max(48.0);
            let badge_rect = RectF::new(rect.x + rect.w - bw - 14.0, rect.y + 13.0, bw, 20.0);
            self.fill_round(badge_rect, RADIUS_CONTROL, self.pal.subtle);
            let hit_rect = RectF::new(badge_rect.x, rect.y + 16.0, bw, 18.0);
            self.text(
                hit_rect,
                text,
                TextStyle::new(10.0, 650),
                self.pal.muted,
                TextAlign::Center,
            );
        }
    }
}

fn fit_text_width(
    painter: &mut dyn Painter,
    value: &str,
    style: TextStyle,
    max_width: f32,
) -> String {
    if value.is_empty() {
        return String::new();
    }
    if max_width <= 0.0 {
        return String::new();
    }
    let (width, _) = painter.measure_text(value, style);
    if width <= max_width {
        return value.to_string();
    }
    let ellipsis = "\u{2026}";
    let chars: Vec<(usize, char)> = value.char_indices().collect();
    let (ellipsis_width, _) = painter.measure_text(ellipsis, style);
    if ellipsis_width > max_width {
        return String::new();
    }
    let mut low = 0usize;
    let mut high = chars.len().saturating_sub(1);
    let mut best = String::new();
    while low <= high {
        let mid = low + (high - low) / 2;
        let end = chars
            .get(mid)
            .map(|(index, _)| *index)
            .unwrap_or(value.len());
        let candidate = format!("{}{}", &value[..end], ellipsis);
        let (candidate_width, _) = painter.measure_text(&candidate, style);
        if candidate_width <= max_width {
            best = candidate;
            low = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            high = mid - 1;
        }
    }
    best
}
