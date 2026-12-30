#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreviewState {
    #[default]
    Idle,
    Starting,
    Running,
    Stopping,
    Asleep,
    Conflict,
    Unavailable,
    Error,
}

impl PreviewState {
    pub fn as_str(self) -> &'static str {
        match self {
            PreviewState::Idle => "idle",
            PreviewState::Starting => "starting",
            PreviewState::Running => "running",
            PreviewState::Stopping => "stopping",
            PreviewState::Asleep => "asleep",
            PreviewState::Conflict => "conflict",
            PreviewState::Unavailable => "unavailable",
            PreviewState::Error => "error",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PreviewState::Idle => "Idle",
            PreviewState::Starting => "Starting",
            PreviewState::Running => "Live",
            PreviewState::Stopping => "Stopping",
            PreviewState::Asleep => "Asleep",
            PreviewState::Conflict => "Camera in use",
            PreviewState::Unavailable => "Unavailable",
            PreviewState::Error => "Error",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
        )
    }

    pub fn is_blocked(self) -> bool {
        matches!(
            self,
            PreviewState::Asleep
                | PreviewState::Conflict
                | PreviewState::Unavailable
                | PreviewState::Error
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewFormatData {
    pub width: u32,
    pub height: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub media_type: String,
}

impl PreviewFormatData {
    pub fn fps(&self) -> f64 {
        if self.frame_rate_den == 0 {
            return 0.0;
        }
        f64::from(self.frame_rate_num) / f64::from(self.frame_rate_den)
    }

    pub fn key(&self) -> String {
        format!(
            "{}x{}@{}/{}:{}",
            self.width, self.height, self.frame_rate_num, self.frame_rate_den, self.media_type
        )
    }

    pub fn line(&self) -> String {
        format!(
            "{}×{} · {:.0} fps · {}",
            self.width,
            self.height,
            self.fps(),
            self.media_type
        )
    }

    pub fn rate_key(&self) -> (u32, u32) {
        let divisor = gcd(self.frame_rate_num, self.frame_rate_den).max(1);
        (self.frame_rate_num / divisor, self.frame_rate_den / divisor)
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

pub fn resolution_label(width: u32, height: u32) -> String {
    match (width, height) {
        (3840, 2160) => "4K".into(),
        (1920, 1080) => "1080p".into(),
        (1280, 720) => "720p".into(),
        _ => format!("{width}×{height}"),
    }
}

pub fn rate_label(num: u32, den: u32) -> String {
    if den == 0 {
        return "0".into();
    }
    format!("{:.0}", f64::from(num) / f64::from(den))
}

fn codec_rank(media_type: &str) -> u8 {
    match media_type {
        "NV12" => 0,
        "MJPG" => 1,
        "YUY2" => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewFormatPreset {
    pub label: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSnapshotData {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewData {
    pub available: bool,
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
    pub seq: u64,
    pub state: PreviewState,
    pub message: Option<String>,
    pub format: Option<PreviewFormatData>,
    pub formats: Vec<PreviewFormatData>,
    pub default_format_key: String,
    pub requested_format_key: String,
    pub frames: u64,
    pub emitted_frames: u64,
    pub dropped_frames: u64,
    pub errors: u64,
    pub measured_fps: f64,
    pub last_frame_age_ms: Option<u64>,
    pub stalled: bool,
    pub first_frame_ms: Option<u64>,
    pub first_frame_timeout_ms: u64,
    pub conflict_apps: Vec<String>,
    pub snapshot: Option<PreviewSnapshotData>,
    pub snapshot_error: Option<String>,
}

impl Default for PreviewData {
    fn default() -> Self {
        PreviewData {
            available: true,
            pixels: Vec::new(),
            size: (0, 0),
            seq: 0,
            state: PreviewState::Idle,
            message: None,
            format: None,
            formats: Vec::new(),
            default_format_key: String::new(),
            requested_format_key: String::new(),
            frames: 0,
            emitted_frames: 0,
            dropped_frames: 0,
            errors: 0,
            measured_fps: 0.0,
            last_frame_age_ms: None,
            stalled: false,
            first_frame_ms: None,
            first_frame_timeout_ms: 5000,
            conflict_apps: Vec::new(),
            snapshot: None,
            snapshot_error: None,
        }
    }
}

impl PreviewData {
    pub fn has_frame(&self) -> bool {
        !self.pixels.is_empty() && self.size.0 > 0 && self.size.1 > 0
    }

    pub fn format_line(&self) -> String {
        self.format
            .as_ref()
            .map(PreviewFormatData::line)
            .unwrap_or_else(|| "No format yet".into())
    }

    pub fn button_label(&self) -> String {
        if self.formats.is_empty() {
            return "Format unavailable".into();
        }
        let chosen = self.format.as_ref().or_else(|| {
            if self.requested_format_key.is_empty() {
                self.formats
                    .iter()
                    .find(|format| format.key() == self.default_format_key)
            } else {
                self.formats
                    .iter()
                    .find(|format| format.key() == self.requested_format_key)
                    .or_else(|| {
                        self.formats
                            .iter()
                            .find(|format| format.key() == self.default_format_key)
                    })
            }
        });
        let current = chosen
            .map(PreviewFormatData::line)
            .unwrap_or_else(|| "No format yet".into());
        if self.requested_format_key.is_empty() {
            format!("Auto · {current}")
        } else {
            current
        }
    }

    fn resolutions(&self) -> Vec<(u32, u32)> {
        let mut values: Vec<(u32, u32)> = Vec::new();
        for format in &self.formats {
            let value = (format.width, format.height);
            if !values.contains(&value) {
                values.push(value);
            }
        }
        values.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then_with(|| a.0.cmp(&b.0)));
        values
    }

    fn best_format_for(
        &self,
        resolution: (u32, u32),
        rate: (u32, u32),
    ) -> Option<&PreviewFormatData> {
        self.formats
            .iter()
            .filter(|format| {
                (format.width, format.height) == resolution && format.rate_key() == rate
            })
            .min_by(|a, b| {
                codec_rank(&a.media_type)
                    .cmp(&codec_rank(&b.media_type))
                    .then_with(|| a.key().cmp(&b.key()))
            })
    }

    pub fn format_presets(&self) -> Vec<PreviewFormatPreset> {
        if self.formats.is_empty() {
            return Vec::new();
        }
        let auto_line = self
            .formats
            .iter()
            .find(|format| format.key() == self.default_format_key)
            .map(|format| {
                format!(
                    "Auto · {} · {} fps · {}",
                    resolution_label(format.width, format.height),
                    rate_label(format.frame_rate_num, format.frame_rate_den),
                    format.media_type
                )
            })
            .unwrap_or_else(|| "Auto (best available)".into());
        let mut presets = vec![PreviewFormatPreset {
            label: auto_line,
            key: String::new(),
        }];
        let available = self.resolutions();
        let preferred = [(3840, 2160), (1920, 1080), (1280, 720), (640, 480)];
        let mut ordered: Vec<(u32, u32)> = preferred
            .into_iter()
            .filter(|resolution| available.contains(resolution))
            .collect();
        for resolution in available {
            if !ordered.contains(&resolution) && resolution != (640, 360) {
                ordered.push(resolution);
            }
        }
        if ordered.is_empty() {
            ordered = self.resolutions();
        }
        for resolution in ordered {
            let mut rates: Vec<((u32, u32), f64)> = Vec::new();
            for format in self
                .formats
                .iter()
                .filter(|format| (format.width, format.height) == resolution)
            {
                let rate = format.rate_key();
                if !rates.iter().any(|(current, _)| *current == rate) {
                    rates.push((rate, format.fps()));
                }
            }
            rates.sort_by(|a, b| {
                b.1.partial_cmp(&a.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.cmp(&b.0))
            });
            let Some(max_rate) = rates
                .iter()
                .find(|(_, fps)| *fps <= 60.5)
                .or_else(|| rates.first())
                .copied()
            else {
                continue;
            };
            let mut chosen = vec![max_rate];
            if (max_rate.1 - 30.0).abs() > 0.5
                && let Some(near) = rates.iter().min_by(|a, b| {
                    (a.1 - 30.0)
                        .abs()
                        .partial_cmp(&(b.1 - 30.0).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                })
                && near.0 != max_rate.0
            {
                chosen.push(*near);
            }
            for (rate, _) in chosen {
                let Some(format) = self.best_format_for(resolution, rate) else {
                    continue;
                };
                presets.push(PreviewFormatPreset {
                    label: format!(
                        "{} · {} fps · {}",
                        resolution_label(resolution.0, resolution.1),
                        rate_label(rate.0, rate.1),
                        format.media_type
                    ),
                    key: format.key(),
                });
            }
        }
        presets
    }

    pub fn marked_format_presets(&self) -> Vec<PreviewFormatPreset> {
        let requested = &self.requested_format_key;
        self.format_presets()
            .into_iter()
            .map(|mut preset| {
                let selected = if preset.key.is_empty() {
                    requested.is_empty()
                } else {
                    requested == &preset.key
                };
                if selected {
                    preset.label = format!("✓ {}", preset.label);
                }
                preset
            })
            .collect()
    }

    pub fn is_active(&self) -> bool {
        self.state.is_active()
    }

    pub fn can_snapshot(&self) -> bool {
        self.state == PreviewState::Running && self.frames > 0
    }

    pub fn snapshot_gate(&self) -> Option<&'static str> {
        if self.can_snapshot() {
            None
        } else if self.state == PreviewState::Starting || self.state == PreviewState::Running {
            Some("Waiting for the first frame")
        } else {
            Some("Start the preview first")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PreviewData, PreviewFormatData, PreviewState};

    #[test]
    fn native_ui_preview_reports_frame_and_format() {
        let mut preview = PreviewData::default();
        assert!(!preview.has_frame());
        assert_eq!(preview.format_line(), "No format yet");
        preview.pixels = vec![1, 2, 3, 4];
        preview.size = (1, 1);
        preview.state = PreviewState::Running;
        preview.frames = 1;
        preview.format = Some(PreviewFormatData {
            width: 640,
            height: 480,
            frame_rate_num: 30,
            frame_rate_den: 1,
            media_type: "YUY2".into(),
        });
        assert!(preview.has_frame());
        assert_eq!(preview.format_line(), "640×480 · 30 fps · YUY2");
        assert_eq!(preview.state.label(), "Live");
        assert!(preview.can_snapshot());
    }

    #[test]
    fn preview_format_presets_offer_auto_and_smart_quality_choices() {
        let format = |width, height, num, media_type: &str| PreviewFormatData {
            width,
            height,
            frame_rate_num: num,
            frame_rate_den: 1,
            media_type: media_type.into(),
        };
        let mut preview = PreviewData {
            formats: vec![
                format(640, 480, 30, "YUY2"),
                format(1280, 720, 30, "NV12"),
                format(1280, 720, 60, "NV12"),
                format(1280, 720, 30, "MJPG"),
                format(1920, 1080, 30, "MJPG"),
                format(1920, 1080, 60, "NV12"),
                format(1920, 1080, 60, "MJPG"),
                format(3840, 2160, 30, "NV12"),
            ],
            format: Some(format(1280, 720, 30, "NV12")),
            default_format_key: "1280x720@30/1:NV12".into(),
            ..Default::default()
        };
        let presets = preview.format_presets();
        let labels: Vec<&str> = presets.iter().map(|preset| preset.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "Auto · 720p · 30 fps · NV12",
                "4K · 30 fps · NV12",
                "1080p · 60 fps · NV12",
                "1080p · 30 fps · MJPG",
                "720p · 60 fps · NV12",
                "720p · 30 fps · NV12",
                "640×480 · 30 fps · YUY2",
            ]
        );
        assert_eq!(presets[0].key, "");
        assert_eq!(presets[1].key, "3840x2160@30/1:NV12");
        assert_eq!(presets[2].key, "1920x1080@60/1:NV12");
        assert_eq!(presets[3].key, "1920x1080@30/1:MJPG");
        assert_eq!(preview.button_label(), "Auto · 1280×720 · 30 fps · NV12");
        preview.requested_format_key = "1920x1080@60/1:NV12".into();
        assert_eq!(preview.button_label(), "1280×720 · 30 fps · NV12");
        let marked = preview.marked_format_presets();
        assert_eq!(marked[2].label, "✓ 1080p · 60 fps · NV12");
        assert_eq!(marked[0].label, "Auto · 720p · 30 fps · NV12");
    }

    #[test]
    fn snapshot_gate_waits_for_first_frame_when_starting() {
        let mut preview = PreviewData {
            state: PreviewState::Starting,
            ..Default::default()
        };
        assert_eq!(preview.snapshot_gate(), Some("Waiting for the first frame"));
        preview.state = PreviewState::Idle;
        assert_eq!(preview.snapshot_gate(), Some("Start the preview first"));
        preview.state = PreviewState::Running;
        preview.frames = 1;
        assert_eq!(preview.snapshot_gate(), None);
    }
}
