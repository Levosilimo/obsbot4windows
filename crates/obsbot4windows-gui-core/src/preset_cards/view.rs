use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::preset_cards::actions::{card_mode_key, card_mode_target};
use crate::preset_cards::data::{CARD_THUMBNAIL_LIMIT, CardKind, StoredCard, parse_cards};
use crate::preset_cards::types::{CardOutcome, CardOutcomeStatus};
use crate::theme::{RADIUS_CARD, RADIUS_CONTROL};
use crate::view::View;
use crate::views::panel_fields;

const CARD_HEIGHT: f32 = 198.0;
const CARD_GAP: f32 = 10.0;
const THUMB_W: f32 = 112.0;
const THUMB_H: f32 = 82.0;

pub fn draw(view: &mut View<'_>, inner: RectF, kind: CardKind) {
    let Some(panel) = view.state.panel().cloned() else {
        return;
    };
    let list = parse_cards(view.state, kind);
    let x = inner.x + 2.0;
    let width = inner.w - 4.0;
    let advanced_open = !view
        .state
        .collapsed_sections
        .contains(&crate::filter::section_key(&panel.id, "Advanced"));
    let actions: Vec<String> = panel
        .actions
        .iter()
        .filter(|name| view.state.action(name).is_some())
        .cloned()
        .collect();
    let action_heights: Vec<f32> = actions
        .iter()
        .map(|name| {
            view.state
                .action(name)
                .map(panel_fields::action_card_height)
                .unwrap_or(0.0)
        })
        .collect();
    let advanced_h = if advanced_open {
        34.0 + action_heights.iter().sum::<f32>() + (action_heights.len() as f32 * 8.0)
    } else {
        34.0
    };
    let toolbar_h = 66.0
        + if view.state.last_card_outcome.is_some() {
            42.0
        } else {
            0.0
        };
    let empty_h = if list.cards.is_empty() { 58.0 } else { 0.0 };
    let cards_h = list.cards.len() as f32 * (CARD_HEIGHT + CARD_GAP);
    let total = toolbar_h + empty_h + cards_h + 14.0 + advanced_h + 10.0;
    view.state.scroll_max = (total - inner.h).max(0.0);
    let scroll = view.state.scroll.clamp(0.0, view.state.scroll_max);
    view.state.scroll = scroll;
    let before_hits = view.state.hits.len();
    let before_a11y = view.state.a11y_hits.len();
    let mut y = inner.y + 6.0 - scroll;

    draw_toolbar(view, RectF::new(x, y, width, 60.0), kind, &list.cards);
    y += 60.0;
    if let Some(outcome) = view.state.last_card_outcome.clone() {
        draw_outcome_banner(view, RectF::new(x, y, width, 36.0), &outcome);
        y += 42.0;
    }
    if list.cards.is_empty() {
        let message = if list.unread {
            format!(
                "{} have not been read yet or are unavailable from the camera.",
                kind.plural()
            )
        } else {
            format!(
                "No {} stored on this camera. Use Save current to create one.",
                kind.plural().to_lowercase()
            )
        };
        view.text(
            RectF::new(x + 4.0, y + 10.0, width, 40.0),
            &crate::model::abbreviate(&message, 110),
            TextStyle::new(11.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        y += empty_h;
    }
    for card in &list.cards {
        draw_card(view, RectF::new(x, y, width, CARD_HEIGHT), kind, card);
        y += CARD_HEIGHT + CARD_GAP;
    }
    y += 4.0;
    draw_advanced(view, RectF::new(x, y, width, 30.0), advanced_open);
    y += 34.0;
    if advanced_open {
        for (index, name) in actions.iter().enumerate() {
            if let Some(action) = view.state.action(name).cloned() {
                let height = action_heights[index];
                panel_fields::draw_action_card(view, index, &action, x, y, width, height);
                y += height + 8.0;
            }
        }
    }
    clip_new_hits(view, before_hits, before_a11y, inner);
}

fn draw_toolbar(view: &mut View<'_>, rect: RectF, kind: CardKind, cards: &[StoredCard]) {
    let heading = format!("{} · {}", kind.plural(), cards.len());
    view.text(
        RectF::new(rect.x + 2.0, rect.y, rect.w - 280.0, 22.0),
        &heading,
        TextStyle::new(13.0, 700),
        view.pal.text,
        TextAlign::Left,
    );
    let clear_label = format!("Clear thumbnails ({})", view.state.card_thumbnails.len());
    let clear_w = 146.0;
    let save_w = 146.0;
    let save_x = rect.x + rect.w - save_w;
    let clear_x = save_x - clear_w - 8.0;
    view.button(
        Hit::CardClearThumbnails,
        RectF::new(clear_x, rect.y, clear_w, 28.0),
        &clear_label,
        false,
    );
    let save_label = match kind {
        CardKind::Preset => "Save current pose",
        CardKind::View => "Save current view",
    };
    view.button(
        Hit::CardSaveCurrent(kind),
        RectF::new(save_x, rect.y, save_w, 28.0),
        save_label,
        true,
    );
    let gate = view.state.card_thumbnail_gate();
    let hint = match gate {
        None => format!(
            "Thumbnails are local only, max {CARD_THUMBNAIL_LIMIT}; capture from the live preview."
        ),
        Some(reason) => format!("Thumbnail capture unavailable: {reason}."),
    };
    view.text(
        RectF::new(rect.x + 2.0, rect.y + 34.0, rect.w, 26.0),
        &crate::model::abbreviate(&hint, 120),
        TextStyle::new(10.5, 450),
        view.pal.muted,
        TextAlign::Left,
    );
}

fn draw_outcome_banner(view: &mut View<'_>, rect: RectF, outcome: &CardOutcome) {
    let (bg, color) = outcome_colors(view, outcome.status);
    view.fill_round(rect, RADIUS_CONTROL, bg);
    let title = format!(
        "{} · {} ({} ms)",
        outcome.title(),
        outcome.status.label(),
        outcome.elapsed_ms
    );
    view.text(
        RectF::new(rect.x + 8.0, rect.y + 4.0, rect.w - 16.0, 16.0),
        &crate::model::abbreviate(&title, 100),
        TextStyle::new(10.5, 700),
        color,
        TextAlign::Left,
    );
    view.text(
        RectF::new(rect.x + 8.0, rect.y + 18.0, rect.w - 16.0, 16.0),
        &crate::model::abbreviate(&outcome.detail, 150),
        TextStyle::new(10.0, 500),
        view.pal.text,
        TextAlign::Left,
    );
}

fn draw_card(view: &mut View<'_>, rect: RectF, kind: CardKind, card: &StoredCard) {
    view.fill_round(rect, RADIUS_CARD, view.pal.card);
    view.stroke_round(rect, RADIUS_CARD, view.pal.border, 1.0);
    let thumb = RectF::new(rect.x + 12.0, rect.y + 12.0, THUMB_W, THUMB_H);
    view.fill_round(thumb, RADIUS_CONTROL, view.pal.subtle);
    if let Some(path) = view.state.card_thumbnail(card).map(str::to_string) {
        view.thumbnail(&path, thumb);
    } else {
        view.stroke_round(thumb, RADIUS_CONTROL, view.pal.border, 1.0);
        let message = if let Some(error) = view.state.card_thumbnail_error(card) {
            crate::model::abbreviate(&format!("Thumbnail failed: {error}"), 30)
        } else if view.state.card_thumbnail_gate().is_some() {
            "No thumbnail\npreview unavailable".into()
        } else {
            "No thumbnail".into()
        };
        view.text(
            RectF::new(thumb.x + 6.0, thumb.y + 24.0, thumb.w - 12.0, 36.0),
            &message,
            TextStyle::new(9.5, 500),
            view.pal.muted,
            TextAlign::Center,
        );
    }
    let text_x = thumb.x + thumb.w + 14.0;
    let text_w = (rect.x + rect.w - text_x - 12.0).max(120.0);
    let name = card.display_name();
    view.text(
        RectF::new(text_x, rect.y + 12.0, text_w - 86.0, 22.0),
        &crate::model::abbreviate(&name, 40),
        TextStyle::new(13.0, 700),
        view.pal.text,
        TextAlign::Left,
    );
    let key_text = format!("{} {}", kind.key_param(), card.key);
    view.text(
        RectF::new(rect.x + rect.w - 92.0, rect.y + 14.0, 80.0, 18.0),
        &key_text,
        TextStyle::new(10.0, 600),
        view.pal.accent,
        TextAlign::Right,
    );
    view.text(
        RectF::new(text_x, rect.y + 36.0, text_w, 18.0),
        &card.pose_text(),
        TextStyle::new(11.0, 550),
        view.pal.text,
        TextAlign::Left,
    );
    let mut mode_text = match card_mode_target(view.state, kind, card) {
        Some(mode) if card.mode.is_some() => format!("Stored tracking mode: {mode}"),
        Some(mode) => format!("Tracking mode (local): {mode} · camera does not report it"),
        None => "Tracking mode: not reported by camera".into(),
    };
    if kind == CardKind::Preset
        && let Some(summary) = view.state.card_pictures.get(&card_mode_key(card.key))
    {
        mode_text.push_str(&format!(" · {summary}"));
    }
    view.text(
        RectF::new(text_x, rect.y + 54.0, text_w, 18.0),
        &crate::model::abbreviate(&mode_text, 96),
        TextStyle::new(10.0, 450),
        view.pal.muted,
        TextAlign::Left,
    );
    let outcome_text = if view
        .state
        .card_recall_key()
        .is_some_and(|(recall_kind, key)| recall_kind == kind && key == card.key)
    {
        Some((
            CardOutcomeStatus::Recalling,
            format!(
                "recalling {}…",
                view.state.card_recall_name().unwrap_or_default()
            ),
        ))
    } else {
        view.state
            .card_outcome_for(kind, card.key)
            .map(|outcome| (outcome.status, outcome.detail.clone()))
    };
    if let Some((status, detail)) = outcome_text {
        let (_, color) = outcome_colors(view, status);
        let label = format!("{} · {}", status.label(), detail);
        view.text(
            RectF::new(text_x, rect.y + 72.0, text_w, 18.0),
            &crate::model::abbreviate(&label, 118),
            TextStyle::new(10.0, 600),
            color,
            TextAlign::Left,
        );
    }

    let button_y = rect.y + 108.0;
    let btn_h = 28.0;
    let gap = 8.0;
    let recall_w = 82.0;
    let rename_w = 78.0;
    let delete_w = 72.0;
    let set_mode_w = if kind == CardKind::Preset { 118.0 } else { 0.0 };
    let mut bx = rect.x + 12.0;
    view.button(
        Hit::CardRecall(kind, card.key),
        RectF::new(bx, button_y, recall_w, btn_h),
        if kind == CardKind::Preset {
            "Recall"
        } else {
            "Go"
        },
        true,
    );
    bx += recall_w + gap;
    view.button(
        Hit::CardRename(kind, card.key),
        RectF::new(bx, button_y, rename_w, btn_h),
        "Rename",
        false,
    );
    bx += rename_w + gap;
    view.button(
        Hit::CardDelete(kind, card.key),
        RectF::new(bx, button_y, delete_w, btn_h),
        "Delete",
        false,
    );
    bx += delete_w + gap;
    if set_mode_w > 0.0 {
        view.button(
            Hit::CardSetMode(kind, card.key),
            RectF::new(bx, button_y, set_mode_w, btn_h),
            "More settings…",
            false,
        );
        bx += set_mode_w + gap;
    }
    let capture_label = if view.state.card_thumbnail(card).is_some() {
        "Recapture thumbnail"
    } else {
        "Capture thumbnail"
    };
    let remaining_w = (rect.x + rect.w - 12.0 - bx).max(120.0);
    view.button(
        Hit::CardThumbnail(kind, card.key),
        RectF::new(bx, button_y + btn_h + 6.0, remaining_w.min(168.0), btn_h),
        capture_label,
        false,
    );
}

fn draw_advanced(view: &mut View<'_>, rect: RectF, open: bool) {
    let chevron = if open { "▾" } else { "▸" };
    let label = format!("{chevron}  Advanced actions (raw forms)");
    let hovered = view.state.hover == Some(Hit::CardAdvancedToggle);
    if hovered {
        view.fill_round(rect, RADIUS_CONTROL, view.pal.hover);
    }
    view.text(
        RectF::new(rect.x + 2.0, rect.y + 6.0, rect.w, 20.0),
        &label,
        TextStyle::new(11.5, 700),
        view.pal.accent,
        TextAlign::Left,
    );
    view.register_hit(Hit::CardAdvancedToggle, rect);
}

fn outcome_colors(
    view: &View<'_>,
    status: CardOutcomeStatus,
) -> (crate::theme::Color, crate::theme::Color) {
    if status.is_failure() {
        (view.pal.subtle, view.pal.red)
    } else if status.is_success() {
        (view.pal.subtle, view.pal.green)
    } else {
        (view.pal.subtle, view.pal.accent)
    }
}

fn clip_new_hits(view: &mut View<'_>, before_hits: usize, before_a11y: usize, clip: RectF) {
    let clip_rect = |rect: RectF| -> Option<RectF> {
        let x1 = rect.x.max(clip.x);
        let y1 = rect.y.max(clip.y);
        let x2 = (rect.x + rect.w).min(clip.x + clip.w);
        let y2 = (rect.y + rect.h).min(clip.y + clip.h);
        if x2 <= x1 || y2 <= y1 {
            None
        } else {
            Some(RectF::new(x1, y1, x2 - x1, y2 - y1))
        }
    };
    let hits = &mut view.state.hits;
    let new_hits: Vec<(Hit, RectF)> = hits
        .drain(before_hits..)
        .filter_map(|(hit, rect)| clip_rect(rect).map(|clipped| (hit, clipped)))
        .collect();
    hits.extend(new_hits);
    let a11y = &mut view.state.a11y_hits;
    let new_a11y: Vec<(Hit, RectF, bool)> = a11y
        .drain(before_a11y..)
        .filter_map(|(hit, rect, disabled)| clip_rect(rect).map(|clipped| (hit, clipped, disabled)))
        .collect();
    a11y.extend(new_a11y);
}
