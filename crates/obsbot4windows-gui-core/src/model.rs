#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Theme,
    Sleep,
    StopTracking,
    Center,
    GimbalStop,
    ApplyBrightness,
    Fps30,
    Fps60,
    AutoZoom,
    ExposureMinus,
    ExposurePlus,
    Refresh,
    OpenPreview,
    OpenGimbal,
    ApplyExposure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Gimbal,
    Brightness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    ThemeChanged(bool),
    PreviewStart,
    PreviewStop,
    Redraw,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }
}

pub struct GimbalMapping;

impl GimbalMapping {
    pub fn pan_tilt_at(pad: RectF, x: f32, y: f32) -> (f32, f32) {
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        let pan = ((x - cx) / available * 150.0).clamp(-150.0, 150.0);
        let tilt = (-(y - cy) / available * 90.0).clamp(-90.0, 90.0);
        (pan, tilt)
    }

    pub fn marker_at(pad: RectF, pan: f32, tilt: f32) -> (f32, f32) {
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        (
            cx + (pan / 150.0) * available,
            cy - (tilt / 90.0) * available,
        )
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub dark: bool,
    pub scale: f32,
    pub client_w: f32,
    pub client_h: f32,
    pub hover: Option<Hit>,
    pub drag: Option<Drag>,
    pub asleep: bool,
    pub tracking: u8,
    pub brightness: f32,
    pub brightness_dirty: bool,
    pub frame_rate: u32,
    pub auto_zoom: bool,
    pub exposure_us: u32,
    pub exposure_dirty: bool,
    pub pan: f32,
    pub tilt: f32,
    pub last_event: String,
    pub hits: Vec<(Hit, RectF)>,
    pub brightness_slider: RectF,
    pub gimbal_pad: RectF,
}

impl State {
    pub fn new(light: bool) -> Self {
        Self {
            dark: !light,
            scale: 1.0,
            client_w: 1180.0,
            client_h: 820.0,
            hover: None,
            drag: None,
            asleep: false,
            tracking: 0,
            brightness: 55.0,
            brightness_dirty: false,
            frame_rate: 30,
            auto_zoom: true,
            exposure_us: 7800,
            exposure_dirty: false,
            pan: 0.0,
            tilt: 0.0,
            last_event: "10:42:08".into(),
            hits: Vec::new(),
            brightness_slider: RectF::default(),
            gimbal_pad: RectF::default(),
        }
    }

    pub fn on_size(&mut self, width: u32, height: u32, dpi: u32) {
        self.scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        self.client_w = width as f32 / self.scale;
        self.client_h = height as f32 / self.scale;
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> Vec<Effect> {
        match self.drag {
            Some(Drag::Gimbal) => {
                let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y);
                self.pan = pan;
                self.tilt = tilt;
            }
            Some(Drag::Brightness) => self.move_brightness(x),
            None => {
                self.hover = self
                    .hits
                    .iter()
                    .find(|(_, rect)| rect.contains(x, y))
                    .map(|(hit, _)| *hit);
            }
        }
        vec![Effect::Redraw]
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> Vec<Effect> {
        if self.gimbal_pad.contains(x, y) {
            self.drag = Some(Drag::Gimbal);
            let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y);
            self.pan = pan;
            self.tilt = tilt;
            return vec![Effect::Redraw];
        }
        if self.brightness_slider.contains(x, y) {
            self.drag = Some(Drag::Brightness);
            self.move_brightness(x);
            return vec![Effect::Redraw];
        }
        let clicked = self
            .hits
            .iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit);
        match clicked {
            Some(hit) => self.apply_hit(hit),
            None => vec![Effect::Redraw],
        }
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        self.drag = None;
        vec![Effect::Redraw]
    }

    pub fn press_key(&mut self, key: char) -> Vec<Effect> {
        if key == 'l' || key == 'L' {
            self.dark = !self.dark;
            vec![Effect::ThemeChanged(self.dark), Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    fn move_brightness(&mut self, x: f32) {
        let slider = self.brightness_slider;
        let fraction = ((x - (slider.x + 8.0)) / 180.0).clamp(0.0, 1.0);
        self.brightness = (fraction * 100.0).round();
        self.brightness_dirty = true;
    }

    fn apply_hit(&mut self, hit: Hit) -> Vec<Effect> {
        match hit {
            Hit::Theme => {
                self.dark = !self.dark;
                return vec![Effect::ThemeChanged(self.dark), Effect::Redraw];
            }
            Hit::Sleep => {
                self.asleep = !self.asleep;
                self.last_event = if self.asleep {
                    "sleep sent".into()
                } else {
                    "wake sent".into()
                };
                let preview = if self.asleep {
                    Effect::PreviewStop
                } else {
                    Effect::PreviewStart
                };
                return vec![preview, Effect::Redraw];
            }
            Hit::StopTracking => {
                self.tracking = 2;
                self.last_event = "tracking.mode=static".into();
            }
            Hit::Center => {
                self.pan = 0.0;
                self.tilt = 0.0;
                self.last_event = "gimbal.move".into();
            }
            Hit::GimbalStop => self.last_event = "gimbal.stop".into(),
            Hit::ApplyBrightness => {
                self.brightness_dirty = false;
                self.last_event = "brightness applied".into();
            }
            Hit::Fps30 => {
                self.frame_rate = 30;
                self.last_event = "frame_rate=30".into();
            }
            Hit::Fps60 => {
                self.frame_rate = 60;
                self.last_event = "frame_rate=60".into();
            }
            Hit::AutoZoom => {
                self.auto_zoom = !self.auto_zoom;
                self.last_event = if self.auto_zoom {
                    "auto_zoom on".into()
                } else {
                    "auto_zoom off".into()
                };
            }
            Hit::ExposureMinus => {
                self.exposure_us = self.exposure_us.saturating_sub(200).max(200);
                self.exposure_dirty = true;
                self.last_event = "exposure edited".into();
            }
            Hit::ExposurePlus => {
                self.exposure_us = (self.exposure_us + 200).min(10000);
                self.exposure_dirty = true;
                self.last_event = "exposure edited".into();
            }
            Hit::ApplyExposure => {
                self.exposure_dirty = false;
                self.last_event = "exposure applied".into();
            }
            Hit::Refresh => self.last_event = "state refreshed".into(),
            Hit::OpenPreview => self.last_event = "open preview".into(),
            Hit::OpenGimbal => self.last_event = "open gimbal pad".into(),
        }
        vec![Effect::Redraw]
    }
}

#[cfg(test)]
mod tests {
    use super::{Drag, Effect, GimbalMapping, Hit, RectF, State};

    #[test]
    fn native_ui_rect_hit_edges_are_inclusive() {
        let rect = RectF::new(10.0, 20.0, 30.0, 40.0);
        assert!(rect.contains(10.0, 20.0));
        assert!(rect.contains(40.0, 60.0));
        assert!(!rect.contains(41.0, 60.0));
        assert!(!rect.contains(9.0, 20.0));
    }

    #[test]
    fn native_ui_gimbal_mapping_round_trips_and_clamps() {
        let pad = RectF::new(100.0, 50.0, 236.0, 236.0);
        let (pan, tilt) = GimbalMapping::pan_tilt_at(pad, 100.0 + 236.0 * 0.5, 50.0 + 236.0 * 0.5);
        assert!(pan.abs() < 0.001);
        assert!(tilt.abs() < 0.001);
        let (cx, cy) = GimbalMapping::marker_at(pad, pan, tilt);
        assert!((cx - 218.0).abs() < 0.001);
        assert!((cy - 168.0).abs() < 0.001);
        let (right, top) = GimbalMapping::pan_tilt_at(pad, 1000.0, -1000.0);
        assert_eq!((right, top), (150.0, 90.0));
        let (left, bottom) = GimbalMapping::pan_tilt_at(pad, -1000.0, 1000.0);
        assert_eq!((left, bottom), (-150.0, -90.0));
    }

    #[test]
    fn native_ui_state_emits_preview_effects_and_tracks_drag() {
        let mut state = State::new(false);
        state.gimbal_pad = RectF::new(10.0, 10.0, 236.0, 236.0);
        let effects = state.pointer_down(128.0, 128.0);
        assert_eq!(effects, vec![Effect::Redraw]);
        assert_eq!(state.drag, Some(Drag::Gimbal));
        state.pointer_move(128.0 + 100.0, 128.0);
        assert!(state.pan > 100.0);
        assert_eq!(state.pointer_up(), vec![Effect::Redraw]);
        assert_eq!(state.drag, None);
    }

    #[test]
    fn native_ui_state_toggles_sleep_preview_and_theme() {
        let mut state = State::new(true);
        let rect = RectF::new(0.0, 0.0, 100.0, 30.0);
        state.hits.push((Hit::Sleep, rect));
        let effects = state.pointer_down(5.0, 5.0);
        assert!(state.asleep);
        assert!(effects.contains(&Effect::PreviewStop));
        let effects = state.pointer_down(5.0, 5.0);
        assert!(!state.asleep);
        assert!(effects.contains(&Effect::PreviewStart));
        let effects = state.press_key('l');
        assert!(state.dark);
        assert!(effects.contains(&Effect::ThemeChanged(true)));
    }
}
