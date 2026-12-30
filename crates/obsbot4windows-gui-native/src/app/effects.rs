use super::*;

impl NativeApp {
    pub(super) fn dispatch_effects(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::CaptureCardThumbnail { cache_key, .. } => {
                    let result = self
                        .preview
                        .capture_thumbnail(&self.paths.thumbnails_dir(), cache_key);
                    match &result {
                        Ok(path) => self.log.write(&format!("thumbnail saved {path}")),
                        Err(message) => self.log.write(&format!("thumbnail failed: {message}")),
                    }
                    let effects = self.state.apply_card_thumbnail(cache_key.clone(), result);
                    self.request_redraw();
                    let _ = effects;
                }
                Effect::ClearCardThumbnails => {
                    if let Err(message) = clear_thumbnails(&self.paths.thumbnails_dir()) {
                        self.log
                            .write(&format!("thumbnail cleanup failed: {message}"));
                    } else {
                        self.log.write("cleared cached thumbnails");
                    }
                    self.state.clear_card_thumbnail_state();
                    self.request_redraw();
                }
                Effect::ThemeChanged(dark) => self.apply_theme(*dark),
                Effect::PreviewStart { confirmed } => self.start_preview(*confirmed),
                Effect::PreviewStop => self.stop_preview(),
                Effect::PreviewSnapshot => self.snapshot_preview(),
                Effect::PreviewSetFormat { key } => self.set_preview_format(key.clone()),
                Effect::PreferencesChanged => self.on_preferences_changed(),
                Effect::CompactModeChanged(compact) => self.on_compact_mode_changed(*compact),
                Effect::SetAutostart(enabled) => self.set_autostart(*enabled),
                Effect::CopyText(text) => {
                    self.set_clipboard_text(text);
                    self.log.write("copied diagnostics text");
                }
                Effect::OpenUrl(url) => self.open_url(url),
                Effect::ExportProfile => self.export_profile(),
                Effect::ImportProfile => self.import_profile(),
                Effect::ChooseSleepBackground { upload } => self.choose_sleep_background(*upload),
                Effect::SaveCameraCheckReport(json) => self.save_camera_check_report(json),
                Effect::ExportSupportBundle => self.export_support_bundle(),
                Effect::CheckForUpdates => self.spawn_update_check(),
                Effect::InstallUpdate => self.spawn_update_install(),
                Effect::Redraw => self.request_redraw(),
                Effect::Command(command) => self.send_command(command.clone()),
            }
        }
        self.sync_check_timer();
        self.sync_edit_overlay();
        self.sync_a11y();
    }

    fn export_support_bundle(&mut self) {
        let created_at_ms = wall_clock_ms();
        match crate::support::export_support_bundle(&self.state, &self.paths, created_at_ms) {
            Ok((path, bytes)) => {
                let message = format!("support bundle saved to {} ({bytes} bytes)", path.display());
                self.log.write(&message);
                self.state.apply_support_bundle_saved(
                    path.display().to_string(),
                    bytes,
                    created_at_ms,
                );
            }
            Err(message) => {
                self.log
                    .write(&format!("support bundle export failed: {message}"));
                self.state.apply_support_bundle_failed(message);
            }
        }
        self.request_redraw();
    }

    fn save_camera_check_report(&mut self, json: &str) {
        let Some(dir) = self
            .paths
            .log_file()
            .parent()
            .map(|parent| parent.to_path_buf())
        else {
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.log
                .write(&format!("camera check report dir failed: {error}"));
            return;
        }
        let latest = dir.join("camera-check-latest.json");
        match std::fs::write(&latest, json) {
            Ok(()) => {
                let check_id = serde_json::from_str::<serde_json::Value>(json)
                    .ok()
                    .and_then(|value| value.get("check_id").and_then(serde_json::Value::as_u64));
                if let Some(id) = check_id {
                    let _ = std::fs::write(dir.join(format!("camera-check-{id}.json")), json);
                }
                let message = format!("camera check report saved to {}", latest.display());
                self.log.write(&message);
                self.state.record_shell_event("camera check report saved");
            }
            Err(error) => {
                let message = format!("camera check report save failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
            }
        }
    }

    fn export_profile(&mut self) {
        let Some(path) = self.file_dialog(true) else {
            self.state.record_shell_event("profile export cancelled");
            self.request_redraw();
            return;
        };
        let json = match self.state.profile_export_json() {
            Ok(json) => json,
            Err(message) => {
                self.log.write(&format!("profile export failed: {message}"));
                self.state
                    .record_shell_event(format!("profile export failed: {message}"));
                self.state.error = Some(message);
                self.request_redraw();
                return;
            }
        };
        match std::fs::write(&path, json) {
            Ok(()) => {
                let message = format!("profile exported to {}", path.display());
                self.log.write(&message);
                self.state.record_shell_event(message);
                self.state.last_event = "profile exported".into();
            }
            Err(error) => {
                let message = format!("profile export failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
            }
        }
        self.request_redraw();
    }

    fn import_profile(&mut self) {
        let Some(path) = self.file_dialog(false) else {
            self.state.record_shell_event("profile import cancelled");
            self.request_redraw();
            return;
        };
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "profile.json".into());
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.log
                    .write(&format!("profile import read {}", path.display()));
                let effects = self.state.begin_profile_import(&text, &file_name);
                self.dispatch_effects(&effects);
            }
            Err(error) => {
                let message = format!("profile read failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
                self.request_redraw();
            }
        }
    }

    fn choose_sleep_background(&mut self, upload: bool) {
        let Some(path) = self.sleep_image_dialog(!upload) else {
            self.state.record_shell_event(if upload {
                "sleep background upload cancelled"
            } else {
                "sleep background download cancelled"
            });
            self.request_redraw();
            return;
        };
        if upload {
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
                let message = "sleep background image must be JPG, PNG or BMP".to_string();
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
                self.request_redraw();
                return;
            }
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.len() == 0 => {
                    let message = "sleep background image is empty".to_string();
                    self.log.write(&message);
                    self.state.record_shell_event(message.clone());
                    self.state.error = Some(message);
                    self.request_redraw();
                    return;
                }
                Ok(metadata) if metadata.len() > 512 * 1024 => {
                    let message = "sleep background image is larger than 512 KiB".to_string();
                    self.log.write(&message);
                    self.state.record_shell_event(message.clone());
                    self.state.error = Some(message);
                    self.request_redraw();
                    return;
                }
                Ok(_) => {}
                Err(error) => {
                    let message = format!("sleep background image read failed: {error}");
                    self.log.write(&message);
                    self.state.record_shell_event(message.clone());
                    self.state.error = Some(message);
                    self.request_redraw();
                    return;
                }
            }
        }
        let path = path.to_string_lossy().to_string();
        let effects = self.state.sleep_background_command(upload, &path);
        self.dispatch_effects(&effects);
    }

    fn sleep_image_dialog(&mut self, save: bool) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 260];
        let filter = w!(
            "Image (*.jpg;*.jpeg;*.png;*.bmp)\0*.jpg;*.jpeg;*.png;*.bmp\0All files (*.*)\0*.*\0\0"
        );
        let title = if save {
            w!("Save sleep background image")
        } else {
            w!("Open sleep background image")
        };
        let flags = if save {
            OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        };
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.hwnd,
            lpstrFilter: filter,
            lpstrFile: windows::core::PWSTR(buffer.as_mut_ptr()),
            nMaxFile: buffer.len() as u32,
            lpstrTitle: title,
            Flags: flags,
            lpstrDefExt: w!("jpg"),
            ..Default::default()
        };
        let accepted = unsafe {
            if save {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };
        if !accepted.as_bool() {
            return None;
        }
        let length = buffer
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(buffer.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
    }

    pub(super) fn file_dialog(&mut self, save: bool) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 260];
        let filter = w!("JSON profile (*.json)\0*.json\0All files (*.*)\0*.*\0\0");
        let title = if save {
            w!("Save profile")
        } else {
            w!("Open profile")
        };
        let flags = if save {
            OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        };
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.hwnd,
            lpstrFilter: filter,
            lpstrFile: windows::core::PWSTR(buffer.as_mut_ptr()),
            nMaxFile: buffer.len() as u32,
            lpstrTitle: title,
            Flags: flags,
            lpstrDefExt: w!("json"),
            ..Default::default()
        };
        let accepted = unsafe {
            if save {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };
        if !accepted.as_bool() {
            return None;
        }
        let length = buffer
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(buffer.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
    }
}
