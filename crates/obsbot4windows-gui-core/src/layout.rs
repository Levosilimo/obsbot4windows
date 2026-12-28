use crate::model::RectF;
use crate::theme::{CARD_GAP, CONTENT_RIGHT_MARGIN, CONTENT_X, RIGHT_COLUMN_WIDTH};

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
    pub preview: RectF,
    pub gimbal: RectF,
    pub strip: RectF,
    pub content: RectF,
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
        let content_w = (client_w - CONTENT_X - CONTENT_RIGHT_MARGIN).max(200.0);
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
        let stacked = content_w < RIGHT_COLUMN_WIDTH + CARD_GAP + 508.0;
        let health_h = 224.0;
        let settings_h = 294.0;
        let preview_h = 336.0;
        let gimbal_h = 344.0;
        let content_viewport_h = (client_h - content_top - CONTENT_RIGHT_MARGIN).max(0.0);
        if stacked {
            let quick_rows = estimate_mode_rows(modes, content_w);
            let quick_h = 146.0 + quick_rows.saturating_sub(2) as f32 * 28.0;
            let quick_y = content_top + health_h + CARD_GAP;
            let settings_y = quick_y + quick_h + CARD_GAP;
            let preview_y = settings_y + settings_h + CARD_GAP;
            let gimbal_y = preview_y + preview_h + CARD_GAP;
            let content_h = health_h + quick_h + settings_h + preview_h + gimbal_h + CARD_GAP * 4.0;
            Self {
                health: RectF::new(CONTENT_X, content_top, content_w, health_h),
                quick: RectF::new(CONTENT_X, quick_y, content_w, quick_h),
                settings: RectF::new(CONTENT_X, settings_y, content_w, settings_h),
                preview: RectF::new(CONTENT_X, preview_y, content_w, preview_h),
                gimbal: RectF::new(CONTENT_X, gimbal_y, content_w, gimbal_h),
                strip,
                content: RectF::new(CONTENT_X, content_top, content_w, content_viewport_h),
                header_actions,
                content_w,
                client_h,
                content_h,
                stacked,
            }
        } else {
            let left_w = content_w - RIGHT_COLUMN_WIDTH - CARD_GAP;
            let quick_rows = estimate_mode_rows(modes, left_w);
            let quick_h = 146.0 + quick_rows.saturating_sub(2) as f32 * 28.0;
            let quick_y = content_top + health_h + CARD_GAP;
            let settings_y = quick_y + quick_h + CARD_GAP;
            let preview_x = CONTENT_X + left_w + CARD_GAP;
            let gimbal_y = content_top + preview_h + CARD_GAP;
            let left_h = health_h + quick_h + settings_h + CARD_GAP * 2.0;
            let right_h = preview_h + gimbal_h + CARD_GAP;
            Self {
                health: RectF::new(CONTENT_X, content_top, left_w, health_h),
                quick: RectF::new(CONTENT_X, quick_y, left_w, quick_h),
                settings: RectF::new(CONTENT_X, settings_y, left_w, settings_h),
                preview: RectF::new(preview_x, content_top, RIGHT_COLUMN_WIDTH, preview_h),
                gimbal: RectF::new(preview_x, gimbal_y, RIGHT_COLUMN_WIDTH, gimbal_h),
                strip,
                content: RectF::new(CONTENT_X, content_top, content_w, content_viewport_h),
                header_actions,
                content_w,
                client_h,
                content_h: left_h.max(right_h),
                stacked: false,
            }
        }
    }

    pub fn for_state(state: &crate::model::State) -> Self {
        Self::for_modes(state.client_w, state.client_h, &state.tracking_modes)
    }

    pub fn scrolled(&self, scroll: f32) -> Self {
        let mut next = *self;
        next.health.y -= scroll;
        next.quick.y -= scroll;
        next.settings.y -= scroll;
        next.preview.y -= scroll;
        next.gimbal.y -= scroll;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn native_ui_layout_splits_columns_and_cards() {
        let layout = Layout::for_client(1180.0, 820.0);
        assert_eq!(layout.content_w, 1180.0 - 244.0 - 20.0);
        assert_eq!(layout.health.x, 244.0);
        assert_eq!(layout.health.y, 104.0);
        assert_eq!(layout.health.h, 224.0);
        assert_eq!(layout.preview.w, 340.0);
        assert!(layout.preview.x > layout.settings.x + layout.settings.w);
        assert!(layout.preview.x + layout.preview.w <= 1180.0 - 20.0);
        assert!(layout.gimbal.y > layout.preview.y + layout.preview.h);
        assert_eq!(layout.content.y, layout.health.y);
        assert!(layout.content_h > 0.0);
    }

    #[test]
    fn native_ui_layout_stacks_and_wraps_header_when_narrow() {
        let layout = Layout::for_client(720.0, 520.0);
        assert!(layout.stacked);
        assert_eq!(layout.health.x, layout.preview.x);
        assert_eq!(layout.health.w, layout.preview.w);
        assert!(layout.preview.y > layout.settings.y + layout.settings.h);
        assert!(layout.gimbal.y > layout.preview.y + layout.preview.h);
        assert!(layout.content_h > layout.content.h);
        for action in layout.header_actions {
            assert!(action.x >= crate::theme::CONTENT_X);
            assert!(action.x + action.w <= crate::theme::CONTENT_X + layout.content_w + 0.8);
            assert!(action.y + action.h <= layout.strip.y);
        }
        let narrow = Layout::for_client(640.0, 420.0);
        assert!(narrow.stacked);
        assert!(narrow.health.y > 104.0);
        for action in narrow.header_actions {
            assert!(action.x >= crate::theme::CONTENT_X);
            assert!(action.x + action.w <= crate::theme::CONTENT_X + narrow.content_w + 0.5);
            assert!(action.y + action.h <= narrow.strip.y);
        }
        assert!(narrow.content_h > narrow.content.h);
    }
}
