use crate::model::RectF;
use crate::theme::{CARD_GAP, CONTENT_RIGHT_MARGIN, CONTENT_TOP, CONTENT_X, RIGHT_COLUMN_WIDTH};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub health: RectF,
    pub quick: RectF,
    pub settings: RectF,
    pub preview: RectF,
    pub gimbal: RectF,
    pub content_w: f32,
    pub client_h: f32,
}

impl Layout {
    pub fn for_client(client_w: f32, client_h: f32) -> Self {
        let content_w = client_w - CONTENT_X - CONTENT_RIGHT_MARGIN;
        let avail_h = client_h - CONTENT_TOP - 20.0;
        let left_w = content_w - RIGHT_COLUMN_WIDTH - CARD_GAP;
        let health_h = 224.0;
        let quick_h = 146.0;
        let settings_h = avail_h - health_h - quick_h - CARD_GAP * 2.0;
        let preview_h = 300.0;
        let gimbal_h = avail_h - preview_h - CARD_GAP;
        Self {
            health: RectF::new(CONTENT_X, CONTENT_TOP, left_w, health_h),
            quick: RectF::new(
                CONTENT_X,
                CONTENT_TOP + health_h + CARD_GAP,
                left_w,
                quick_h,
            ),
            settings: RectF::new(
                CONTENT_X,
                CONTENT_TOP + health_h + quick_h + CARD_GAP * 2.0,
                left_w,
                settings_h,
            ),
            preview: RectF::new(
                CONTENT_X + left_w + CARD_GAP,
                CONTENT_TOP,
                RIGHT_COLUMN_WIDTH,
                preview_h,
            ),
            gimbal: RectF::new(
                CONTENT_X + left_w + CARD_GAP,
                CONTENT_TOP + preview_h + CARD_GAP,
                RIGHT_COLUMN_WIDTH,
                gimbal_h,
            ),
            content_w,
            client_h,
        }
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
    }
}
