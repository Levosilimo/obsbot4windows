use crate::binding::{ActionView, FieldKind, FieldValue, FieldView, format_json_value};
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{
    RADIUS_CARD, RADIUS_CONTROL, TOGGLE_RADIUS, TYPE_BODY, TYPE_META, TYPE_META_SMALL, TYPE_SECTION,
};
use crate::view::View;
use serde_json::Value;

pub fn field_row_height(field: &FieldView, width: f32) -> f32 {
    match field.kind {
        FieldKind::Bool => 58.0,
        FieldKind::Enum => {
            let rows = estimate_chip_rows(&field.allowed_values(), (width - 310.0).max(180.0));
            42.0 + rows as f32 * 28.0
        }
        FieldKind::List => {
            let items = list_item_count(field);
            (48.0 + items.min(5) as f32 * 20.0).max(58.0)
        }
        _ => 64.0,
    }
}

fn is_sleep_background_action(action: &ActionView) -> bool {
    matches!(
        action.name.as_str(),
        "sleep.background.upload" | "sleep.background.download"
    )
}

pub fn action_card_height(action: &ActionView) -> f32 {
    if is_sleep_background_action(action) {
        return 104.0;
    }
    let mut height = 40.0;
    for param in action.params.values() {
        height += match param.kind {
            FieldKind::Bool | FieldKind::Enum => 38.0,
            _ => 40.0,
        };
    }
    if action.requires.iter().any(|requirement| !requirement.met) {
        height += 20.0;
    }
    height + 44.0
}

fn estimate_chip_rows(values: &[String], available: f32) -> usize {
    if values.is_empty() {
        return 1;
    }
    let mut rows = 1usize;
    let mut cursor = 0.0_f32;
    for value in values {
        let display = value_label(value);
        let width = display.chars().count() as f32 * 6.4 + 24.0;
        if cursor > 0.0 && cursor + width > available {
            rows += 1;
            cursor = 0.0;
        }
        cursor += width + 6.0;
    }
    rows
}

fn list_item_count(field: &FieldView) -> usize {
    match &field.value {
        FieldValue::Complex(text) => serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|value| value.as_array().map(Vec::len))
            .unwrap_or(0),
        _ => 0,
    }
}

pub fn value_label(value: &str) -> String {
    match value {
        "true" => "On".into(),
        "false" => "Off".into(),
        other => {
            let text = other.replace(['_', '-'], " ");
            let mut chars = text.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

fn composite_text(field: &FieldView, value: &Value) -> String {
    if let Value::Object(object) = value {
        let mut parts = Vec::new();
        for component in &field.components {
            if let Some(number) = object.get(&component.key).and_then(Value::as_f64) {
                let raw = component
                    .precision
                    .map(|precision| obsbot_proto::values::rounded(number, precision))
                    .map(|value| format!("{value}"))
                    .unwrap_or_else(|| format!("{number}"));
                let unit = component
                    .unit
                    .as_ref()
                    .map(|unit| format!(" {unit}"))
                    .unwrap_or_default();
                parts.push(format!("{} {raw}{unit}", component.label));
            }
        }
        if !parts.is_empty() {
            return parts.join(" · ");
        }
    }
    format_json_value(value)
}

pub fn display_value(view: &View<'_>, path: &str, field: &FieldView) -> String {
    if let Some(draft) = view.state.field_draft(path) {
        return draft_text(field, draft);
    }
    match field.kind {
        FieldKind::Number => field.value_text(),
        FieldKind::Bool => field.value_text(),
        FieldKind::Enum => field
            .text_value()
            .map(value_label)
            .unwrap_or_else(|| field.value_text()),
        FieldKind::String => field.value_text(),
        FieldKind::Range
        | FieldKind::Pose
        | FieldKind::Point
        | FieldKind::Box
        | FieldKind::List
        | FieldKind::Other => {
            if let FieldValue::Complex(text) = &field.value
                && let Ok(value) = serde_json::from_str::<Value>(text)
            {
                if field.kind == FieldKind::List {
                    return list_summary(&value);
                }
                return composite_text(field, &value);
            }
            field.value_text()
        }
    }
}

fn draft_text(field: &FieldView, draft: &Value) -> String {
    match draft {
        Value::Null => "Not set".into(),
        Value::Bool(flag) => if *flag { "On" } else { "Off" }.into(),
        Value::Number(number) => field.value_with_number(number.as_f64().unwrap_or(0.0)),
        Value::String(text) => text.clone(),
        other
            if matches!(
                field.kind,
                FieldKind::Range | FieldKind::Pose | FieldKind::Point | FieldKind::Box
            ) =>
        {
            composite_text(field, other)
        }
        other => format_json_value(other),
    }
}

fn list_summary(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return format_json_value(value);
    };
    if items.is_empty() {
        return "No entries".into();
    }
    format!("{} entries", items.len())
}

fn list_line(item: &Value) -> String {
    if let Value::Object(object) = item {
        object
            .iter()
            .map(|(key, value)| {
                let rendered = match value {
                    Value::Object(inner) => inner
                        .iter()
                        .map(|(component, number)| {
                            format!("{component} {}", format_json_value(number))
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                    Value::String(text) => text.clone(),
                    other => format_json_value(other),
                };
                format!("{key} {rendered}")
            })
            .collect::<Vec<_>>()
            .join(" · ")
    } else {
        format_json_value(item)
    }
}

pub fn draw_field_row(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    rect: RectF,
) {
    let (x, y, width, height) = (rect.x, rect.y, rect.w, rect.h);
    view.line((x, y), (x + width, y), view.pal.border, 1.0);
    let label_w = 270.0_f32.min(width * 0.38);
    let reason = view.state.field_disable_reason(path);
    view.text(
        RectF::new(x + 4.0, y + 8.0, label_w - 8.0, 20.0),
        &abbreviate(&field.label, 34),
        TextStyle::new(TYPE_SECTION, 650),
        if reason.is_some() {
            view.pal.muted
        } else {
            view.pal.text
        },
        TextAlign::Left,
    );
    let mut notes = Vec::new();
    if let Some(draft) = view.state.field_draft(path) {
        notes.push(format!("Draft {}", draft_text(field, draft)));
    }
    let state_note = field.row_state_text();
    if !state_note.is_empty() {
        notes.push(state_note);
    }
    if let Some(reason) = &reason {
        notes.push(reason.clone());
    }
    let destructive = field
        .warnings
        .iter()
        .any(|warning| warning == "destructive");
    let detail_color = if destructive {
        view.pal.red
    } else if reason.is_some() || !field.warnings.is_empty() {
        view.pal.amber
    } else {
        view.pal.muted
    };
    view.text(
        RectF::new(x + 4.0, y + 29.0, label_w - 8.0, 28.0),
        &abbreviate(&notes.join(" · "), 88),
        TextStyle::new(TYPE_META_SMALL, 450),
        detail_color,
        TextAlign::Left,
    );
    let controls_x = x + label_w + 8.0;
    let controls_w = width - label_w - 16.0;
    match field.kind {
        FieldKind::Bool => draw_bool_field(view, index, path, field, controls_x, y, controls_w),
        FieldKind::Enum => draw_enum_field(view, index, path, field, controls_x, y, controls_w),
        FieldKind::Number => draw_number_field(view, index, path, field, controls_x, y, controls_w),
        FieldKind::Range | FieldKind::Pose | FieldKind::Point | FieldKind::Box => {
            draw_composite_field(view, index, path, field, controls_x, y, controls_w)
        }
        FieldKind::String => draw_string_field(view, index, path, field, controls_x, y, controls_w),
        FieldKind::List => draw_list_field(view, path, field, controls_x, y, controls_w, height),
        FieldKind::Other => {
            let text = display_value(view, path, field);
            view.text(
                RectF::new(controls_x, y + 22.0, controls_w, 20.0),
                &abbreviate(&text, 70),
                TextStyle::new(11.0, 500),
                view.pal.text,
                TextAlign::Left,
            );
        }
    }
}

fn draw_bool_field(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    _width: f32,
) {
    let current = field.boolean().unwrap_or(false);
    let disabled = view.hit_disabled_reason(Hit::FieldToggle(index)).is_some();
    let toggle = RectF::new(x, y + 18.0, 44.0, 24.0);
    let bg = if disabled {
        view.pal.border
    } else if current {
        view.pal.accent
    } else {
        view.pal.border
    };
    view.fill_round(toggle, TOGGLE_RADIUS, bg);
    let knob_x = toggle.x + if current { 32.0 } else { 12.0 };
    view.circle((knob_x, toggle.y + 12.0), 8.0, view.pal.white);
    view.text(
        RectF::new(x + 56.0, y + 19.0, 320.0, 18.0),
        if current { "On" } else { "Off" },
        TextStyle::new(TYPE_BODY, 500),
        view.pal.muted,
        TextAlign::Left,
    );
    let _ = path;
    view.register_hit(
        Hit::FieldToggle(index),
        RectF::new(toggle.x - 6.0, y + 8.0, 300.0, 42.0),
    );
}

fn draw_enum_field(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    width: f32,
) {
    let current = field.text_value().map(str::to_string).or_else(|| {
        view.state
            .field_draft(path)
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let values = field.allowed_values();
    if values.is_empty() {
        let text = display_value(view, path, field);
        view.text(
            RectF::new(x, y + 22.0, width, 20.0),
            &text,
            TextStyle::new(11.0, 500),
            view.pal.text,
            TextAlign::Left,
        );
        return;
    }
    let mut cursor_x = x;
    let mut cursor_y = y + 10.0;
    let max_x = x + width;
    for (option, value) in values.iter().enumerate() {
        let label = value_label(value);
        let (measured, _) = view.measure_text(&label, TextStyle::new(10.5, 600));
        let chip_w = measured + 22.0;
        if cursor_x + chip_w > max_x && cursor_x > x {
            cursor_x = x;
            cursor_y += 28.0;
        }
        let hit = Hit::FieldChoice(index, option);
        let disabled = view.hit_disabled_reason(hit).is_some();
        let selected = current.as_deref() == Some(value.as_str());
        let hovered = view.is_hover(hit) && !disabled;
        let (bg, border, text_color) = if selected {
            (view.pal.accent_soft, view.pal.accent, view.pal.accent)
        } else if disabled {
            (view.pal.subtle, view.pal.border, view.pal.muted)
        } else if hovered {
            (view.pal.hover, view.pal.border, view.pal.text)
        } else {
            (view.pal.subtle, view.pal.border, view.pal.text)
        };
        let chip = RectF::new(cursor_x, cursor_y, chip_w, 23.0);
        view.fill_round(chip, RADIUS_CONTROL, bg);
        view.stroke_round(
            chip,
            RADIUS_CONTROL,
            border,
            if selected { 1.5 } else { 1.0 },
        );
        view.text(
            RectF::new(chip.x, chip.y + 3.0, chip.w, 18.0),
            &label,
            TextStyle::new(TYPE_META, 600),
            text_color,
            TextAlign::Center,
        );
        view.register_hit(hit, chip);
        cursor_x += chip_w + 6.0;
    }
}

fn draw_number_field(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    width: f32,
) {
    let editable = field.has_value_editor();
    if field.readonly {
        let value_rect = RectF::new(x, y + 16.0, 160.0, 26.0);
        draw_value_box(view, value_rect, &display_value(view, path, field));
        return;
    }
    view.button(
        Hit::FieldStep(index, -1),
        RectF::new(x, y + 16.0, 28.0, 26.0),
        "−",
        false,
    );
    let value_rect = RectF::new(x + 34.0, y + 16.0, 112.0, 26.0);
    draw_value_box(view, value_rect, &display_value(view, path, field));
    if editable {
        view.register_hit(Hit::FieldEdit(index), value_rect);
    }
    view.button(
        Hit::FieldStep(index, 1),
        RectF::new(x + 152.0, y + 16.0, 28.0, 26.0),
        "+",
        false,
    );
    let mut action_x = x + 188.0;
    draw_apply_button(view, index, path, field, action_x, y + 16.0);
    action_x += 70.0;
    if (field.nullable || field.writable_null) && action_x + 58.0 <= x + width {
        view.button(
            Hit::FieldClear(index),
            RectF::new(action_x, y + 16.0, 58.0, 26.0),
            "Clear",
            false,
        );
    }
}

fn draw_apply_button(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
) {
    let pending = field.pending.as_ref().is_some_and(|pending| {
        view.state
            .field_draft(path)
            .is_some_and(|draft| obsbot_proto::values::same(pending, draft))
    });
    let label = if pending { "Pending" } else { "Apply" };
    view.button(
        Hit::FieldApply(index),
        RectF::new(x, y, 64.0, 26.0),
        label,
        true,
    );
}

fn draw_value_box(view: &mut View<'_>, rect: RectF, text: &str) {
    view.fill_round(rect, RADIUS_CONTROL, view.pal.subtle);
    view.stroke_round(rect, RADIUS_CONTROL, view.pal.border, 1.0);
    view.text(
        RectF::new(rect.x + 9.0, rect.y + 5.0, rect.w - 18.0, 18.0),
        &abbreviate(text, 30),
        TextStyle::new(11.0, 600),
        view.pal.text,
        TextAlign::Left,
    );
}

fn draw_composite_field(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    width: f32,
) {
    let text = display_value(view, path, field);
    let box_w = (width - 150.0).clamp(160.0, 380.0);
    let value_rect = RectF::new(x, y + 16.0, box_w, 26.0);
    draw_value_box(view, value_rect, &text);
    if field.has_value_editor() {
        view.register_hit(Hit::FieldEdit(index), value_rect);
        let mut action_x = x + box_w + 8.0;
        draw_apply_button(view, index, path, field, action_x, y + 16.0);
        action_x += 70.0;
        if (field.nullable || field.writable_null) && action_x + 58.0 <= x + width {
            view.button(
                Hit::FieldClear(index),
                RectF::new(action_x, y + 16.0, 58.0, 26.0),
                "Clear",
                false,
            );
        }
    }
}

fn draw_string_field(
    view: &mut View<'_>,
    index: usize,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    width: f32,
) {
    let text = display_value(view, path, field);
    let box_w = (width - 150.0).clamp(180.0, 360.0);
    let value_rect = RectF::new(x, y + 16.0, box_w, 26.0);
    draw_value_box(view, value_rect, &text);
    if field.has_value_editor() {
        view.register_hit(Hit::FieldEdit(index), value_rect);
        let action_x = x + box_w + 8.0;
        draw_apply_button(view, index, path, field, action_x, y + 16.0);
    }
}

fn draw_list_field(
    view: &mut View<'_>,
    path: &str,
    field: &FieldView,
    x: f32,
    y: f32,
    width: f32,
    _height: f32,
) {
    let FieldValue::Complex(text) = &field.value else {
        view.text(
            RectF::new(x, y + 18.0, width, 20.0),
            &field.value_text(),
            TextStyle::new(11.0, 500),
            view.pal.text,
            TextAlign::Left,
        );
        return;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        view.text(
            RectF::new(x, y + 18.0, width, 20.0),
            &abbreviate(text, 70),
            TextStyle::new(11.0, 500),
            view.pal.text,
            TextAlign::Left,
        );
        return;
    };
    let Some(items) = value.as_array() else {
        return;
    };
    if items.is_empty() {
        view.text(
            RectF::new(x, y + 18.0, width, 20.0),
            "No entries",
            TextStyle::new(11.0, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        return;
    }
    let _ = path;
    for (row, item) in items.iter().take(5).enumerate() {
        view.text(
            RectF::new(x, y + 12.0 + row as f32 * 20.0, width, 20.0),
            &abbreviate(&list_line(item), 96),
            TextStyle::new(TYPE_BODY, 500),
            view.pal.text,
            TextAlign::Left,
        );
    }
    if items.len() > 5 {
        view.text(
            RectF::new(x, y + 12.0 + 100.0, width, 18.0),
            &format!("… {} more", items.len() - 5),
            TextStyle::new(TYPE_META, 500),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}

pub fn draw_action_card(
    view: &mut View<'_>,
    index: usize,
    action: &ActionView,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    view.fill_round(
        RectF::new(x, y, width, height),
        RADIUS_CARD,
        view.pal.subtle,
    );
    view.stroke_round(
        RectF::new(x, y, width, height),
        RADIUS_CARD,
        view.pal.border,
        1.0,
    );
    view.text(
        RectF::new(x + 14.0, y + 10.0, width - 28.0, 22.0),
        &abbreviate(&action.label, 60),
        TextStyle::new(TYPE_SECTION, 650),
        view.pal.text,
        TextAlign::Left,
    );
    if !action.warning.is_empty() {
        let mut wx = x + width - 14.0;
        for warning in action.warning.iter().rev() {
            let text = warning_label(warning);
            let (measured, _) = view.measure_text(text, TextStyle::new(TYPE_META_SMALL, 650));
            let chip_w = measured + 18.0;
            wx -= chip_w;
            let chip = RectF::new(wx, y + 10.0, chip_w, 20.0);
            let danger = warning == "destructive";
            view.fill_round(
                chip,
                RADIUS_CONTROL,
                if danger {
                    view.pal.red_soft
                } else {
                    view.pal.accent_soft
                },
            );
            view.text(
                RectF::new(chip.x, chip.y + 2.0, chip.w, 16.0),
                text,
                TextStyle::new(TYPE_META_SMALL, 650),
                if danger {
                    view.pal.red
                } else {
                    view.pal.accent
                },
                TextAlign::Center,
            );
            wx -= 6.0;
        }
    }
    if is_sleep_background_action(action) {
        let upload = action.name == "sleep.background.upload";
        let mut cursor_y = y + 38.0;
        if let Some(requirement) = action.requires.iter().find(|requirement| !requirement.met) {
            view.text(
                RectF::new(x + 14.0, cursor_y + 2.0, width - 28.0, 18.0),
                &format!("Disabled: {}", requirement.text),
                TextStyle::new(10.0, 500),
                view.pal.amber,
                TextAlign::Left,
            );
            cursor_y += 20.0;
        }
        if let Some(reason) = view.state.action_disable_reason(&action.name) {
            view.text(
                RectF::new(x + 14.0, cursor_y + 2.0, width - 28.0, 18.0),
                &format!("Disabled: {reason}"),
                TextStyle::new(10.0, 500),
                view.pal.amber,
                TextAlign::Left,
            );
            cursor_y += 20.0;
        }
        let button_y = cursor_y + 8.0;
        view.button(
            Hit::ActionRun(index),
            RectF::new(x + 14.0, button_y, 140.0, 28.0),
            if upload {
                "Upload image…"
            } else {
                "Download image…"
            },
            upload,
        );
        let hint = if upload {
            "JPG, PNG or BMP · slot 0"
        } else {
            "Save current slot 0 image"
        };
        view.text(
            RectF::new(x + 164.0, button_y + 5.0, width - 178.0, 18.0),
            &abbreviate(hint, 60),
            TextStyle::new(TYPE_META, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        return;
    }
    let mut cursor_y = y + 38.0;
    for (param_index, (name, param)) in action.params.iter().enumerate() {
        let row_h = match param.kind {
            FieldKind::Bool | FieldKind::Enum => 38.0,
            _ => 40.0,
        };
        draw_action_param(
            view,
            index,
            param_index,
            name,
            param,
            RectF::new(x + 14.0, cursor_y, width - 28.0, row_h),
        );
        cursor_y += row_h;
    }
    if let Some(requirement) = action.requires.iter().find(|requirement| !requirement.met) {
        view.text(
            RectF::new(x + 14.0, cursor_y + 2.0, width - 28.0, 18.0),
            &format!("Disabled: {}", requirement.text),
            TextStyle::new(10.0, 500),
            view.pal.amber,
            TextAlign::Left,
        );
        cursor_y += 20.0;
    }
    if let Some(reason) = view.state.action_disable_reason(&action.name) {
        view.text(
            RectF::new(x + 14.0, cursor_y + 2.0, width - 28.0, 18.0),
            &format!("Disabled: {reason}"),
            TextStyle::new(10.0, 500),
            view.pal.amber,
            TextAlign::Left,
        );
        cursor_y += 20.0;
    }
    let button_y = cursor_y + 8.0;
    view.button(
        Hit::ActionRun(index),
        RectF::new(x + 14.0, button_y, 82.0, 28.0),
        "Run",
        false,
    );
    let hint = if action.params.is_empty() {
        "No parameters".to_string()
    } else {
        format!(
            "{} parameter(s) · blank optional values are omitted",
            action.params.len()
        )
    };
    view.text(
        RectF::new(x + 106.0, button_y + 5.0, width - 120.0, 18.0),
        &abbreviate(&hint, 80),
        TextStyle::new(TYPE_META, 450),
        view.pal.muted,
        TextAlign::Left,
    );
}

fn warning_label(warning: &str) -> &'static str {
    crate::binding::warning_label(warning)
}

fn draw_action_param(
    view: &mut View<'_>,
    action_index: usize,
    param_index: usize,
    name: &str,
    param: &crate::binding::ParamView,
    rect: RectF,
) {
    let (x, y, width) = (rect.x, rect.y, rect.w);
    let suffix = if param.optional { " (optional)" } else { "" };
    view.text(
        RectF::new(x, y + 8.0, 230.0, 20.0),
        &abbreviate(&format!("{}{}", param.label, suffix), 40),
        TextStyle::new(11.5, 600),
        view.pal.text,
        TextAlign::Left,
    );
    let controls_x = x + 240.0;
    let controls_w = (width - 240.0).max(120.0);
    let action_name = view
        .state
        .current_action_name(action_index)
        .map(str::to_string)
        .unwrap_or_default();
    if param.kind == FieldKind::Number {
        view.button(
            Hit::ActionParamStep(action_index, param_index, -1),
            RectF::new(controls_x, y + 6.0, 26.0, 26.0),
            "−",
            false,
        );
        let value_text = view
            .state
            .action_draft(&action_name, name)
            .map(|value| {
                let number = value.as_f64().unwrap_or(0.0);
                let precision = param.precision;
                let raw = precision
                    .map(|precision| obsbot_proto::values::rounded(number, precision))
                    .map(|value| format!("{value}"))
                    .unwrap_or_else(|| format!("{number}"));
                let unit = param
                    .unit
                    .as_ref()
                    .map(|unit| format!(" {unit}"))
                    .unwrap_or_default();
                format!("{raw}{unit}")
            })
            .unwrap_or_else(|| {
                if param.optional {
                    "not set".into()
                } else {
                    "required".into()
                }
            });
        let box_rect = RectF::new(controls_x + 32.0, y + 6.0, 122.0, 26.0);
        draw_value_box(view, box_rect, &value_text);
        view.register_hit(Hit::ActionParamEdit(action_index, param_index), box_rect);
        view.button(
            Hit::ActionParamStep(action_index, param_index, 1),
            RectF::new(controls_x + 160.0, y + 6.0, 26.0, 26.0),
            "+",
            false,
        );
        if param.optional || param.nullable || param.writable_null {
            view.button(
                Hit::ActionParamClear(action_index, param_index),
                RectF::new(controls_x + 192.0, y + 6.0, 54.0, 26.0),
                "Clear",
                false,
            );
        }
        return;
    }
    if matches!(param.kind, FieldKind::Bool | FieldKind::Enum) {
        let values = if param.kind == FieldKind::Bool {
            if param.writable_values.is_empty() {
                vec!["true".to_string(), "false".to_string()]
            } else {
                param.writable_values.clone()
            }
        } else if param.writable_values.is_empty() {
            param.values.clone()
        } else {
            param.writable_values.clone()
        };
        let current = view
            .state
            .action_draft(&action_name, name)
            .and_then(|value| match value {
                Value::Bool(flag) => Some(if *flag { "true" } else { "false" }.to_string()),
                Value::String(text) => Some(text.clone()),
                _ => None,
            });
        let mut cursor_x = controls_x;
        let max_x = controls_x + controls_w;
        for (option, value) in values.iter().enumerate() {
            let label = value_label(value);
            let (measured, _) = view.measure_text(&label, TextStyle::new(10.5, 600));
            let chip_w = measured + 20.0;
            if cursor_x + chip_w > max_x && cursor_x > controls_x {
                break;
            }
            let hit = Hit::ActionChoice(action_index, param_index, option);
            let disabled = view.hit_disabled_reason(hit).is_some();
            let selected = current.as_deref() == Some(value.as_str());
            let hovered = view.is_hover(hit) && !disabled;
            let (bg, border, text_color) = if selected {
                (view.pal.accent_soft, view.pal.accent, view.pal.accent)
            } else if disabled {
                (view.pal.subtle, view.pal.border, view.pal.muted)
            } else if hovered {
                (view.pal.hover, view.pal.border, view.pal.text)
            } else {
                (view.pal.card, view.pal.border, view.pal.text)
            };
            let chip = RectF::new(cursor_x, y + 6.0, chip_w, 24.0);
            view.fill_round(chip, RADIUS_CONTROL, bg);
            view.stroke_round(
                chip,
                RADIUS_CONTROL,
                border,
                if selected { 1.5 } else { 1.0 },
            );
            view.text(
                RectF::new(chip.x, chip.y + 4.0, chip.w, 18.0),
                &label,
                TextStyle::new(10.5, 600),
                text_color,
                TextAlign::Center,
            );
            view.register_hit(hit, chip);
            cursor_x += chip_w + 6.0;
        }
        if param.optional || param.nullable || param.writable_null {
            let clear_x = (max_x - 54.0).max(x + 14.0);
            view.button(
                Hit::ActionParamClear(action_index, param_index),
                RectF::new(clear_x, y + 6.0, 54.0, 24.0),
                "Clear",
                false,
            );
        }
        return;
    }
    let draft = view.state.action_draft(&action_name, name).cloned();
    let value_text = match draft {
        Some(Value::String(text)) => text,
        Some(Value::Null) => "not set".into(),
        Some(Value::Number(number)) => format!("{number}"),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(value) => {
            if let Value::Object(object) = &value {
                object
                    .iter()
                    .map(|(key, value)| format!("{key} {}", format_json_value(value)))
                    .collect::<Vec<_>>()
                    .join(" · ")
            } else {
                format_json_value(&value)
            }
        }
        None => {
            if param.optional {
                "not set".into()
            } else {
                "required".into()
            }
        }
    };
    let box_w = (controls_w - 70.0).clamp(120.0, 340.0);
    let box_rect = RectF::new(controls_x, y + 6.0, box_w, 26.0);
    draw_value_box(view, box_rect, &value_text);
    view.register_hit(Hit::ActionParamEdit(action_index, param_index), box_rect);
    if param.optional || param.nullable || param.writable_null {
        view.button(
            Hit::ActionParamClear(action_index, param_index),
            RectF::new(controls_x + box_w + 8.0, y + 6.0, 54.0, 26.0),
            "Clear",
            false,
        );
    }
}
