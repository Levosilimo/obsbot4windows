use crate::binding::FieldKind;
use crate::editor::ModalState;
use crate::model::{Hit, RectF, State};
use crate::overlay::OverlayHandle;
use crate::views::label_for_mode;
use accesskit::{Action, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};

const ROOT_ID: NodeId = NodeId(1);
const DIALOG_ID: NodeId = NodeId(2);

pub fn node_id_for_hit(hit: Hit) -> NodeId {
    let text = format!("{hit:?}");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    NodeId(0x1000_0000_0000_0000 | (hash & 0x0fff_ffff_ffff_ffff))
}

pub fn resolve_node_hit(state: &State, node: NodeId) -> Option<Hit> {
    state
        .a11y_hits
        .iter()
        .map(|(hit, _, _)| *hit)
        .find(|hit| node_id_for_hit(*hit) == node)
}

fn bounds(rect: RectF, scale: f32) -> Rect {
    Rect {
        x0: f64::from(rect.x * scale),
        y0: f64::from(rect.y * scale),
        x1: f64::from((rect.x + rect.w) * scale),
        y1: f64::from((rect.y + rect.h) * scale),
    }
}

fn field_label(state: &State, index: usize) -> String {
    state
        .current_setting_path(index)
        .and_then(|path| state.field(path))
        .map(|field| field.label.clone())
        .unwrap_or_else(|| format!("Setting {index}"))
}

fn action_label(state: &State, index: usize) -> String {
    state
        .current_action_name(index)
        .and_then(|name| state.action(name))
        .map(|action| action.label.clone())
        .unwrap_or_else(|| format!("Action {index}"))
}

fn param_label(state: &State, action: usize, param: usize) -> String {
    state
        .panel_action_param(action, param)
        .map(|(_, view)| view.label)
        .unwrap_or_else(|| format!("Parameter {param}"))
}

fn editor_label(state: &State, index: usize) -> String {
    match &state.modal {
        Some(ModalState::Editor(editor)) => editor
            .fields
            .get(index)
            .map(|field| field.label.clone())
            .unwrap_or_else(|| format!("Field {}", index + 1)),
        _ => "Field".into(),
    }
}

fn modal_node(state: &State) -> Option<Node> {
    match &state.modal {
        Some(ModalState::Confirm {
            title,
            message,
            danger,
            ..
        }) => {
            let mut node = Node::new(if *danger {
                Role::AlertDialog
            } else {
                Role::Dialog
            });
            node.set_label(title.clone());
            node.set_description(message.clone());
            node.set_modal();
            Some(node)
        }
        Some(ModalState::Editor(editor)) => {
            let mut node = Node::new(Role::Dialog);
            node.set_label(editor.title.clone());
            node.set_description(editor.message.clone());
            node.set_modal();
            Some(node)
        }
        Some(ModalState::ProfileImport(import)) => {
            let rejected = matches!(
                import.phase,
                crate::profile::ImportPhase::Rejected | crate::profile::ImportPhase::Failed
            );
            let mut node = Node::new(if rejected {
                Role::AlertDialog
            } else {
                Role::Dialog
            });
            node.set_label(format!("Import profile {}", import.file_name));
            let description = import
                .message
                .clone()
                .or_else(|| import.error.clone())
                .unwrap_or_else(|| {
                    format!(
                        "{} change(s), {} warning(s)",
                        import.plan.changes.len(),
                        import.plan.warnings.len()
                    )
                });
            node.set_description(description);
            node.set_modal();
            Some(node)
        }
        None => None,
    }
}

pub(crate) fn hit_name(state: &State, hit: Hit) -> String {
    match hit {
        Hit::Theme => "Toggle theme".into(),
        Hit::Sleep => {
            if state.asleep {
                "Wake camera".into()
            } else {
                "Sleep camera".into()
            }
        }
        Hit::StopTracking => "Stop tracking".into(),
        Hit::TrackingMode(index) => state
            .tracking_modes
            .get(index)
            .map(|mode| format!("Tracking mode {}", label_for_mode(mode)))
            .unwrap_or_else(|| format!("Tracking mode {index}")),
        Hit::Center => "Center gimbal".into(),
        Hit::GimbalStop => "Stop gimbal".into(),
        Hit::JogToggle => "Jog mode".into(),
        Hit::ApplyBrightness => "Apply brightness".into(),
        Hit::FrameRate(fps) => format!("Frame rate {fps}"),
        Hit::AutoZoom => "Automatic framing zoom".into(),
        Hit::ExposureMinus => "Decrease exposure time".into(),
        Hit::ExposurePlus => "Increase exposure time".into(),
        Hit::Refresh => "Refresh state".into(),
        Hit::OpenPreview => "Open preview".into(),
        Hit::PreviewDockToggle => {
            if state.preview_dock_collapsed {
                "Show preview dock".into()
            } else {
                "Hide preview dock".into()
            }
        }
        Hit::PreviewPauseInactiveToggle => {
            if state.pause_preview_inactive {
                "Pause preview while inactive: On".into()
            } else {
                "Pause preview while inactive: Off".into()
            }
        }
        Hit::CompactToggle => {
            if state.compact_mode {
                "Use full window".into()
            } else {
                "Use compact window".into()
            }
        }
        Hit::OpenGimbal => "Open gimbal pad".into(),
        Hit::PreviewStart => match state.preview.state {
            crate::preview::PreviewState::Conflict => "Start anyway".into(),
            crate::preview::PreviewState::Error | crate::preview::PreviewState::Unavailable => {
                "Retry preview".into()
            }
            _ => "Start preview".into(),
        },
        Hit::PreviewStop => match state.preview.state {
            crate::preview::PreviewState::Conflict
            | crate::preview::PreviewState::Asleep
            | crate::preview::PreviewState::Unavailable
            | crate::preview::PreviewState::Error => "Cancel preview".into(),
            _ => "Stop preview".into(),
        },
        Hit::PreviewSnapshot => "Save preview snapshot".into(),
        Hit::PreviewFormatMenu => format!("Preview format: {}", state.preview.button_label()),
        Hit::PreviewFormatPreset(index) => state
            .preview
            .format_presets()
            .get(index)
            .map(|preset| preset.label.clone())
            .unwrap_or_else(|| format!("Preview format preset {index}")),
        Hit::OverlayToggle => {
            if state.overlay.visible {
                "Hide preview overlay".into()
            } else {
                "Show preview overlay".into()
            }
        }
        Hit::OverlaySelect(target) => {
            format!("Edit {} area rectangle", target.label().to_lowercase())
        }
        Hit::OverlayGrip(handle) => match handle {
            OverlayHandle::Move => format!(
                "Move {} area rectangle",
                state.overlay.target.label().to_lowercase()
            ),
            other => format!(
                "{} {} area handle",
                state.overlay.target.label(),
                other.label()
            ),
        },
        Hit::OverlayApply => "Apply area ranges".into(),
        Hit::OverlayReset => "Reset area draft".into(),
        Hit::OverlayCancel => "Cancel area draft".into(),
        Hit::ApplyExposure => "Apply exposure time".into(),
        Hit::Nav(index) => state
            .panels
            .get(index)
            .map(|panel| format!("Open {}", panel.label))
            .unwrap_or_else(|| format!("Open panel {index}")),
        Hit::NavGroupToggle(index) => crate::panels::NAV_GROUPS
            .get(index)
            .map(|group| {
                if state.collapsed_nav_groups.contains(group.id) {
                    format!("Expand {} group", group.label)
                } else {
                    format!("Collapse {} group", group.label)
                }
            })
            .unwrap_or_else(|| format!("Toggle navigation group {index}")),
        Hit::OverviewReset => state
            .action("factory_reset")
            .map(|action| action.label.clone())
            .unwrap_or_else(|| "Factory reset".into()),
        Hit::FieldToggle(index) => field_label(state, index),
        Hit::FieldChoice(index, option) => {
            let label = field_label(state, index);
            let value = state
                .current_setting_path(index)
                .and_then(|path| state.field(path))
                .and_then(|field| field.allowed_values().get(option).cloned())
                .unwrap_or_else(|| format!("Option {}", option + 1));
            format!("{label}: {value}")
        }
        Hit::FieldStep(index, direction) => format!(
            "{} {}",
            if direction < 0 {
                "Decrease"
            } else {
                "Increase"
            },
            field_label(state, index)
        ),
        Hit::FieldEdit(index) => format!("Edit {}", field_label(state, index)),
        Hit::FieldApply(index) => format!("Apply {}", field_label(state, index)),
        Hit::FieldClear(index) => format!("Clear {}", field_label(state, index)),
        Hit::ActionRun(index) => action_label(state, index),
        Hit::ActionChoice(index, param, option) => {
            let action = action_label(state, index);
            let param_name = param_label(state, index, param);
            let value = state
                .panel_action_param(index, param)
                .and_then(|(_, view)| view.values.get(option).cloned())
                .unwrap_or_else(|| format!("Option {}", option + 1));
            format!("{action} {param_name}: {value}")
        }
        Hit::ActionParamEdit(index, param) => {
            format!(
                "Edit {} {}",
                action_label(state, index),
                param_label(state, index, param)
            )
        }
        Hit::ActionParamStep(index, param, direction) => format!(
            "{} {} {}",
            if direction < 0 {
                "Decrease"
            } else {
                "Increase"
            },
            action_label(state, index),
            param_label(state, index, param)
        ),
        Hit::ActionParamClear(index, param) => {
            format!(
                "Clear {} {}",
                action_label(state, index),
                param_label(state, index, param)
            )
        }
        Hit::ModalConfirm => match &state.modal {
            Some(ModalState::Confirm { confirm_label, .. }) => confirm_label.clone(),
            Some(ModalState::Editor(_)) => "Save".into(),
            Some(ModalState::ProfileImport(_)) => "Apply profile".into(),
            None => "Confirm".into(),
        },
        Hit::ModalCancel => "Cancel".into(),
        Hit::ModalField(index) => editor_label(state, index),
        Hit::DiagnosticsAutostart => {
            if state.diagnostics.autostart {
                "Disable Start with Windows".into()
            } else {
                "Enable Start with Windows".into()
            }
        }
        Hit::DiagnosticsCopyReport => "Copy device report".into(),
        Hit::DiagnosticsCopyLog => "Copy log tail".into(),
        Hit::DiagnosticsOpenLink(index) => state
            .diagnostics
            .links()
            .get(index)
            .map(|(label, _)| format!("Open {label}"))
            .unwrap_or_else(|| "Open project link".into()),
        Hit::BrightnessSlider => "Brightness".into(),
        Hit::GimbalPad => "Gimbal position".into(),
        Hit::ContextMenuItem(index) => state
            .context_menu
            .as_ref()
            .and_then(|menu| menu.entries.get(index))
            .map(|entry| entry.label.clone())
            .unwrap_or_else(|| format!("Menu item {index}")),
        Hit::SettingsSearch => "Search settings".into(),
        Hit::SettingsScopeCommon => "Common settings".into(),
        Hit::SettingsScopeAll => "All settings".into(),
        Hit::SettingsModifiedOnly => "Modified only".into(),
        Hit::SettingsClear => "Clear filters".into(),
        Hit::SectionToggle(index) => {
            let Some(panel) = state.panel() else {
                return format!("Section {index}");
            };
            match crate::filter::section_label_at(state, panel, index) {
                Some(label) if crate::filter::collapsed(state, &panel.id, label) => {
                    format!("Expand {label}")
                }
                Some(label) => format!("Collapse {label}"),
                None => format!("Section {index}"),
            }
        }
        Hit::DirtyFocus(index) => dirty_entry(state, index)
            .map(|entry| format!("Show {}", entry.label))
            .unwrap_or_else(|| format!("Draft {index}")),
        Hit::DirtyReset(index) => dirty_entry(state, index)
            .map(|entry| format!("Reset {} draft", entry.label))
            .unwrap_or_else(|| format!("Reset draft {index}")),
        Hit::UndoLastChange => state
            .settings_undo
            .as_ref()
            .map(|undo| format!("Undo last change: {}", undo.label))
            .unwrap_or_else(|| "Undo last change".into()),
        Hit::DiagnosticsExportProfile => "Export settings profile".into(),
        Hit::DiagnosticsImportProfile => "Import settings profile".into(),
        Hit::ProfileApply => "Apply profile changes".into(),
        Hit::ProfileExportCurrent => "Export current profile first".into(),
        Hit::ProfileRestartApply => "Apply restarting setting".into(),
        Hit::ProfileRestartSkip => "Skip restarting setting".into(),
        Hit::ProfileCancel => "Close profile import".into(),
        Hit::DiagnosticsRunCheck => "Run camera check".into(),
        Hit::DiagnosticsCancelCheck => "Cancel camera check".into(),
        Hit::DiagnosticsCopyCheckReport => "Copy camera check report".into(),
        Hit::ExportSupportBundle => "Export support bundle".into(),
        Hit::CopySupportBundlePath => "Copy support bundle path".into(),
        Hit::UpdateCheck => "Check for updates".into(),
        Hit::UpdateInstall => state
            .update
            .install_label()
            .unwrap_or_else(|| "Install update".into()),
        Hit::CardSaveCurrent(kind) => format!("Save current {}", kind.singular().to_lowercase()),
        Hit::CardRecall(kind, key) => format!(
            "{} {} {}",
            if kind == crate::preset_cards::CardKind::Preset {
                "Recall"
            } else {
                "Go to"
            },
            kind.singular().to_lowercase(),
            key + 1
        ),
        Hit::CardRename(kind, key) => {
            format!("Rename {} {}", kind.singular().to_lowercase(), key + 1)
        }
        Hit::CardDelete(kind, key) => {
            format!("Delete {} {}", kind.singular().to_lowercase(), key + 1)
        }
        Hit::CardSetMode(_, key) => format!("More settings for preset {}", key + 1),
        Hit::CardThumbnail(kind, key) => format!(
            "Capture thumbnail for {} {}",
            kind.singular().to_lowercase(),
            key + 1
        ),
        Hit::CardClearThumbnails => "Clear cached thumbnails".into(),
        Hit::CardAdvancedToggle => "Toggle advanced actions".into(),
        Hit::ModalChoice(index, option) => {
            if let Some(ModalState::Editor(editor)) = &state.modal
                && let Some(field) = editor.fields.get(index)
            {
                let choice = if option == usize::MAX {
                    "Not set".to_string()
                } else if field.kind == FieldKind::Bool {
                    if field.key == "clear" {
                        "Clear".to_string()
                    } else if option == 0 {
                        "On".to_string()
                    } else {
                        "Off".to_string()
                    }
                } else {
                    field
                        .choices
                        .get(option)
                        .map(|value| crate::views::modal::choice_label(value))
                        .unwrap_or_else(|| "Choice".into())
                };
                format!("{}: {choice}", crate::views::modal::field_title(field))
            } else {
                "Choice".into()
            }
        }
        Hit::ModalStep(index, direction) => {
            let label = match &state.modal {
                Some(ModalState::Editor(editor)) => editor
                    .fields
                    .get(index)
                    .map(crate::views::modal::field_title)
                    .unwrap_or_else(|| "Value".into()),
                _ => "Value".into(),
            };
            if direction > 0 {
                format!("Increase {label}")
            } else {
                format!("Decrease {label}")
            }
        }
        Hit::ModalClearField(index) => {
            let label = match &state.modal {
                Some(ModalState::Editor(editor)) => editor
                    .fields
                    .get(index)
                    .map(crate::views::modal::field_title)
                    .unwrap_or_default(),
                _ => String::new(),
            };
            format!("Clear {label}")
        }
    }
}

fn dirty_entry(state: &State, index: usize) -> Option<crate::filter::DirtyEntry> {
    let panel = state.panel()?;
    crate::filter::panel_dirty(state, panel).get(index).cloned()
}

pub fn hit_tooltip(state: &State, hit: Hit) -> String {
    if let Some(reason) = state.hit_disabled_reason(hit) {
        let name = hit_name(state, hit);
        if name.is_empty() {
            return reason;
        }
        return format!("{name}\n{reason}");
    }
    let mut lines = Vec::new();
    match hit {
        Hit::OverlayToggle => {
            lines.push(
                "Toggles the preview tracking box, zone/hand rectangles, pose crosshair and zoom indicator"
                    .into(),
            );
            lines.push(
                "Area mapping is approximate pan/tilt fit and requires explicit Apply".into(),
            );
        }
        Hit::OverlaySelect(target) => {
            lines.push(format!(
                "Selects {} area rectangle for visual editing",
                target.label()
            ));
        }
        Hit::OverlayGrip(handle) => {
            lines.push(format!(
                "Drag {} {}",
                state.overlay.target.label().to_lowercase(),
                handle.label()
            ));
            lines.push("Arrow keys nudge by 1 degree (Shift 5); no writes until Apply".into());
            if let Some((rect, draft)) = state.overlay_display(state.overlay.target) {
                lines.push(format!(
                    "{} · {}",
                    rect.text(),
                    if draft { "draft" } else { "readback" }
                ));
            }
        }
        Hit::OverlayApply => {
            if let Some(reason) = state.overlay_apply_disable_reason() {
                lines.push(reason);
            } else {
                lines.push(
                    "Writes the shown min/max degree ranges through normal settings readback"
                        .into(),
                );
            }
        }
        Hit::OverlayReset | Hit::OverlayCancel => {
            lines.push("Discards the draft and restores the current readback".into());
        }
        Hit::UpdateCheck => {
            lines.push(format!("Current version {}", state.update.current_version));
            lines.push(format!("Endpoint {}", crate::updater::UPDATE_ENDPOINT));
            if let Some(reason) = state.update_check_disable_reason() {
                lines.push(reason);
            }
        }
        Hit::UpdateInstall => {
            if let Some(reason) = state.update_install_disable_reason() {
                lines.push(reason);
            } else {
                lines.push(
                    "Downloads to a temporary installer, verifies the minisign signature against the bundled public key, then launches the signed installer"
                        .into(),
                );
            }
        }
        Hit::BrightnessSlider => {
            if let Some(field) = state.field("image.brightness") {
                lines.push(field.label.to_string());
                lines.push(field.field_detail());
            } else {
                lines.push(hit_name(state, hit));
            }
            lines.push("Double-click resets to the camera default; use Left and Right to adjust, Enter to apply".into());
        }
        Hit::AutoZoom | Hit::FrameRate(_) | Hit::ApplyBrightness | Hit::ApplyExposure => {
            let path = match hit {
                Hit::AutoZoom => "framing.auto_zoom",
                Hit::FrameRate(_) => "image.frame_rate",
                Hit::ApplyBrightness => "image.brightness",
                _ => "exposure.time",
            };
            lines.push(hit_name(state, hit));
            if let Some(field) = state.field(path) {
                lines.push(field.field_detail());
            }
        }
        Hit::GimbalPad => {
            lines.push("Gimbal position".into());
            lines.push(
                "Drag to move, hold for jog, arrows move target, Enter sends gimbal.move".into(),
            );
            lines.push(state.pose_text());
        }
        Hit::FieldToggle(index)
        | Hit::FieldChoice(index, _)
        | Hit::FieldStep(index, _)
        | Hit::FieldEdit(index)
        | Hit::FieldApply(index)
        | Hit::FieldClear(index) => {
            let name = field_label(state, index);
            lines.push(name);
            if let Some(path) = state.current_setting_path(index)
                && let Some(field) = state.field(path)
            {
                lines.push(field.field_detail());
            }
        }
        Hit::ActionRun(index)
        | Hit::ActionChoice(index, _, _)
        | Hit::ActionParamEdit(index, _)
        | Hit::ActionParamStep(index, _, _)
        | Hit::ActionParamClear(index, _) => {
            lines.push(action_label(state, index));
            if let Some(name) = state.current_action_name(index)
                && let Some(action) = state.action(name)
            {
                if action.warning.is_empty() {
                    lines.push(name.to_string());
                } else {
                    lines.push(format!("{} \u{00b7} {}", name, action.warning.join("; ")));
                }
            }
        }
        Hit::DiagnosticsOpenLink(index) => {
            lines.push(hit_name(state, hit));
            if let Some(url) = state.diagnostics.link(index) {
                lines.push(url.to_string());
            }
        }
        Hit::PreviewFormatMenu | Hit::PreviewFormatPreset(_) => {
            lines.push(hit_name(state, hit));
            if hit == Hit::PreviewFormatMenu {
                lines.push(
                    "Choose preview resolution and frame rate; Auto picks the best available format"
                        .into(),
                );
            }
        }
        Hit::PreviewPauseInactiveToggle => {
            lines.push("Release the camera while another window is focused and resume preview when this window is active again".into());
        }
        Hit::CompactToggle => {
            lines.push("Hides the preview dock and narrows the window for side-by-side use".into());
        }
        Hit::ModalField(_) => {
            lines.push(hit_name(state, hit));
            if let Some(description) = hit_description(state, hit) {
                lines.push(description);
            }
        }
        _ => lines.push(hit_name(state, hit)),
    }
    lines.retain(|line| !line.is_empty());
    lines.join("\n")
}

fn hit_description(state: &State, hit: Hit) -> Option<String> {
    match hit {
        Hit::BrightnessSlider => state.field("image.brightness").map(|field| {
            format!(
                "{}; double-click resets to the camera default; use Left and Right to adjust, Enter to apply",
                field.field_detail()
            )
        }),
        Hit::GimbalPad => {
            Some("Arrow keys move the target, Enter sends gimbal.move, drag to move".into())
        }
        Hit::SettingsSearch => Some(
            "Type to filter settings, actions and values; / focuses search, Escape clears".into(),
        ),
        Hit::UndoLastChange => state.settings_undo.as_ref().map(|undo| {
            format!(
                "Sets {} back to {} through normal confirmation",
                undo.label,
                crate::binding::format_json_value(&undo.previous)
            )
        }),
        Hit::FieldEdit(index) => state
            .current_setting_path(index)
            .and_then(|path| state.field(path))
            .map(|field| field.field_detail()),
        Hit::ModalField(index) => match &state.modal {
            Some(ModalState::Editor(editor)) => editor.fields.get(index).map(|field| {
                let mut parts = Vec::new();
                if let Some(unit) = &field.unit {
                    parts.push(format!("unit {unit}"));
                }
                if let Some(min) = field.min {
                    parts.push(format!("min {min}"));
                }
                if let Some(max) = field.max {
                    parts.push(format!("max {max}"));
                }
                if field.optional {
                    parts.push("optional".into());
                }
                if field.nullable {
                    parts.push("blank clears".into());
                }
                parts.join(", ")
            }),
            _ => None,
        },
        _ => None,
    }
}

fn hit_role(state: &State, hit: Hit) -> Role {
    match hit {
        Hit::FieldToggle(_) | Hit::AutoZoom | Hit::JogToggle => Role::CheckBox,
        Hit::FieldChoice(_, _) | Hit::FrameRate(_) | Hit::TrackingMode(_) => Role::RadioButton,
        Hit::ActionChoice(_, _, _) | Hit::ModalChoice(_, _) => Role::RadioButton,
        Hit::BrightnessSlider | Hit::GimbalPad => Role::Slider,
        Hit::DiagnosticsOpenLink(_) => Role::Link,
        Hit::ContextMenuItem(_) => Role::MenuItem,
        Hit::SettingsSearch => Role::TextInput,
        Hit::SettingsModifiedOnly => Role::CheckBox,
        Hit::PreviewPauseInactiveToggle | Hit::CompactToggle => Role::CheckBox,
        Hit::OverlayToggle => Role::CheckBox,
        Hit::OverlaySelect(_) => Role::RadioButton,
        Hit::OverlayGrip(_) => Role::Slider,
        Hit::SettingsScopeCommon | Hit::SettingsScopeAll => Role::RadioButton,
        Hit::ModalField(index) => match &state.modal {
            Some(ModalState::Editor(editor)) => editor
                .fields
                .get(index)
                .map(|field| match field.kind {
                    FieldKind::Number
                    | FieldKind::Range
                    | FieldKind::Pose
                    | FieldKind::Point
                    | FieldKind::Box => Role::NumberInput,
                    _ => Role::TextInput,
                })
                .unwrap_or(Role::TextInput),
            _ => Role::TextInput,
        },
        Hit::Nav(_) => Role::Tab,
        Hit::NavGroupToggle(_) => Role::Button,
        _ => Role::Button,
    }
}

fn hit_value(state: &State, hit: Hit) -> Option<String> {
    match hit {
        Hit::BrightnessSlider => state.brightness_value().map(|value| {
            state
                .field("image.brightness")
                .map(|field| field.value_with_number(value))
                .unwrap_or_else(|| value.to_string())
        }),
        Hit::GimbalPad => Some(state.pose_text()),
        Hit::OverlayGrip(_) => state
            .overlay_display(state.overlay.target)
            .map(|(rect, draft)| {
                format!(
                    "{} {}",
                    rect.text(),
                    if draft { "draft" } else { "readback" }
                )
            }),
        Hit::ModalField(index) => match &state.modal {
            Some(ModalState::Editor(editor)) => {
                editor.fields.get(index).map(|field| field.text.clone())
            }
            _ => None,
        },
        Hit::DiagnosticsOpenLink(index) => state.diagnostics.link(index).map(str::to_string),
        Hit::SettingsSearch => Some(state.settings_query.clone()),
        _ => None,
    }
}

fn hit_toggled(state: &State, hit: Hit) -> Option<bool> {
    match hit {
        Hit::FieldToggle(index) => state
            .current_setting_path(index)
            .and_then(|path| state.field(path))
            .and_then(|field| field.boolean()),
        Hit::AutoZoom => state
            .field("framing.auto_zoom")
            .and_then(|field| field.boolean()),
        Hit::JogToggle => Some(state.jog_mode),
        Hit::SettingsModifiedOnly => Some(state.settings_modified_only),
        Hit::PreviewPauseInactiveToggle => Some(state.pause_preview_inactive),
        Hit::CompactToggle => Some(state.compact_mode),
        Hit::OverlayToggle => Some(state.overlay.visible),
        Hit::TrackingMode(index) => state
            .tracking_modes
            .get(index)
            .map(|mode| state.tracking.as_deref() == Some(mode.as_str())),
        Hit::FrameRate(fps) => state
            .field("image.frame_rate")
            .and_then(|field| field.number())
            .map(|current| (current - f64::from(fps)).abs() < 1e-9),
        Hit::FieldChoice(index, option) => {
            let path = state.current_setting_path(index)?;
            let field = state.field(path)?;
            let value = field.allowed_values().get(option)?.clone();
            Some(field.text_value() == Some(value.as_str()))
        }
        Hit::OverlaySelect(target) => Some(state.overlay.target == target),
        Hit::SettingsScopeCommon => Some(!state.settings_scope_all),
        Hit::SettingsScopeAll => Some(state.settings_scope_all),
        Hit::ModalChoice(index, option) => {
            let Some(ModalState::Editor(editor)) = &state.modal else {
                return None;
            };
            let field = editor.fields.get(index)?;
            let selected = match field.kind {
                FieldKind::Bool if field.key == "clear" => {
                    if option == usize::MAX {
                        field.text.trim().is_empty()
                    } else {
                        matches!(field.text.as_str(), "on" | "true")
                    }
                }
                FieldKind::Bool => match option {
                    0 => matches!(field.text.as_str(), "on" | "true"),
                    1 => matches!(field.text.as_str(), "off" | "false"),
                    _ => field.text.trim().is_empty(),
                },
                FieldKind::Enum => {
                    if option == usize::MAX {
                        field.text.trim().is_empty()
                    } else {
                        field.choices.get(option).is_some_and(|c| *c == field.text)
                    }
                }
                _ => false,
            };
            Some(selected)
        }
        _ => None,
    }
}

fn hit_selected(_state: &State, _hit: Hit) -> Option<bool> {
    None
}

fn hit_numeric(state: &State, hit: Hit) -> Option<(f64, f64, f64, f64, String)> {
    match hit {
        Hit::BrightnessSlider => {
            let field = state.field("image.brightness")?;
            let value = state.brightness_value()?;
            let min = field.min.unwrap_or(0.0);
            let max = field.max.unwrap_or(100.0);
            let step = field.step.unwrap_or(1.0);
            let text = field.value_with_number(value);
            Some((value, min, max, step, text))
        }
        Hit::GimbalPad => {
            let range = state.gimbal_range()?;
            let pan = f64::from(state.pan.unwrap_or(0.0));
            Some((
                pan,
                f64::from(range.pan_min),
                f64::from(range.pan_max),
                1.0,
                state.pose_text(),
            ))
        }
        _ => None,
    }
}

fn controls_visible(state: &State, hit: Hit) -> bool {
    let modal = state.modal.is_some();
    if modal {
        match &state.modal {
            Some(ModalState::ProfileImport(_)) => matches!(
                hit,
                Hit::ProfileApply
                    | Hit::ProfileExportCurrent
                    | Hit::ProfileRestartApply
                    | Hit::ProfileRestartSkip
                    | Hit::ProfileCancel
            ),
            _ => matches!(
                hit,
                Hit::ModalConfirm
                    | Hit::ModalCancel
                    | Hit::ModalField(_)
                    | Hit::ModalChoice(_, _)
                    | Hit::ModalStep(_, _)
                    | Hit::ModalClearField(_)
            ),
        }
    } else {
        true
    }
}

pub fn build_tree(state: &State) -> TreeUpdate {
    build_tree_update(state, true)
}

pub fn build_tree_update(state: &State, initial: bool) -> TreeUpdate {
    let scale = state.scale.max(1.0);
    let mut children: Vec<NodeId> = Vec::new();
    let mut nodes: Vec<(NodeId, Node)> = Vec::new();
    let mut modal_children: Vec<NodeId> = Vec::new();
    let mut seen: Vec<Hit> = Vec::new();
    for (hit, rect, disabled) in &state.a11y_hits {
        if !controls_visible(state, *hit) || seen.contains(hit) {
            continue;
        }
        seen.push(*hit);
        let id = node_id_for_hit(*hit);
        let role = hit_role(state, *hit);
        let mut node = Node::new(role);
        node.set_label(hit_name(state, *hit));
        if let Some(description) = hit_description(state, *hit) {
            node.set_description(description);
        }
        if let Some(value) = hit_value(state, *hit) {
            node.set_value(value);
        }
        if let Some(toggled) = hit_toggled(state, *hit) {
            node.set_toggled(Toggled::from(toggled));
        }
        if let Some(selected) = hit_selected(state, *hit) {
            node.set_selected(selected);
        }
        if let Some((value, min, max, step, text)) = hit_numeric(state, *hit) {
            node.set_numeric_value(value);
            node.set_min_numeric_value(min);
            node.set_max_numeric_value(max);
            node.set_numeric_value_step(step);
            node.set_value(text);
        }
        node.set_bounds(bounds(*rect, scale));
        if *disabled {
            node.set_disabled();
        } else {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        if let Hit::Nav(index) = hit {
            let active = state
                .panel()
                .map(|panel| panel.kind)
                .is_some_and(|_| *index == state.panel_index);
            node.set_selected(active);
        }
        if let Some(ModalState::Editor(editor)) = &state.modal
            && matches!(hit, Hit::ModalField(_))
            && editor.error.is_some()
        {
            node.set_invalid(accesskit::Invalid::True);
        }
        nodes.push((id, node));
        if state.modal.is_some() {
            modal_children.push(id);
        } else {
            children.push(id);
        }
    }
    let root_children = if state.modal.is_some() {
        if let Some(mut dialog) = modal_node(state) {
            dialog.set_children(modal_children);
            nodes.push((DIALOG_ID, dialog));
            vec![DIALOG_ID]
        } else {
            children
        }
    } else {
        children
    };
    let mut root = Node::new(Role::Window);
    root.set_label("OBSBOT4Windows");
    root.set_description(format!(
        "{} · {} · {}",
        state.connection_label(),
        state.device_name().unwrap_or("No camera"),
        state.on_air_text()
    ));
    root.set_bounds(bounds(
        RectF::new(0.0, 0.0, state.client_w, state.client_h),
        scale,
    ));
    root.set_children(root_children);
    nodes.push((ROOT_ID, root));
    let focus = state
        .focus
        .map(node_id_for_hit)
        .filter(|id| nodes.iter().any(|(candidate, _)| candidate == id))
        .unwrap_or(if state.modal.is_some() {
            DIALOG_ID
        } else {
            ROOT_ID
        });
    TreeUpdate {
        nodes,
        tree: if initial {
            Some(TreeInfo::new(ROOT_ID))
        } else {
            None
        },
        tree_id: TreeId::ROOT,
        focus,
    }
}
