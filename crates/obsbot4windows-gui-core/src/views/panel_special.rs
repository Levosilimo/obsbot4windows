use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::RADIUS_CARD;
use crate::view::View;

pub fn devices(view: &mut View<'_>, inner: RectF) {
    let devices = view.state.devices.clone();
    let selected = view.state.device_id.clone();
    let mut y = inner.y + 8.0;
    let total = 54.0 + devices.len().max(1) as f32 * 74.0;
    view.state.scroll_max = (total - inner.h).max(0.0);
    let scroll = view.state.scroll;
    y -= scroll;
    view.text(
        RectF::new(inner.x + 8.0, y, inner.w - 16.0, 24.0),
        &format!("{} device(s) reported by the daemon", devices.len()),
        TextStyle::new(12.0, 650),
        view.pal.text,
        TextAlign::Left,
    );
    y += 38.0;
    if devices.is_empty() {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            "No devices reported",
            TextStyle::new(11.0, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        return;
    }
    for device in devices {
        let active = selected.as_deref() == Some(device.id.as_str());
        let row = RectF::new(inner.x + 6.0, y, inner.w - 12.0, 66.0);
        view.fill_round(
            row,
            RADIUS_CARD,
            if active {
                view.pal.accent_soft
            } else {
                view.pal.subtle
            },
        );
        view.stroke_round(
            row,
            RADIUS_CARD,
            if active {
                view.pal.accent
            } else {
                view.pal.border
            },
            if active { 1.5 } else { 1.0 },
        );
        view.text(
            RectF::new(row.x + 12.0, row.y + 8.0, row.w - 24.0, 20.0),
            &abbreviate(&device.name, 60),
            TextStyle::new(12.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        let availability = if device.available {
            "available"
        } else if device.leased_by.is_some() {
            "leased"
        } else {
            "unavailable"
        };
        let line = format!(
            "{} · {} · model {} · {}{} · USB {}:{} · {}",
            device.id,
            abbreviate(&format!("{:?}", device.support).to_lowercase(), 20),
            device.model,
            availability,
            device
                .firmware
                .as_ref()
                .map(|firmware| format!(" · firmware {firmware}"))
                .unwrap_or_default(),
            device.usb.vendor,
            device.usb.product,
            device.usb.path
        );
        view.text(
            RectF::new(row.x + 12.0, row.y + 28.0, row.w - 24.0, 18.0),
            &abbreviate(&line, 140),
            TextStyle::new(9.8, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let mut details = format!(
            "{} settings · {} actions",
            device.description.settings.len(),
            device.description.actions.len()
        );
        if let Some(product) = &device.usb.product_name {
            details.push_str(&format!(" · product {product}"));
        }
        if let Some(serial) = &device.serial {
            details.push_str(&format!(" · serial {serial}"));
        }
        if let Some(replaced) = &device.replaced_by {
            details.push_str(&format!(" · replaced by {replaced}"));
        }
        if let Some(leased) = &device.leased_by {
            details.push_str(&format!(" · leased by {leased}"));
        }
        view.text(
            RectF::new(row.x + 12.0, row.y + 45.0, row.w - 24.0, 16.0),
            &abbreviate(&details, 140),
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += 74.0;
    }
}

pub fn description(view: &mut View<'_>, inner: RectF) {
    let Some(desc) = view.state.description.clone() else {
        view.text(
            RectF::new(inner.x + 8.0, inner.y + 12.0, inner.w - 16.0, 20.0),
            "No description available",
            TextStyle::new(11.0, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        view.state.scroll_max = 0.0;
        return;
    };
    let settings_h = 40.0 + desc.settings.len() as f32 * 44.0;
    let actions_h = 40.0 + desc.actions.len() as f32 * 48.0;
    let total = settings_h + actions_h + 60.0;
    view.state.scroll_max = (total - inner.h).max(0.0);
    let mut y = inner.y + 8.0 - view.state.scroll;
    view.text(
        RectF::new(inner.x + 8.0, y, inner.w - 16.0, 24.0),
        &format!(
            "Description · {} settings · {} actions · {} list limits",
            desc.settings.len(),
            desc.actions.len(),
            desc.limits.len()
        ),
        TextStyle::new(12.5, 650),
        view.pal.text,
        TextAlign::Left,
    );
    y += 40.0;
    for (path, setting) in &desc.settings {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            &abbreviate(&format!("{} · {}", setting.label, path), 100),
            TextStyle::new(11.5, 600),
            view.pal.text,
            TextAlign::Left,
        );
        let mut detail = format!(
            "{:?} · {} · readable {}",
            setting.kind,
            if setting.readonly {
                "read-only"
            } else {
                "writable"
            },
            if setting.readback { "yes" } else { "no" }
        );
        if setting.nullable || setting.writable_null {
            detail.push_str(" · nullable");
        }
        if let Some(unit) = &setting.unit {
            detail.push_str(&format!(" · unit {unit:?}"));
        }
        if let Some(settle) = setting.settle_ms {
            detail.push_str(&format!(" · settle {settle} ms"));
        }
        if let Some(live) = &setting.live {
            detail.push_str(&format!(" · live {live}"));
        }
        if let Some(max_len) = setting.max_len {
            detail.push_str(&format!(" · max len {max_len}"));
        }
        if !setting.requires.is_empty() {
            detail.push_str(&format!(" · {} requirement(s)", setting.requires.len()));
        }
        view.text(
            RectF::new(inner.x + 8.0, y + 20.0, inner.w - 16.0, 18.0),
            &abbreviate(&detail, 140),
            TextStyle::new(9.8, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += 44.0;
    }
    y += 24.0;
    if y > inner.y - 100.0 && y < inner.y + inner.h + 100.0 {
        view.line(
            (inner.x + 8.0, y - 10.0),
            (inner.x + inner.w - 8.0, y - 10.0),
            view.pal.border,
            1.0,
        );
    }
    for (name, action) in &desc.actions {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            &abbreviate(&format!("{} · {}", action.label, name), 100),
            TextStyle::new(11.5, 600),
            view.pal.text,
            TextAlign::Left,
        );
        let params: Vec<String> = action
            .params
            .iter()
            .map(|(param, setting)| {
                format!(
                    "{param}:{:?}{}",
                    setting.kind,
                    if setting.optional { "?" } else { "" }
                )
            })
            .collect();
        let mut detail = format!(
            "asleep {:?} · params {}",
            action.asleep,
            if params.is_empty() {
                "none".to_string()
            } else {
                params.join(", ")
            }
        );
        if !action.warning.is_empty() {
            detail.push_str(&format!(" · warnings {:?}", action.warning));
        }
        if !action.requires.is_empty() {
            detail.push_str(&format!(" · {} requirement(s)", action.requires.len()));
        }
        if let Some(result) = &action.result {
            detail.push_str(&format!(
                " · result {}",
                result.keys().cloned().collect::<Vec<_>>().join(",")
            ));
        }
        view.text(
            RectF::new(inner.x + 8.0, y + 20.0, inner.w - 16.0, 18.0),
            &abbreviate(&detail, 140),
            TextStyle::new(9.8, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += 48.0;
    }
}

pub fn diagnostics(view: &mut View<'_>, inner: RectF) {
    let data = view.state.diagnostics.clone();
    let mut lines: Vec<(String, String)> = Vec::new();
    if let Some(run) = view.state.camera_check_run() {
        let (pass, warn, fail) = run.summary_counts();
        lines.push((
            format!("Camera check #{} running", run.check_id),
            format!("pass {pass} · warn/skip {warn} · fail {fail} · progress"),
        ));
        for row in &run.rows {
            lines.push((
                format!("{} · {}", row.label, row.status.label()),
                if row.detail.trim().is_empty() {
                    "waiting".into()
                } else {
                    row.detail.clone()
                },
            ));
        }
    } else if let Some(report) = view.state.camera_check_report() {
        let (pass, warn, fail) = (
            report
                .rows
                .iter()
                .filter(|row| row.status == crate::camera_check::CheckStatus::Pass)
                .count(),
            report
                .rows
                .iter()
                .filter(|row| {
                    matches!(
                        row.status,
                        crate::camera_check::CheckStatus::Warn
                            | crate::camera_check::CheckStatus::Skip
                    )
                })
                .count(),
            report
                .rows
                .iter()
                .filter(|row| row.status == crate::camera_check::CheckStatus::Fail)
                .count(),
        );
        lines.push((
            format!("Camera check #{} report", report.check_id),
            format!(
                "overall {} · pass {pass} · warn/skip {warn} · fail {fail} · {} ms",
                report.overall.label(),
                report.duration_ms
            ),
        ));
        for row in &report.rows {
            lines.push((
                format!("{} · {}", row.label, row.status.label()),
                format!("{} ({} ms)", row.detail, row.duration_ms),
            ));
        }
    }
    lines.push((
        "Connection".into(),
        format!(
            "{} · rev {}",
            view.state.connection_label(),
            view.state
                .rev
                .map(|rev| rev.to_string())
                .unwrap_or_else(|| "—".into())
        ),
    ));
    lines.push((
        "Daemon".into(),
        view.state
            .daemon_version
            .clone()
            .unwrap_or_else(|| "—".into()),
    ));
    lines.push((
        "Device".into(),
        format!(
            "{} · {} · firmware {} · USB {}",
            view.state.device_name().unwrap_or("—"),
            view.state.device_id.as_deref().unwrap_or("—"),
            view.state.firmware().unwrap_or("—"),
            view.state.usb_id().unwrap_or_else(|| "—".into())
        ),
    ));
    lines.push((
        "Availability".into(),
        format!(
            "available {} · asleep {} · on air {}",
            view.state.available,
            view.state.asleep,
            view.state.on_air_text()
        ),
    ));
    lines.push(("Pending writes".into(), view.state.pending_text()));
    lines.push(("Unread leaves".into(), view.state.unread_text()));
    lines.push((
        "Application".into(),
        format!(
            "version {} · Start with Windows {}",
            if data.version.is_empty() {
                "—"
            } else {
                data.version.as_str()
            },
            if data.autostart {
                "enabled"
            } else {
                "disabled"
            }
        ),
    ));
    lines.push((
        "Updates".into(),
        format!(
            "{} · current {}",
            view.state.update.summary(),
            view.state.update.current_version
        ),
    ));
    if let Some(manifest) = &view.state.update.manifest {
        if let Some(date) = &manifest.pub_date {
            lines.push(("Update published".into(), date.clone()));
        }
        if let Some(notes) = &manifest.notes {
            lines.push(("Update notes".into(), abbreviate(notes, 140)));
        }
    }
    lines.push((
        "Log path".into(),
        if data.log_path.is_empty() {
            "—".into()
        } else {
            abbreviate(&data.log_path, 140)
        },
    ));
    lines.push((
        "Support bundle".into(),
        match &view.state.support_bundle {
            Some(bundle) => format!("{} · {} bytes", abbreviate(&bundle.path, 110), bundle.bytes),
            None => "none exported yet".into(),
        },
    ));
    if let Some(error) = &data.report_error {
        lines.push(("Device report error".into(), abbreviate(error, 140)));
    }
    lines.push(("Last event".into(), abbreviate(&view.state.last_event, 140)));
    lines.push((
        "Last error".into(),
        view.state
            .error_text()
            .map(|error| abbreviate(&error, 140))
            .unwrap_or_else(|| "none".into()),
    ));
    lines.push((
        "Capabilities".into(),
        format!(
            "{} panels · {} settings · {} actions · {} devices",
            view.state.panels.len(),
            view.state.fields.len(),
            view.state.actions.len(),
            view.state.devices.len()
        ),
    ));
    lines.push((
        "Draft state".into(),
        view.state
            .last_draft_summary()
            .unwrap_or_else(|| "no drafts or modal".into()),
    ));
    lines.push((
        "Preview".into(),
        format!(
            "{:?} · {} frames · {} dropped · {} errors",
            view.state.preview.state,
            view.state.preview.frames,
            view.state.preview.dropped_frames,
            view.state.preview.errors
        ),
    ));
    if let Some(snapshot) = &view.state.preview.snapshot {
        lines.push((
            "Last snapshot".into(),
            format!("{} · {}×{}", snapshot.path, snapshot.width, snapshot.height),
        ));
    }
    if let Some(error) = &view.state.preview.snapshot_error {
        lines.push(("Snapshot error".into(), error.clone()));
    }
    if let Some(error) = &view.state.preview.message {
        lines.push((
            "Preview message".into(),
            crate::errors::friendly_camera_error(error),
        ));
    }
    let actions: Vec<(Hit, String, f32)> = vec![
        (Hit::DiagnosticsRunCheck, "Run camera check".into(), 160.0),
        (Hit::DiagnosticsCancelCheck, "Cancel check".into(), 130.0),
        (
            Hit::DiagnosticsCopyCheckReport,
            "Copy camera check report".into(),
            200.0,
        ),
        (
            Hit::DiagnosticsAutostart,
            if data.autostart {
                "Disable Start with Windows".into()
            } else {
                "Enable Start with Windows".into()
            },
            190.0,
        ),
        (
            Hit::DiagnosticsCopyReport,
            "Copy device report".into(),
            160.0,
        ),
        (Hit::DiagnosticsCopyLog, "Copy log tail".into(), 130.0),
        (Hit::DiagnosticsOpenLink(0), "Open README".into(), 130.0),
        (
            Hit::DiagnosticsOpenLink(1),
            "Open limitations".into(),
            150.0,
        ),
        (Hit::DiagnosticsOpenLink(2), "Open releases".into(), 140.0),
        (Hit::UpdateCheck, "Check for updates".into(), 150.0),
        (
            Hit::UpdateInstall,
            view.state
                .update
                .install_label()
                .unwrap_or_else(|| "Install update".into()),
            165.0,
        ),
        (
            Hit::ExportSupportBundle,
            "Export support bundle".into(),
            175.0,
        ),
        (Hit::CopySupportBundlePath, "Copy bundle path".into(), 150.0),
        (
            Hit::DiagnosticsExportProfile,
            "Export profile".into(),
            135.0,
        ),
        (
            Hit::DiagnosticsImportProfile,
            "Import profile".into(),
            135.0,
        ),
    ];
    let mut action_rows: Vec<Vec<(Hit, String, RectF)>> = Vec::new();
    let mut current_row: Vec<(Hit, String, RectF)> = Vec::new();
    let mut action_x = inner.x + 8.0;
    for (index, (hit, label, width)) in actions.into_iter().enumerate() {
        let width = width.max((label.chars().count() as f32 * 6.3 + 24.0).min(inner.w - 16.0));
        if action_x + width > inner.x + inner.w - 8.0 && !current_row.is_empty() {
            action_rows.push(current_row);
            current_row = Vec::new();
            action_x = inner.x + 8.0;
        }
        current_row.push((
            hit,
            label,
            RectF::new(action_x, index as f32 * 0.0, width, 28.0),
        ));
        action_x += width + 8.0;
    }
    if !current_row.is_empty() {
        action_rows.push(current_row);
    }
    let action_height = action_rows.len() as f32 * 36.0 + 14.0;
    let log_lines: Vec<String> = data
        .log_tail
        .lines()
        .filter(|line| !line.trim().is_empty())
        .rev()
        .take(12)
        .map(str::to_string)
        .collect();
    let report_lines: Vec<String> = if data.report.trim().is_empty() {
        Vec::new()
    } else {
        data.report
            .lines()
            .map(|line| abbreviate(line, 170))
            .collect()
    };
    let events: Vec<String> = view
        .state
        .events
        .iter()
        .rev()
        .take(12)
        .map(crate::model::ActivityEvent::line)
        .collect();
    let log_height = 34.0 + (log_lines.len().max(1) as f32) * 24.0 + 20.0;
    let report_height = 34.0 + (report_lines.len().max(1) as f32) * 22.0 + 20.0;
    let events_height = 34.0 + (events.len().max(1) as f32) * 24.0 + 12.0;
    let top_action_height = 44.0;
    let base_height = (lines.len() as f32) * 54.0 + 16.0;
    let total = top_action_height
        + base_height
        + action_height
        + log_height
        + report_height
        + events_height;
    view.state.scroll_max = (total - inner.h).max(0.0);
    let mut y = inner.y + 10.0 - view.state.scroll;
    let mut top_x = inner.x + 8.0;
    for (hit, label, width) in [
        (
            Hit::DiagnosticsRunCheck,
            "Run camera check".to_string(),
            160.0_f32,
        ),
        (
            Hit::DiagnosticsCancelCheck,
            "Cancel check".to_string(),
            130.0,
        ),
        (
            Hit::DiagnosticsCopyCheckReport,
            "Copy camera check report".to_string(),
            200.0,
        ),
    ] {
        let w = width.max((label.chars().count() as f32 * 6.3 + 24.0).min(inner.w - 16.0));
        if top_x + w > inner.x + inner.w - 8.0 && top_x > inner.x + 8.0 {
            top_x = inner.x + 8.0;
            y += 36.0;
        }
        let rect = RectF::new(top_x, y, w, 28.0);
        view.scrolled_button(hit, rect, inner, &label, hit == Hit::DiagnosticsRunCheck);
        top_x += w + 8.0;
    }
    y += 44.0;
    for (title, value) in &lines {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            title,
            TextStyle::new(12.0, 650),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(inner.x + 8.0, y + 20.0, inner.w - 16.0, 24.0),
            value,
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += 54.0;
    }
    for row in action_rows {
        let mut x = inner.x + 8.0;
        for (hit, label, rect) in row {
            let placed = RectF::new(x, y, rect.w, rect.h);
            view.scrolled_button(hit, placed, inner, &label, false);
            x += rect.w + 8.0;
        }
        y += 36.0;
    }
    y += 8.0;
    view.text(
        RectF::new(inner.x + 8.0, y, inner.w - 16.0, 22.0),
        "Log tail (latest lines)",
        TextStyle::new(12.0, 650),
        view.pal.text,
        TextAlign::Left,
    );
    y += 26.0;
    if log_lines.is_empty() {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            "No log entries yet",
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    } else {
        for line in log_lines {
            view.text(
                RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
                &line,
                TextStyle::new(9.8, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 24.0;
        }
    }
    y += 24.0;
    view.text(
        RectF::new(inner.x + 8.0, y, inner.w - 16.0, 22.0),
        "Sanitized device report",
        TextStyle::new(12.0, 650),
        view.pal.text,
        TextAlign::Left,
    );
    y += 26.0;
    if report_lines.is_empty() {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            "No devices reported yet",
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    } else {
        for line in report_lines {
            view.text(
                RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
                &line,
                TextStyle::new(9.8, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 22.0;
        }
    }
    y += 24.0;
    view.text(
        RectF::new(inner.x + 8.0, y, inner.w - 16.0, 22.0),
        &format!("Recent events ({})", view.state.events.len()),
        TextStyle::new(12.0, 650),
        view.pal.text,
        TextAlign::Left,
    );
    y += 26.0;
    if events.is_empty() {
        view.text(
            RectF::new(inner.x + 8.0, y, inner.w - 16.0, 20.0),
            "No events recorded yet",
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    } else {
        for event in events {
            view.text(
                RectF::new(inner.x + 8.0, y, inner.w - 16.0, 22.0),
                &abbreviate(&event, 140),
                TextStyle::new(10.0, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 24.0;
        }
    }
}
