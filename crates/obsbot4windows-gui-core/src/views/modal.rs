use crate::binding::FieldKind;
use crate::editor::{EditorField, EditorState, EditorTarget, ModalState};
use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{Color, RADIUS_CONTROL, RADIUS_DIALOG, RADIUS_NONE};
use crate::view::View;

pub struct ModalView;

impl ModalView {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let Some(modal) = view.state.modal.clone() else {
            return;
        };
        let scrim = if view.state.dark {
            Color(0x080A0D)
        } else {
            Color(0xD4D9E1)
        };
        view.fill_round(
            RectF::new(
                0.0,
                0.0,
                view.state.client_w.max(layout.content_w + 244.0),
                layout.client_h,
            ),
            RADIUS_NONE,
            scrim,
        );
        let screen_w = view.state.client_w;
        let screen_h = view.state.client_h;
        match modal {
            ModalState::Confirm {
                title,
                message,
                details,
                confirm_label,
                danger,
                ..
            } => {
                let card_w = 520.0_f32.min(screen_w - 40.0);
                let card_h = 188.0 + details.len() as f32 * 24.0;
                let rect = RectF::new(
                    ((screen_w - card_w) * 0.5).max(10.0),
                    ((screen_h - card_h) * 0.5).max(10.0),
                    card_w,
                    card_h,
                );
                Self::card(view, rect);
                view.text(
                    RectF::new(rect.x + 22.0, rect.y + 18.0, rect.w - 44.0, 26.0),
                    &title,
                    TextStyle::new(16.0, 700),
                    view.pal.text,
                    TextAlign::Left,
                );
                view.text(
                    RectF::new(rect.x + 22.0, rect.y + 50.0, rect.w - 44.0, 22.0),
                    &abbreviate(&message, 100),
                    TextStyle::new(11.5, 500),
                    view.pal.text,
                    TextAlign::Left,
                );
                let mut y = rect.y + 82.0;
                for detail in &details {
                    view.text(
                        RectF::new(rect.x + 22.0, y, rect.w - 44.0, 20.0),
                        &format!("• {detail}"),
                        TextStyle::new(10.5, 500),
                        if danger { view.pal.red } else { view.pal.amber },
                        TextAlign::Left,
                    );
                    y += 24.0;
                }
                let button_y = rect.y + rect.h - 52.0;
                view.button(
                    Hit::ModalCancel,
                    RectF::new(rect.x + 22.0, button_y, 92.0, 30.0),
                    "Cancel",
                    false,
                );
                let confirm_x = rect.x + rect.w - 22.0 - if danger { 132.0 } else { 106.0 };
                view.button(
                    Hit::ModalConfirm,
                    RectF::new(
                        confirm_x,
                        button_y,
                        if danger { 132.0 } else { 106.0 },
                        30.0,
                    ),
                    &confirm_label,
                    true,
                );
            }
            ModalState::Editor(editor) => Self::editor(view, &editor, screen_w, screen_h),
            ModalState::ProfileImport(import) => {
                Self::profile_import(view, &import, screen_w, screen_h)
            }
        }
    }

    fn card(view: &mut View<'_>, rect: RectF) {
        view.fill_round(rect, RADIUS_DIALOG, view.pal.card);
        view.stroke_round(rect, RADIUS_DIALOG, view.pal.border, 1.5);
    }

    fn editor(view: &mut View<'_>, editor: &EditorState, screen_w: f32, screen_h: f32) {
        if matches!(editor.target, EditorTarget::Params { .. }) {
            Self::params_editor(view, editor, screen_w, screen_h);
            return;
        }
        let card_w = 560.0_f32.min(screen_w - 40.0);
        let error_h = if editor.error.is_some() { 26.0 } else { 0.0 };
        let hint_h = 24.0;
        let fields_h = editor.fields.len().max(1) as f32 * 58.0;
        let desired_h = 96.0 + hint_h + fields_h + error_h + 62.0;
        let card_h = desired_h.min((screen_h - 20.0).max(300.0));
        let rect = RectF::new(
            ((screen_w - card_w) * 0.5).max(10.0),
            ((screen_h - card_h) * 0.5).max(10.0),
            card_w,
            card_h,
        );
        Self::card(view, rect);
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 18.0, rect.w - 44.0, 26.0),
            &abbreviate(&editor.title, 60),
            TextStyle::new(16.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 48.0, rect.w - 44.0, 20.0),
            &abbreviate(&editor.message, 100),
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        let fields_top = rect.y + 78.0 + hint_h;
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 78.0, rect.w - 44.0, 18.0),
            "Tab switches fields · Enter saves · Escape cancels · Ctrl+V pastes · Wheel scrolls",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let button_y = rect.y + rect.h - 50.0;
        let error_y = button_y - 26.0;
        let fields_bottom = if editor.error.is_some() {
            error_y - 4.0
        } else {
            button_y - 10.0
        };
        let viewport_h = (fields_bottom - fields_top).max(58.0);
        let max_scroll = (fields_h - viewport_h).max(0.0);
        let mut scroll = editor.scroll.clamp(0.0, max_scroll);
        let focus_top = editor.focus as f32 * 58.0;
        if focus_top < scroll {
            scroll = focus_top;
        } else if focus_top + 58.0 > scroll + viewport_h {
            scroll = focus_top + 58.0 - viewport_h;
        }
        scroll = scroll.clamp(0.0, max_scroll);
        let mut updated = editor.clone();
        updated.scroll = scroll;
        updated.scroll_max = max_scroll;
        view.state.modal = Some(ModalState::Editor(updated));
        for (index, field) in editor.fields.iter().enumerate() {
            let y = fields_top + index as f32 * 58.0 - scroll;
            if y < fields_top - 0.5 || y + 58.0 > fields_bottom + 0.5 {
                continue;
            }
            let focused = index == editor.focus && view.state.focus == Some(Hit::ModalField(index));
            let mut label = field.label.clone();
            if field.optional {
                label.push_str(" (optional, blank omits)");
            }
            if field.nullable {
                label.push_str(" (blank clears)");
            }
            view.text(
                RectF::new(rect.x + 22.0, y, rect.w - 44.0, 18.0),
                &abbreviate(&label, 70),
                TextStyle::new(10.5, 600),
                if focused {
                    view.pal.accent
                } else {
                    view.pal.text
                },
                TextAlign::Left,
            );
            let input = RectF::new(rect.x + 22.0, y + 20.0, rect.w - 44.0, 30.0);
            view.fill_round(input, RADIUS_CONTROL, view.pal.subtle);
            view.stroke_round(
                input,
                RADIUS_CONTROL,
                if focused {
                    view.pal.accent
                } else {
                    view.pal.border
                },
                if focused { 1.5 } else { 1.0 },
            );
            let unit = field
                .unit
                .as_ref()
                .map(|unit| format!(" · {unit}"))
                .unwrap_or_default();
            if focused {
                let text_w = if unit.is_empty() {
                    input.w - 8.0
                } else {
                    input.w - 68.0
                };
                view.state.editor_focus_rect = Some(RectF::new(
                    input.x + 4.0,
                    input.y + 3.0,
                    text_w.max(20.0),
                    input.h - 6.0,
                ));
                view.state.editor_focus_index = Some(index);
                view.focus_ring(Hit::ModalField(index), input, RADIUS_CONTROL);
            } else {
                view.text(
                    RectF::new(input.x + 10.0, input.y + 6.0, input.w - 60.0, 18.0),
                    &abbreviate(&field.text, 70),
                    TextStyle::new(12.0, 600),
                    view.pal.text,
                    TextAlign::Left,
                );
            }
            if !unit.is_empty() && focused {
                view.text(
                    RectF::new(input.x + input.w - 58.0, input.y + 7.0, 50.0, 18.0),
                    &unit,
                    TextStyle::new(9.5, 500),
                    view.pal.muted,
                    TextAlign::Right,
                );
            }
            view.a11y_hit(Hit::ModalField(index), input, false);
            view.hit(Hit::ModalField(index), input);
        }
        if let Some(error) = &editor.error {
            view.text(
                RectF::new(rect.x + 22.0, error_y + 2.0, rect.w - 44.0, 20.0),
                &abbreviate(error, 100),
                TextStyle::new(10.5, 600),
                view.pal.red,
                TextAlign::Left,
            );
        }
        view.button(
            Hit::ModalCancel,
            RectF::new(rect.x + 22.0, button_y, 92.0, 30.0),
            "Cancel",
            false,
        );
        view.button(
            Hit::ModalConfirm,
            RectF::new(rect.x + rect.w - 124.0, button_y, 102.0, 30.0),
            "Save",
            true,
        );
    }
}

pub(crate) fn choice_label(value: &str) -> String {
    match value {
        "upper_body" => "Upper body".to_string(),
        "close_up" => "Close up".to_string(),
        "lower_body" => "Lower body".to_string(),
        "headless" => "Headless".to_string(),
        "keep" => "Keep current".to_string(),
        _ => {
            let mut label = value.replace('_', " ");
            if let Some(first) = label.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            label
        }
    }
}

pub(crate) fn field_title(field: &EditorField) -> String {
    match field.key.as_str() {
        "mode" => "Tracking mode on recall",
        "tracking_profile" => "Tracking profile",
        "focus_mode" => "Focus mode",
        "focus_region" => "Focus region",
        "exposure_mode" => "Exposure mode",
        "exposure_region" => "Exposure metering",
        "exposure_compensation" => "Exposure compensation",
        "white_balance_auto" => "Automatic white balance",
        "white_balance_temperature" => "White balance temperature",
        "contrast" => "Contrast",
        "saturation" => "Saturation",
        "sharpness" => "Sharpness",
        "hue" => "Hue",
        "clear" => "Clear picture settings",
        _ => return field.label.clone(),
    }
    .to_string()
}

fn param_section(key: &str) -> Option<&'static str> {
    match key {
        "mode" | "tracking_profile" => Some("Tracking"),
        "focus_mode" | "focus_region" => Some("Focus"),
        "exposure_mode" | "exposure_region" | "exposure_compensation" => Some("Exposure"),
        "white_balance_auto" | "white_balance_temperature" => Some("White balance"),
        "contrast" | "saturation" | "sharpness" | "hue" => Some("Image"),
        "clear" => Some("Clear"),
        _ => None,
    }
}

struct ParamChip {
    label: String,
    option: usize,
    selected: bool,
    width: f32,
}

struct ParamRow {
    index: usize,
    section: Option<&'static str>,
    offset: f32,
    height: f32,
    chips: Vec<Vec<ParamChip>>,
}

impl ModalView {
    fn params_editor(view: &mut View<'_>, editor: &EditorState, screen_w: f32, screen_h: f32) {
        let card_w = 660.0_f32.min(screen_w - 40.0);
        let content_w = card_w - 48.0;
        let mut rows: Vec<ParamRow> = Vec::new();
        let mut offset = 0.0_f32;
        let mut previous_section: Option<&'static str> = None;
        for (index, field) in editor.fields.iter().enumerate() {
            let section = param_section(&field.key);
            let mut header = None;
            if section.is_some() && section != previous_section {
                header = section;
                offset += 24.0;
            }
            previous_section = section;
            let mut chips = Vec::new();
            let mut row_height = 58.0;
            if field.kind != FieldKind::Number {
                let mut options: Vec<(String, usize, bool)> = Vec::new();
                match field.kind {
                    FieldKind::Bool if field.key == "clear" => {
                        options.push((
                            "Clear".into(),
                            0,
                            matches!(field.text.as_str(), "on" | "true"),
                        ));
                        if field.optional || field.nullable {
                            options.push((
                                "Not set".into(),
                                usize::MAX,
                                field.text.trim().is_empty(),
                            ));
                        }
                    }
                    FieldKind::Bool => {
                        options.push((
                            "On".into(),
                            0,
                            matches!(field.text.as_str(), "on" | "true"),
                        ));
                        options.push((
                            "Off".into(),
                            1,
                            matches!(field.text.as_str(), "off" | "false"),
                        ));
                        if field.optional || field.nullable {
                            options.push((
                                "Not set".into(),
                                usize::MAX,
                                field.text.trim().is_empty(),
                            ));
                        }
                    }
                    FieldKind::Enum => {
                        for (choice_index, value) in field.choices.iter().enumerate() {
                            options.push((choice_label(value), choice_index, field.text == *value));
                        }
                        if field.optional || field.nullable {
                            options.push((
                                "Not set".into(),
                                usize::MAX,
                                field.text.trim().is_empty(),
                            ));
                        }
                    }
                    _ => {
                        options.push((field.text.clone(), 0, true));
                    }
                }
                let mut lines: Vec<Vec<ParamChip>> = Vec::new();
                let mut line: Vec<ParamChip> = Vec::new();
                let mut used = 0.0_f32;
                for (label, option, selected) in options {
                    let (measured, _) = view.measure_text(&label, TextStyle::new(10.5, 600));
                    let width = measured + 24.0;
                    if used + width > content_w && !line.is_empty() {
                        lines.push(line);
                        line = Vec::new();
                        used = 0.0;
                    }
                    used += width + 6.0;
                    line.push(ParamChip {
                        label,
                        option,
                        selected,
                        width,
                    });
                }
                if !line.is_empty() {
                    lines.push(line);
                }
                row_height = 22.0 + lines.len() as f32 * 28.0 + 6.0;
                chips = lines;
            }
            rows.push(ParamRow {
                index,
                section: header,
                offset,
                height: row_height,
                chips,
            });
            offset += row_height;
        }
        let total = offset;
        let error_h = if editor.error.is_some() { 28.0 } else { 0.0 };
        let desired = 92.0 + total + error_h + 64.0;
        let card_h = desired.min((screen_h - 20.0).max(320.0));
        let rect = RectF::new(
            ((screen_w - card_w) * 0.5).max(10.0),
            ((screen_h - card_h) * 0.5).max(10.0),
            card_w,
            card_h,
        );
        Self::card(view, rect);
        view.text(
            RectF::new(rect.x + 24.0, rect.y + 16.0, rect.w - 48.0, 26.0),
            &editor.title,
            TextStyle::new(17.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(rect.x + 24.0, rect.y + 44.0, rect.w - 48.0, 20.0),
            "Choose what this preset applies when it is recalled. Leave picture settings as Not set to keep the camera's current value.",
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        view.text(
            RectF::new(rect.x + 24.0, rect.y + 66.0, rect.w - 48.0, 18.0),
            "Click choices or type values · Arrows change choices · Tab switches · Enter saves · Esc cancels",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let content_top = rect.y + 92.0;
        let button_y = rect.y + rect.h - 48.0;
        let error_y = button_y - 28.0;
        let content_bottom = if editor.error.is_some() {
            error_y - 6.0
        } else {
            button_y - 12.0
        };
        let viewport_h = (content_bottom - content_top).max(60.0);
        let max_scroll = (total - viewport_h).max(0.0);
        let mut scroll = editor.scroll.clamp(0.0, max_scroll);
        let mut consume_focus = false;
        if editor.scroll_focus == Some(editor.focus) {
            consume_focus = true;
            if let Some(focus_row) = rows.get(editor.focus) {
                if focus_row.offset < scroll {
                    scroll = focus_row.offset;
                } else if focus_row.offset + focus_row.height > scroll + viewport_h {
                    scroll = focus_row.offset + focus_row.height - viewport_h;
                }
            }
        }
        scroll = scroll.clamp(0.0, max_scroll);
        let mut updated = editor.clone();
        updated.scroll = scroll;
        updated.scroll_max = max_scroll;
        if consume_focus {
            updated.scroll_focus = None;
        }
        view.state.modal = Some(ModalState::Editor(updated));
        let viewport = RectF::new(rect.x + 20.0, content_top, rect.w - 44.0, viewport_h);
        view.push_clip(viewport);
        let visible = |y: f32, h: f32| y >= content_top - 0.5 && y + h <= content_bottom + 0.5;
        for row in &rows {
            let row_y = content_top + row.offset - scroll;
            if let Some(section) = row.section {
                let section_y = row_y - 24.0;
                if visible(section_y, 20.0) {
                    view.text(
                        RectF::new(rect.x + 24.0, section_y + 2.0, rect.w - 48.0, 18.0),
                        section,
                        TextStyle::new(9.5, 700),
                        view.pal.muted,
                        TextAlign::Left,
                    );
                }
            }
            let field = &editor.fields[row.index];
            let focused =
                row.index == editor.focus && view.state.focus == Some(Hit::ModalField(row.index));
            if row_y + row.height <= content_top || row_y >= content_bottom {
                continue;
            }
            let title = field_title(field);
            if visible(row_y, 20.0) {
                view.text(
                    RectF::new(rect.x + 24.0, row_y, rect.w - 48.0, 20.0),
                    &title,
                    TextStyle::new(11.5, 600),
                    if focused {
                        view.pal.accent
                    } else {
                        view.pal.text
                    },
                    TextAlign::Left,
                );
                if field.kind != FieldKind::Number {
                    view.a11y_hit(
                        Hit::ModalField(row.index),
                        RectF::new(rect.x + 24.0, row_y, rect.w - 48.0, 20.0),
                        false,
                    );
                }
            }
            if field.kind == FieldKind::Number {
                let x = rect.x + 24.0;
                let y = row_y + 24.0;
                let minus = RectF::new(x, y, 32.0, 28.0);
                let input = RectF::new(x + 36.0, y, 176.0, 28.0);
                let plus = RectF::new(x + 216.0, y, 32.0, 28.0);
                let clear = RectF::new(x + 254.0, y, 70.0, 28.0);
                if visible(y, 28.0) {
                    for (rect, label, hit) in [
                        (minus, "−", Hit::ModalStep(row.index, -1)),
                        (plus, "+", Hit::ModalStep(row.index, 1)),
                    ] {
                        view.fill_round(rect, RADIUS_CONTROL, view.pal.subtle);
                        view.stroke_round(rect, RADIUS_CONTROL, view.pal.border, 1.0);
                        view.text(
                            RectF::new(rect.x, rect.y + 5.0, rect.w, 18.0),
                            label,
                            TextStyle::new(13.0, 600),
                            view.pal.text,
                            TextAlign::Center,
                        );
                        view.register_hit(hit, rect);
                    }
                    view.fill_round(input, RADIUS_CONTROL, view.pal.subtle);
                    view.stroke_round(
                        input,
                        RADIUS_CONTROL,
                        if focused {
                            view.pal.accent
                        } else {
                            view.pal.border
                        },
                        if focused { 1.5 } else { 1.0 },
                    );
                    if field.text.trim().is_empty() {
                        view.text(
                            RectF::new(input.x + 8.0, input.y + 6.0, input.w - 16.0, 18.0),
                            "Not set",
                            TextStyle::new(11.0, 500),
                            view.pal.muted,
                            TextAlign::Left,
                        );
                    } else {
                        view.text(
                            RectF::new(input.x + 8.0, input.y + 5.0, input.w - 16.0, 18.0),
                            &field.text,
                            TextStyle::new(12.0, 600),
                            view.pal.text,
                            TextAlign::Left,
                        );
                    }
                    if let Some(unit) = &field.unit {
                        view.text(
                            RectF::new(input.x + input.w - 34.0, input.y + 6.0, 28.0, 18.0),
                            unit,
                            TextStyle::new(9.5, 500),
                            view.pal.muted,
                            TextAlign::Right,
                        );
                    }
                    view.a11y_hit(Hit::ModalField(row.index), input, false);
                    view.hit(Hit::ModalField(row.index), input);
                    if focused {
                        view.state.editor_focus_rect = Some(RectF::new(
                            input.x + 4.0,
                            input.y + 3.0,
                            (input.w - 42.0).max(24.0),
                            input.h - 6.0,
                        ));
                        view.state.editor_focus_index = Some(row.index);
                        view.focus_ring(Hit::ModalField(row.index), input, RADIUS_CONTROL);
                    }
                    if field.optional || field.nullable {
                        let selected = field.text.trim().is_empty();
                        let hovered = view.is_hover(Hit::ModalClearField(row.index));
                        let fill = if selected {
                            view.pal.accent_soft
                        } else if hovered {
                            view.pal.hover
                        } else {
                            view.pal.subtle
                        };
                        let border = if selected {
                            view.pal.accent
                        } else {
                            view.pal.border
                        };
                        view.fill_round(clear, RADIUS_CONTROL, fill);
                        view.stroke_round(clear, RADIUS_CONTROL, border, 1.0);
                        view.text(
                            RectF::new(clear.x, clear.y + 5.0, clear.w, 18.0),
                            "Not set",
                            TextStyle::new(10.0, 600),
                            if selected {
                                view.pal.accent
                            } else {
                                view.pal.text
                            },
                            TextAlign::Center,
                        );
                        view.register_hit(Hit::ModalClearField(row.index), clear);
                    }
                }
            } else {
                for (line_index, line) in row.chips.iter().enumerate() {
                    let chip_y = row_y + 24.0 + line_index as f32 * 28.0;
                    let mut cursor_x = rect.x + 24.0;
                    for chip in line {
                        let chip_rect = RectF::new(cursor_x, chip_y, chip.width, 24.0);
                        let hit = Hit::ModalChoice(row.index, chip.option);
                        let hovered = view.is_hover(hit);
                        let neutral_selected = chip.selected && chip.option == usize::MAX;
                        let (bg, border, text_color) = if neutral_selected {
                            (view.pal.hover, view.pal.muted, view.pal.text)
                        } else if chip.selected {
                            (view.pal.accent_soft, view.pal.accent, view.pal.accent)
                        } else if hovered {
                            (view.pal.hover, view.pal.border, view.pal.text)
                        } else {
                            (view.pal.subtle, view.pal.border, view.pal.text)
                        };
                        if visible(chip_y, 24.0) {
                            view.fill_round(chip_rect, RADIUS_CONTROL, bg);
                            view.stroke_round(
                                chip_rect,
                                RADIUS_CONTROL,
                                border,
                                if chip.selected { 1.5 } else { 1.0 },
                            );
                            view.text(
                                RectF::new(chip_rect.x, chip_rect.y + 4.0, chip_rect.w, 18.0),
                                &chip.label,
                                TextStyle::new(10.5, 600),
                                text_color,
                                TextAlign::Center,
                            );
                            view.register_hit(hit, chip_rect);
                        }
                        cursor_x += chip.width + 6.0;
                    }
                }
            }
        }
        view.pop_clip();
        if max_scroll > 0.0 {
            let track = RectF::new(rect.x + rect.w - 14.0, content_top, 4.0, viewport_h);
            view.fill_round(track, RADIUS_NONE, view.pal.subtle);
            let thumb_h = (viewport_h * viewport_h / total.max(1.0)).max(24.0);
            let thumb_y = content_top + (scroll / max_scroll) * (viewport_h - thumb_h);
            view.fill_round(
                RectF::new(track.x, thumb_y, track.w, thumb_h),
                RADIUS_NONE,
                view.pal.muted,
            );
        }
        if let Some(error) = &editor.error {
            view.text(
                RectF::new(rect.x + 24.0, error_y + 2.0, rect.w - 48.0, 20.0),
                error,
                TextStyle::new(10.5, 600),
                view.pal.red,
                TextAlign::Left,
            );
        }
        view.button(
            Hit::ModalCancel,
            RectF::new(rect.x + 24.0, button_y, 92.0, 30.0),
            "Cancel",
            false,
        );
        view.button(
            Hit::ModalConfirm,
            RectF::new(rect.x + rect.w - 136.0, button_y, 112.0, 30.0),
            "Save",
            true,
        );
    }
}

impl ModalView {
    fn profile_import(
        view: &mut View<'_>,
        import: &crate::profile::ProfileImportState,
        screen_w: f32,
        screen_h: f32,
    ) {
        use crate::profile::{ChangeStatus, ImportPhase};
        let card_w = 660.0_f32.min(screen_w - 40.0);
        let card_h = (screen_h - 40.0).clamp(280.0, 580.0);
        let rect = RectF::new(
            ((screen_w - card_w) * 0.5).max(10.0),
            ((screen_h - card_h) * 0.5).max(10.0),
            card_w,
            card_h,
        );
        Self::card(view, rect);
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 16.0, rect.w - 44.0, 26.0),
            &abbreviate(&format!("Import profile {}", import.file_name), 70),
            TextStyle::new(15.5, 700),
            view.pal.text,
            TextAlign::Left,
        );
        let subtitle = match import.phase {
            ImportPhase::Rejected => "Profile rejected — no writes were sent".to_string(),
            ImportPhase::Preview => format!(
                "{} change(s) · {} warning(s) · model {} · created {}",
                import.plan.changes.len(),
                import.plan.warnings.len(),
                import.plan.model,
                import.plan.created_at
            ),
            ImportPhase::ConfirmRestart => "Confirm this restarting change".into(),
            ImportPhase::Applying => format!(
                "Applying {} of {}…",
                (import.index + 1).min(import.plan.changes.len()),
                import.plan.changes.len()
            ),
            ImportPhase::Finished => format!(
                "Done: {} applied · {} skipped · {} failed",
                import.applied_count(),
                import.skipped_count(),
                import.failed_count()
            ),
            ImportPhase::Failed => "Import stopped on an error".into(),
        };
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 44.0, rect.w - 44.0, 18.0),
            &abbreviate(&subtitle, 110),
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );

        let list_y = rect.y + 72.0;
        let footer_h = 54.0;
        let list_h = (rect.h - 72.0 - footer_h - 12.0).max(60.0);
        let list = RectF::new(rect.x + 22.0, list_y, rect.w - 44.0, list_h);
        let line_h = 22.0;
        let visible = (list.h / line_h).floor().max(1.0) as usize;
        let mut lines: Vec<(String, Color)> = Vec::new();
        match import.phase {
            ImportPhase::Rejected => {
                for error in &import.errors {
                    lines.push((format!("• {error}"), view.pal.red));
                }
            }
            ImportPhase::Preview => {
                for warning in &import.plan.warnings {
                    lines.push((format!("! {warning}"), view.pal.amber));
                }
                for (index, change) in import.plan.changes.iter().enumerate() {
                    let warnings = if change.warnings.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", change.warnings.join(", "))
                    };
                    let text = format!(
                        "{}. {}: {} → {}{}",
                        index + 1,
                        change.path,
                        change.old_text,
                        change.new_text,
                        warnings
                    );
                    let color = if change.risky() {
                        view.pal.amber
                    } else {
                        view.pal.text
                    };
                    lines.push((abbreviate(&text, 120), color));
                }
                if lines.is_empty() {
                    lines.push((
                        "No changes: camera already matches the profile.".into(),
                        view.pal.muted,
                    ));
                }
            }
            ImportPhase::ConfirmRestart => {
                if let Some(change) = import.confirm_change() {
                    lines.push((
                        format!(
                            "{} requires confirmation [{}]",
                            change.path,
                            change.warnings.join(", ")
                        ),
                        view.pal.amber,
                    ));
                    lines.push((
                        format!(
                            "{}: {} → {}",
                            change.label, change.old_text, change.new_text
                        ),
                        view.pal.text,
                    ));
                    if change.restart() {
                        lines.push((
                            "The camera restarts and takes tens of seconds to reappear.".into(),
                            view.pal.muted,
                        ));
                    }
                    if change.destructive() {
                        lines.push((
                            "This change is destructive to camera settings.".into(),
                            view.pal.red,
                        ));
                    }
                }
            }
            ImportPhase::Applying | ImportPhase::Finished | ImportPhase::Failed => {
                if let Some(message) = &import.message {
                    lines.push((message.clone(), view.pal.muted));
                }
                if let Some(error) = &import.error {
                    lines.push((format!("Error: {error}"), view.pal.red));
                }
                for (index, change) in import.plan.changes.iter().enumerate() {
                    let status = import
                        .results
                        .get(index)
                        .map(ChangeStatus::text)
                        .unwrap_or_else(|| "pending".into());
                    let text = format!(
                        "{}. {}: {} → {} · {}",
                        index + 1,
                        change.path,
                        change.old_text,
                        change.new_text,
                        status
                    );
                    let color = match import.results.get(index) {
                        Some(ChangeStatus::Failed(_)) => view.pal.red,
                        Some(ChangeStatus::Skipped(_)) => view.pal.amber,
                        Some(ChangeStatus::Applied) => view.pal.green,
                        _ => view.pal.muted,
                    };
                    lines.push((abbreviate(&text, 120), color));
                }
            }
        }
        let max_scroll = lines.len().saturating_sub(visible);
        let scroll = import.scroll_lines.min(max_scroll);
        if let Some(import_mut) = view.state.profile_modal_mut() {
            import_mut.scroll_lines = scroll;
        }
        view.push_clip(list);
        let mut y = list.y;
        for (text, color) in lines.iter().skip(scroll).take(visible) {
            view.text(
                RectF::new(list.x, y, list.w, line_h - 2.0),
                text,
                TextStyle::new(10.5, 500),
                *color,
                TextAlign::Left,
            );
            y += line_h;
        }
        view.pop_clip();
        if lines.len() > visible {
            view.text(
                RectF::new(list.x, list.y + list.h - 18.0, list.w, 18.0),
                &format!(
                    "lines {}–{} of {} · scroll to view more",
                    scroll + 1,
                    (scroll + visible).min(lines.len()),
                    lines.len()
                ),
                TextStyle::new(9.5, 450),
                view.pal.muted,
                TextAlign::Right,
            );
        }

        let button_y = rect.y + rect.h - 46.0;
        match import.phase {
            ImportPhase::Rejected => {
                view.button(
                    Hit::ProfileCancel,
                    RectF::new(rect.x + rect.w - 122.0, button_y, 100.0, 30.0),
                    "Close",
                    true,
                );
            }
            ImportPhase::Preview => {
                view.button(
                    Hit::ProfileCancel,
                    RectF::new(rect.x + 22.0, button_y, 86.0, 30.0),
                    "Cancel",
                    false,
                );
                view.button(
                    Hit::ProfileExportCurrent,
                    RectF::new(rect.x + 116.0, button_y, 158.0, 30.0),
                    "Export current first",
                    false,
                );
                let apply_label = format!("Apply {} change(s)", import.plan.changes.len());
                view.button(
                    Hit::ProfileApply,
                    RectF::new(rect.x + rect.w - 178.0, button_y, 156.0, 30.0),
                    &apply_label,
                    true,
                );
            }
            ImportPhase::ConfirmRestart => {
                view.button(
                    Hit::ProfileRestartSkip,
                    RectF::new(rect.x + 22.0, button_y, 122.0, 30.0),
                    "Skip this setting",
                    false,
                );
                view.button(
                    Hit::ProfileRestartApply,
                    RectF::new(rect.x + rect.w - 182.0, button_y, 160.0, 30.0),
                    "Apply and continue",
                    true,
                );
            }
            ImportPhase::Applying => {
                view.text(
                    RectF::new(rect.x + 22.0, button_y + 5.0, rect.w - 44.0, 20.0),
                    "Import is running; single-leaf writes are sent in order.",
                    TextStyle::new(10.5, 500),
                    view.pal.muted,
                    TextAlign::Left,
                );
            }
            ImportPhase::Finished | ImportPhase::Failed => {
                view.button(
                    Hit::ProfileCancel,
                    RectF::new(rect.x + rect.w - 122.0, button_y, 100.0, 30.0),
                    "Close",
                    true,
                );
            }
        }
    }
}
