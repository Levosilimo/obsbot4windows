use super::*;

impl NativeApp {
    pub fn sync_updater(&mut self) {
        let events: Vec<UpdaterEvent> = {
            let mut queue = crate::sync::lock(&self.updater_events);
            std::mem::take(&mut *queue)
        };
        if events.is_empty() {
            return;
        }
        let mut quit_for_install = false;
        for event in events {
            match event {
                UpdaterEvent::CheckDone(result) => {
                    let message = match &result {
                        Ok(Some(manifest)) => format!("update check found {}", manifest.version),
                        Ok(None) => "update check found no manifest".into(),
                        Err(message) => format!("update check failed: {message}"),
                    };
                    self.log.write(&message);
                    self.state.apply_update_check_finished(result);
                }
                UpdaterEvent::DownloadProgress { downloaded, total } => {
                    self.state.apply_update_progress(downloaded, total);
                }
                UpdaterEvent::VerifyStarted { version } => {
                    self.log
                        .write(&format!("verifying update {version} signature"));
                    self.state.update_verify_started(version);
                }
                UpdaterEvent::InstallStarted { version } => {
                    self.log
                        .write(&format!("launching update installer {version}"));
                    self.state.update_install_started(version);
                }
                UpdaterEvent::InstallLaunched => {
                    self.log
                        .write("update installer launched; exiting for update");
                    quit_for_install = true;
                }
                UpdaterEvent::Failed(message) => {
                    self.log.write(&format!("update failed: {message}"));
                    self.state.apply_update_failed(message);
                }
            }
        }
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
        if quit_for_install {
            self.quit();
        }
    }

    pub(super) fn spawn_update_check(&mut self) {
        self.log.write("checking for updates");
        spawn_check(self.hwnd, Arc::clone(&self.updater_events));
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
    }

    pub(super) fn spawn_update_install(&mut self) {
        let Some(manifest) = self.state.update.manifest.clone() else {
            self.state
                .apply_update_failed("no update manifest is available");
            self.request_redraw();
            return;
        };
        let version = manifest.version.clone();
        let destination = self.paths.updates_dir().join(manifest_file_name(&manifest));
        self.log.write(&format!(
            "downloading update {version} from {}",
            manifest.url
        ));
        spawn_install(
            self.hwnd,
            Arc::clone(&self.updater_events),
            manifest,
            destination,
        );
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
    }
}
