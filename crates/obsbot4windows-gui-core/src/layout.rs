use crate::model::RectF;
use crate::theme::{
    CARD_GAP, CONTENT_RIGHT_MARGIN, CONTENT_X, PREVIEW_DOCK_HEIGHT, PREVIEW_DOCK_MIN_CLIENT_WIDTH,
    PREVIEW_DOCK_WIDTH,
};

fn estimate_mode_rows(modes: &[String], card_w: f32) -> usize {
    if modes.is_empty() {
        return 1;
    }
    let avail = (card_w - 128.0).max(40.0);
    let mut cursor = 0.0_f32;
    let mut rows = 1_usize;
    for mode in modes {
        let name = mode.replace('_', " ");
        let width = name.chars().count() as f32 * 8.0 + 10.0;
        if cursor > 0.0 && cursor + width > avail {
            rows += 1;
            cursor = 0.0;
        }
        cursor += width + 4.0;
    }
    rows
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub health: RectF,
    pub quick: RectF,
    pub settings: RectF,
    pub strip: RectF,
    pub content: RectF,
    pub preview_dock: Option<RectF>,
    pub header_actions: [RectF; 4],
    pub content_w: f32,
    pub client_h: f32,
    pub content_h: f32,
    pub stacked: bool,
}

impl Layout {
    pub fn for_client(client_w: f32, client_h: f32) -> Self {
        Self::for_modes(client_w, client_h, &[])
    }

    pub fn for_modes(client_w: f32, client_h: f32, modes: &[String]) -> Self {
        Self::for_modes_health(client_w, client_h, modes, 216.0, None)
    }

    fn for_modes_health(
        client_w: f32,
        client_h: f32,
        modes: &[String],
        health_h: f32,
        dock_w: Option<f32>,
    ) -> Self {
        let dock_reserved = dock_w.map(|width| width + CARD_GAP).unwrap_or(0.0);
        let content_w = (client_w - CONTENT_X - CONTENT_RIGHT_MARGIN - dock_reserved).max(200.0);
        let preview_dock = dock_w.map(|width| {
            RectF::new(
                CONTENT_X + content_w + CARD_GAP,
                12.0,
                width,
                PREVIEW_DOCK_HEIGHT.min((client_h - 24.0).max(200.0)),
            )
        });
        let single_row = content_w >= 620.0;
        let strip_y = if single_row { 50.0 } else { 114.0 };
        let content_top = if single_row { 104.0 } else { 168.0 };
        let strip = RectF::new(CONTENT_X, strip_y, content_w, 42.0);
        let header_actions = if single_row {
            [
                RectF::new(CONTENT_X + content_w - 512.0, 14.0, 148.0, 28.0),
                RectF::new(CONTENT_X + content_w - 356.0, 14.0, 130.0, 28.0),
                RectF::new(CONTENT_X + content_w - 216.0, 14.0, 104.0, 28.0),
                RectF::new(CONTENT_X + content_w - 102.0, 14.0, 102.0, 28.0),
            ]
        } else {
            let column_w = ((content_w - 8.0) / 2.0).max(80.0);
            [
                RectF::new(CONTENT_X, 46.0, column_w, 28.0),
                RectF::new(CONTENT_X + column_w + 8.0, 46.0, column_w, 28.0),
                RectF::new(CONTENT_X, 78.0, column_w, 28.0),
                RectF::new(CONTENT_X + column_w + 8.0, 78.0, column_w, 28.0),
            ]
        };
        let settings_h = 226.0;
        let quick_rows = estimate_mode_rows(modes, content_w);
        let quick_base = if content_w < 560.0 { 180.0 } else { 146.0 };
        let quick_h = quick_base + quick_rows.saturating_sub(2) as f32 * 28.0;
        let quick_y = content_top + health_h + CARD_GAP;
        let settings_y = quick_y + quick_h + CARD_GAP;
        let content_h = (settings_y + settings_h - content_top) + CONTENT_RIGHT_MARGIN;
        let content_viewport_h = (client_h - content_top - CONTENT_RIGHT_MARGIN).max(0.0);
        Self {
            health: RectF::new(CONTENT_X, content_top, content_w, health_h),
            quick: RectF::new(CONTENT_X, quick_y, content_w, quick_h),
            settings: RectF::new(CONTENT_X, settings_y, content_w, settings_h),
            strip,
            content: RectF::new(CONTENT_X, content_top, content_w, content_viewport_h),
            preview_dock,
            header_actions,
            content_w,
            client_h,
            content_h,
            stacked: !single_row,
        }
    }

    pub fn for_state(state: &crate::model::State) -> Self {
        let health_h = match crate::status::status_items(state).len().clamp(1, 3) {
            1 => 152.0,
            2 => 181.0,
            _ => 216.0,
        };
        let panel_kind = state.panel().map(|panel| panel.kind);
        let dock_w = (state.preview.available
            && !state.compact_mode
            && !state.preview_dock_collapsed
            && state.client_w >= PREVIEW_DOCK_MIN_CLIENT_WIDTH
            && panel_kind != Some(crate::panels::PanelKind::Preview))
        .then_some(PREVIEW_DOCK_WIDTH);
        Self::for_modes_health(
            state.client_w,
            state.client_h,
            &state.tracking_modes,
            health_h,
            dock_w,
        )
    }

    pub fn scrolled(&self, scroll: f32) -> Self {
        let mut next = *self;
        next.health.y -= scroll;
        next.quick.y -= scroll;
        next.settings.y -= scroll;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn native_ui_layout_puts_status_first_and_settings_below() {
        let layout = Layout::for_client(1180.0, 820.0);
        assert_eq!(layout.content_w, 1180.0 - 244.0 - 20.0);
        assert_eq!(layout.health.x, 244.0);
        assert_eq!(layout.health.y, 104.0);
        assert_eq!(layout.health.h, 216.0);
        assert_eq!(layout.health.w, layout.content_w);
        assert_eq!(layout.quick.w, layout.content_w);
        assert_eq!(layout.settings.w, layout.content_w);
        assert!(layout.quick.y > layout.health.y + layout.health.h);
        assert!(layout.settings.y > layout.quick.y + layout.quick.h);
        assert_eq!(layout.content.y, layout.health.y);
        assert!(!layout.stacked);
        assert!(layout.content_h > 0.0);
    }

    #[test]
    fn native_ui_layout_assumes_two_action_rows_when_narrow() {
        let layout = Layout::for_client(640.0, 420.0);
        assert!(layout.stacked);
        assert!(layout.health.y > 104.0);
        assert!(layout.quick.h >= 180.0);
        for action in layout.header_actions {
            assert!(action.x >= crate::theme::CONTENT_X);
            assert!(action.x + action.w <= crate::theme::CONTENT_X + layout.content_w + 0.5);
            assert!(action.y + action.h <= layout.strip.y);
        }
        assert!(layout.content_h > layout.content.h);
        let wide = Layout::for_client(960.0, 680.0);
        assert!(!wide.stacked);
        assert!(wide.quick.h < layout.quick.h);
    }

    #[test]
    fn native_ui_preview_dock_reserves_right_rail_on_non_preview_screens() {
        use crate::model::{Hit, State};
        let mut state = State::new(false);
        state.client_w = 1180.0;
        state.client_h = 820.0;
        let layout = Layout::for_state(&state);
        let dock = layout.preview_dock.expect("dock visible on overview");
        assert_eq!(dock.w, crate::theme::PREVIEW_DOCK_WIDTH);
        assert!(layout.content.x + layout.content.w <= dock.x);
        assert!(dock.x + dock.w <= state.client_w - crate::theme::CONTENT_RIGHT_MARGIN + 0.5);
        assert!(layout.content_w < Layout::for_client(1180.0, 820.0).content_w);
        let preview_index = state
            .panels
            .iter()
            .position(|panel| panel.kind == crate::panels::PanelKind::Preview)
            .expect("preview panel");
        state.apply_panel_hit(Hit::Nav(preview_index));
        let preview_layout = Layout::for_state(&state);
        assert!(preview_layout.preview_dock.is_none());
        assert_eq!(
            preview_layout.content_w,
            Layout::for_client(1180.0, 820.0).content_w
        );
        state.apply_panel_hit(Hit::Nav(0));
        state.preview_dock_collapsed = true;
        assert!(Layout::for_state(&state).preview_dock.is_none());
        state.preview_dock_collapsed = false;
        state.compact_mode = true;
        assert!(Layout::for_state(&state).preview_dock.is_none());
        state.compact_mode = false;
        state.client_w = 960.0;
        assert!(Layout::for_state(&state).preview_dock.is_none());
    }

    #[test]
    fn compact_mode_hides_the_preview_dock_even_at_full_width() {
        use crate::model::State;
        let mut state = State::new(false);
        state.client_w = 1180.0;
        state.client_h = 820.0;
        assert!(Layout::for_state(&state).preview_dock.is_some());
        state.compact_mode = true;
        assert!(Layout::for_state(&state).preview_dock.is_none());
    }
}
