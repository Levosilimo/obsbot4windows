use crate::editor::{EditorState, ModalState};
use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{CARD_RADIUS, Color};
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
            RectF::new(0.0, 0.0, layout.content_w + 244.0, layout.client_h),
            0.0,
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
        view.fill_round(rect, CARD_RADIUS, view.pal.card);
        view.stroke_round(rect, CARD_RADIUS, view.pal.border, 1.5);
    }

    fn editor(view: &mut View<'_>, editor: &EditorState, screen_w: f32, screen_h: f32) {
        let card_w = 560.0_f32.min(screen_w - 40.0);
        let error_h = if editor.error.is_some() { 26.0 } else { 0.0 };
        let hint_h = 24.0;
        let fields_h = editor.fields.len().max(1) as f32 * 58.0;
        let card_h = 96.0 + hint_h + fields_h + error_h + 62.0;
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
        let mut y = rect.y + 78.0;
        view.text(
            RectF::new(rect.x + 22.0, y, rect.w - 44.0, 18.0),
            "Tab switches fields · Enter saves · Escape cancels · Ctrl+V pastes",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += hint_h;
        for (index, field) in editor.fields.iter().enumerate() {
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
            view.fill_round(input, 7.0, view.pal.subtle);
            view.stroke_round(
                input,
                7.0,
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
            view.text(
                RectF::new(input.x + 10.0, input.y + 6.0, input.w - 60.0, 18.0),
                &abbreviate(&field.text, 70),
                TextStyle::new(12.0, 600),
                view.pal.text,
                TextAlign::Left,
            );
            if focused {
                let prefix: String = field.text.chars().take(field.caret_chars()).collect();
                let (width, _) = view.measure_text(&prefix, TextStyle::new(12.0, 600));
                let caret_x = (input.x + 11.0 + width).min(input.x + input.w - 10.0);
                view.line(
                    (caret_x, input.y + 6.0),
                    (caret_x, input.y + 24.0),
                    view.pal.accent,
                    1.5,
                );
            }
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
                view.focus_ring(Hit::ModalField(index), input, 7.0);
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
            y += 58.0;
        }
        if let Some(error) = &editor.error {
            view.text(
                RectF::new(rect.x + 22.0, y + 2.0, rect.w - 44.0, 20.0),
                &abbreviate(error, 100),
                TextStyle::new(10.5, 600),
                view.pal.red,
                TextAlign::Left,
            );
        }
        let button_y = rect.y + rect.h - 50.0;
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
