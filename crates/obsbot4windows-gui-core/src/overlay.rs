use crate::binding::{FieldValue, FieldView};
use crate::model::{Drag, Effect, Hit, RectF, State, UiCommand};
use crate::preview::PreviewState;
use obsbot_proto::values::{number, rounded};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const OVERLAY_MIN_SPAN_DEG: f32 = 2.0;
pub const OVERLAY_ANGLE_PRECISION: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlayTarget {
    Zone,
    Hand,
}

impl OverlayTarget {
    pub fn key(self) -> &'static str {
        match self {
            OverlayTarget::Zone => "zone",
            OverlayTarget::Hand => "hand",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OverlayTarget::Zone => "Zone",
            OverlayTarget::Hand => "Hand",
        }
    }

    pub fn pan_path(self) -> &'static str {
        match self {
            OverlayTarget::Zone => "zone.area.pan",
            OverlayTarget::Hand => "hand.area.pan",
        }
    }

    pub fn tilt_path(self) -> &'static str {
        match self {
            OverlayTarget::Zone => "zone.area.tilt",
            OverlayTarget::Hand => "hand.area.tilt",
        }
    }

    pub fn from_path(path: &str) -> Option<Self> {
        match path {
            "zone.area.pan" | "zone.area.tilt" => Some(OverlayTarget::Zone),
            "hand.area.pan" | "hand.area.tilt" => Some(OverlayTarget::Hand),
            _ => None,
        }
    }

    pub fn all() -> [Self; 2] {
        [OverlayTarget::Zone, OverlayTarget::Hand]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayHandle {
    Move,
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl OverlayHandle {
    pub fn label(self) -> &'static str {
        match self {
            OverlayHandle::Move => "move area",
            OverlayHandle::TopLeft => "top-left corner",
            OverlayHandle::Top => "top edge",
            OverlayHandle::TopRight => "top-right corner",
            OverlayHandle::Right => "right edge",
            OverlayHandle::BottomRight => "bottom-right corner",
            OverlayHandle::Bottom => "bottom edge",
            OverlayHandle::BottomLeft => "bottom-left corner",
            OverlayHandle::Left => "left edge",
        }
    }

    pub fn all() -> [Self; 9] {
        [
            OverlayHandle::TopLeft,
            OverlayHandle::Top,
            OverlayHandle::TopRight,
            OverlayHandle::Right,
            OverlayHandle::BottomRight,
            OverlayHandle::Bottom,
            OverlayHandle::BottomLeft,
            OverlayHandle::Left,
            OverlayHandle::Move,
        ]
    }

    pub fn uses_left(self) -> bool {
        matches!(
            self,
            OverlayHandle::TopLeft | OverlayHandle::BottomLeft | OverlayHandle::Left
        )
    }

    pub fn uses_right(self) -> bool {
        matches!(
            self,
            OverlayHandle::TopRight | OverlayHandle::BottomRight | OverlayHandle::Right
        )
    }

    pub fn uses_top(self) -> bool {
        matches!(
            self,
            OverlayHandle::TopLeft | OverlayHandle::Top | OverlayHandle::TopRight
        )
    }

    pub fn uses_bottom(self) -> bool {
        matches!(
            self,
            OverlayHandle::BottomLeft | OverlayHandle::Bottom | OverlayHandle::BottomRight
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl NormRect {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn clamped(self) -> Self {
        let left = self.left.clamp(0.0, 1.0);
        let top = self.top.clamp(0.0, 1.0);
        let right = self.right.clamp(0.0, 1.0);
        let bottom = self.bottom.clamp(0.0, 1.0);
        Self {
            left: left.min(right),
            top: top.min(bottom),
            right: right.max(left),
            bottom: bottom.max(top),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DegRect {
    pub pan_min: f32,
    pub pan_max: f32,
    pub tilt_min: f32,
    pub tilt_max: f32,
}

impl DegRect {
    pub fn ordered(pan_a: f32, pan_b: f32, tilt_a: f32, tilt_b: f32) -> Self {
        Self {
            pan_min: pan_a.min(pan_b),
            pan_max: pan_a.max(pan_b),
            tilt_min: tilt_a.min(tilt_b),
            tilt_max: tilt_a.max(tilt_b),
        }
    }

    pub fn approx_eq(self, other: Self, tolerance: f32) -> bool {
        (self.pan_min - other.pan_min).abs() <= tolerance
            && (self.pan_max - other.pan_max).abs() <= tolerance
            && (self.tilt_min - other.tilt_min).abs() <= tolerance
            && (self.tilt_max - other.tilt_max).abs() <= tolerance
    }

    pub fn text(self) -> String {
        format!(
            "pan {:.1}..{:.1}° tilt {:.1}..{:.1}°",
            self.pan_min, self.pan_max, self.tilt_min, self.tilt_max
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameMapping {
    pub pan_min: f32,
    pub pan_max: f32,
    pub tilt_min: f32,
    pub tilt_max: f32,
    pub calibrated: bool,
}

impl FrameMapping {
    pub fn default_tiny2lite() -> Self {
        Self {
            pan_min: -150.0,
            pan_max: 150.0,
            tilt_min: -70.0,
            tilt_max: 90.0,
            calibrated: false,
        }
    }

    pub fn from_state(state: &State) -> Self {
        let field = state
            .field("zone.area.pan")
            .or_else(|| state.field("hand.area.pan"));
        let tilt_field = state
            .field("zone.area.tilt")
            .or_else(|| state.field("hand.area.tilt"));
        let component = |field: Option<&FieldView>, key: &str, min: bool| {
            field
                .and_then(|field| {
                    field
                        .components
                        .iter()
                        .find(|component| component.key == key)
                })
                .and_then(|component| if min { component.min } else { component.max })
                .map(|value| value as f32)
        };
        let default = Self::default_tiny2lite();
        Self {
            pan_min: component(field, "min", true).unwrap_or(default.pan_min),
            pan_max: component(field, "max", false).unwrap_or(default.pan_max),
            tilt_min: component(tilt_field, "min", true).unwrap_or(default.tilt_min),
            tilt_max: component(tilt_field, "max", false).unwrap_or(default.tilt_max),
            calibrated: false,
        }
    }

    pub fn pan_span(self) -> f32 {
        (self.pan_max - self.pan_min).abs().max(f32::EPSILON)
    }

    pub fn tilt_span(self) -> f32 {
        (self.tilt_max - self.tilt_min).abs().max(f32::EPSILON)
    }

    pub fn norm_from_deg(self, rect: DegRect) -> NormRect {
        let left = (rect.pan_min - self.pan_min) / self.pan_span();
        let right = (rect.pan_max - self.pan_min) / self.pan_span();
        let top = (self.tilt_max - rect.tilt_max) / self.tilt_span();
        let bottom = (self.tilt_max - rect.tilt_min) / self.tilt_span();
        NormRect::new(left, top, right, bottom).clamped()
    }

    pub fn deg_from_norm(self, rect: NormRect) -> DegRect {
        let rect = rect.clamped();
        let pan_min = self.pan_min + rect.left * self.pan_span();
        let pan_max = self.pan_min + rect.right * self.pan_span();
        let tilt_max = self.tilt_max - rect.top * self.tilt_span();
        let tilt_min = self.tilt_max - rect.bottom * self.tilt_span();
        round_deg_rect(DegRect::ordered(pan_min, pan_max, tilt_min, tilt_max))
    }

    pub fn point_norm_from_deg(self, pan: f32, tilt: f32) -> (f32, f32) {
        (
            ((pan - self.pan_min) / self.pan_span()).clamp(0.0, 1.0),
            ((self.tilt_max - tilt) / self.tilt_span()).clamp(0.0, 1.0),
        )
    }

    pub fn point_deg_from_norm(self, x: f32, y: f32) -> (f32, f32) {
        let x = x.clamp(0.0, 1.0);
        let y = y.clamp(0.0, 1.0);
        (
            self.pan_min + x * self.pan_span(),
            self.tilt_max - y * self.tilt_span(),
        )
    }
}

pub fn round_deg(value: f32) -> f32 {
    rounded(f64::from(value), OVERLAY_ANGLE_PRECISION)
        .as_f64()
        .unwrap_or(0.0) as f32
}

pub fn round_deg_rect(rect: DegRect) -> DegRect {
    DegRect {
        pan_min: round_deg(rect.pan_min),
        pan_max: round_deg(rect.pan_max),
        tilt_min: round_deg(rect.tilt_min),
        tilt_max: round_deg(rect.tilt_max),
    }
}

pub fn clamp_deg_rect(rect: DegRect, mapping: FrameMapping) -> DegRect {
    let min_span = OVERLAY_MIN_SPAN_DEG
        .min(mapping.pan_span())
        .min(mapping.tilt_span());
    let mut pan_min = rect.pan_min.clamp(mapping.pan_min, mapping.pan_max);
    let mut pan_max = rect.pan_max.clamp(mapping.pan_min, mapping.pan_max);
    if pan_min > pan_max {
        std::mem::swap(&mut pan_min, &mut pan_max);
    }
    if pan_max - pan_min < min_span {
        let center = (pan_min + pan_max) * 0.5;
        pan_min = (center - min_span * 0.5).clamp(mapping.pan_min, mapping.pan_max - min_span);
        pan_max = pan_min + min_span;
    }
    let mut tilt_min = rect.tilt_min.clamp(mapping.tilt_min, mapping.tilt_max);
    let mut tilt_max = rect.tilt_max.clamp(mapping.tilt_min, mapping.tilt_max);
    if tilt_min > tilt_max {
        std::mem::swap(&mut tilt_min, &mut tilt_max);
    }
    if tilt_max - tilt_min < min_span {
        let center = (tilt_min + tilt_max) * 0.5;
        tilt_min = (center - min_span * 0.5).clamp(mapping.tilt_min, mapping.tilt_max - min_span);
        tilt_max = tilt_min + min_span;
    }
    round_deg_rect(DegRect {
        pan_min,
        pan_max,
        tilt_min,
        tilt_max,
    })
}

pub fn adjust_deg_rect(
    start: DegRect,
    handle: OverlayHandle,
    dx: f32,
    dy: f32,
    mapping: FrameMapping,
) -> DegRect {
    let min_span = OVERLAY_MIN_SPAN_DEG
        .min(mapping.pan_span())
        .min(mapping.tilt_span());
    let width = start.pan_max - start.pan_min;
    let height = start.tilt_max - start.tilt_min;
    let mut rect = start;
    if handle == OverlayHandle::Move {
        let pan_min = (start.pan_min + dx).clamp(mapping.pan_min, mapping.pan_max - width);
        let tilt_min = (start.tilt_min + dy).clamp(mapping.tilt_min, mapping.tilt_max - height);
        rect.pan_min = pan_min;
        rect.pan_max = pan_min + width;
        rect.tilt_min = tilt_min;
        rect.tilt_max = tilt_min + height;
        return round_deg_rect(rect);
    }
    if handle.uses_left() {
        rect.pan_min = (start.pan_min + dx).clamp(
            mapping.pan_min,
            (start.pan_max - min_span).max(mapping.pan_min),
        );
    }
    if handle.uses_right() {
        rect.pan_max = (start.pan_max + dx).clamp(
            (start.pan_min + min_span).min(mapping.pan_max),
            mapping.pan_max,
        );
    }
    if handle.uses_top() {
        rect.tilt_max = (start.tilt_max + dy).clamp(
            (start.tilt_min + min_span).min(mapping.tilt_max),
            mapping.tilt_max,
        );
    }
    if handle.uses_bottom() {
        rect.tilt_min = (start.tilt_min + dy).clamp(
            mapping.tilt_min,
            (start.tilt_max - min_span).max(mapping.tilt_min),
        );
    }
    clamp_deg_rect(rect, mapping)
}

pub fn drag_deg_rect(
    start: DegRect,
    handle: OverlayHandle,
    origin_deg: (f32, f32),
    current_deg: (f32, f32),
    mapping: FrameMapping,
) -> DegRect {
    adjust_deg_rect(
        start,
        handle,
        current_deg.0 - origin_deg.0,
        current_deg.1 - origin_deg.1,
        mapping,
    )
}

pub fn contain_rect(size: (u32, u32), frame: RectF) -> RectF {
    if size.0 == 0 || size.1 == 0 || frame.w <= 0.0 || frame.h <= 0.0 {
        return frame;
    }
    let image_aspect = size.0 as f32 / size.1 as f32;
    let frame_aspect = frame.w / frame.h;
    if frame_aspect > image_aspect {
        let width = frame.h * image_aspect;
        RectF::new(frame.x + (frame.w - width) * 0.5, frame.y, width, frame.h)
    } else {
        let height = frame.w / image_aspect;
        RectF::new(frame.x, frame.y + (frame.h - height) * 0.5, frame.w, height)
    }
}

pub fn norm_to_px(norm: NormRect, frame: RectF) -> RectF {
    let norm = norm.clamped();
    RectF::new(
        frame.x + norm.left * frame.w,
        frame.y + norm.top * frame.h,
        norm.width() * frame.w,
        norm.height() * frame.h,
    )
}

pub fn px_to_norm(frame: RectF, x: f32, y: f32) -> (f32, f32) {
    let nx = if frame.w > 0.0 {
        (x - frame.x) / frame.w
    } else {
        0.0
    };
    let ny = if frame.h > 0.0 {
        (y - frame.y) / frame.h
    } else {
        0.0
    };
    (nx.clamp(0.0, 1.0), ny.clamp(0.0, 1.0))
}

pub fn point_deg_from_px(frame: RectF, mapping: FrameMapping, x: f32, y: f32) -> (f32, f32) {
    let (nx, ny) = px_to_norm(frame, x, y);
    mapping.point_deg_from_norm(nx, ny)
}

pub fn handle_points(rect: RectF) -> Vec<(OverlayHandle, (f32, f32))> {
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    vec![
        (OverlayHandle::TopLeft, (rect.x, rect.y)),
        (OverlayHandle::Top, (cx, rect.y)),
        (OverlayHandle::TopRight, (rect.x + rect.w, rect.y)),
        (OverlayHandle::Right, (rect.x + rect.w, cy)),
        (
            OverlayHandle::BottomRight,
            (rect.x + rect.w, rect.y + rect.h),
        ),
        (OverlayHandle::Bottom, (cx, rect.y + rect.h)),
        (OverlayHandle::BottomLeft, (rect.x, rect.y + rect.h)),
        (OverlayHandle::Left, (rect.x, cy)),
    ]
}

pub fn handle_hit_rects(rect: RectF, size: f32) -> Vec<(OverlayHandle, RectF)> {
    handle_points(rect)
        .into_iter()
        .map(|(handle, (x, y))| {
            (
                handle,
                RectF::new(x - size * 0.5, y - size * 0.5, size, size),
            )
        })
        .collect()
}

pub fn handle_at(rect: RectF, x: f32, y: f32, size: f32) -> Option<OverlayHandle> {
    for (handle, hit) in handle_hit_rects(rect, size) {
        if hit.contains(x, y) {
            return Some(handle);
        }
    }
    if rect.contains(x, y) {
        Some(OverlayHandle::Move)
    } else {
        None
    }
}

pub fn target_box_norm(state: &State) -> Option<NormRect> {
    let detected = state
        .field("tracking.target.detected")
        .and_then(FieldView::boolean);
    if detected != Some(true) {
        return None;
    }
    let field = state.field("tracking.target.box")?;
    let FieldValue::Complex(text) = &field.value else {
        return None;
    };
    let value: Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    let read = |key: &str| object.get(key).and_then(Value::as_f64).map(|v| v as f32);
    let left = read("left")?;
    let top = read("top")?;
    let right = read("right")?;
    let bottom = read("bottom")?;
    let norm = NormRect::new(left, top, right, bottom).clamped();
    (norm.width() > 0.0 && norm.height() > 0.0).then_some(norm)
}

pub fn return_pose_point(state: &State, path: &str) -> Option<(f32, f32)> {
    let field = state.field(path)?;
    let FieldValue::Complex(text) = &field.value else {
        return None;
    };
    let value: Value = serde_json::from_str(text).ok()?;
    let pan = value.get("pan").and_then(Value::as_f64)? as f32;
    let tilt = value.get("tilt").and_then(Value::as_f64)? as f32;
    Some((pan.clamp(-150.0, 150.0), tilt.clamp(-70.0, 90.0)))
}

pub fn range_pair_from_field(field: &FieldView) -> Option<(f32, f32)> {
    let FieldValue::Complex(text) = &field.value else {
        return None;
    };
    let value: Value = serde_json::from_str(text).ok()?;
    range_pair_from_value(&value)
}

pub fn range_pair_from_value(value: &Value) -> Option<(f32, f32)> {
    let object = value.as_object()?;
    let min = object.get("min")?.as_f64()? as f32;
    let max = object.get("max")?.as_f64()? as f32;
    if !min.is_finite() || !max.is_finite() {
        return None;
    }
    Some((min.min(max), min.max(max)))
}

fn range_value(min: f32, max: f32) -> Value {
    let mut object = Map::new();
    object.insert("min".into(), number(f64::from(round_deg(min))));
    object.insert("max".into(), number(f64::from(round_deg(max))));
    Value::Object(object)
}

pub fn readback_deg_rect(state: &State, target: OverlayTarget) -> Option<DegRect> {
    let pan = range_pair_from_field(state.field(target.pan_path())?)?;
    let tilt = range_pair_from_field(state.field(target.tilt_path())?)?;
    Some(DegRect {
        pan_min: pan.0,
        pan_max: pan.1,
        tilt_min: tilt.0,
        tilt_max: tilt.1,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct OverlayState {
    pub visible: bool,
    pub target: OverlayTarget,
    pub drafts: BTreeMap<OverlayTarget, DegRect>,
    pub sent: BTreeMap<OverlayTarget, DegRect>,
    pub dragging: Option<(OverlayTarget, OverlayHandle)>,
    pub drag_start: Option<DegRect>,
    pub drag_origin_deg: (f32, f32),
    pub drag_origin_px: (f32, f32),
    pub drag_moved: bool,
    pub pending_select: Option<OverlayTarget>,
    pub layer: RectF,
    pub preview_size: (u32, u32),
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            visible: true,
            target: OverlayTarget::Zone,
            drafts: BTreeMap::new(),
            sent: BTreeMap::new(),
            dragging: None,
            drag_start: None,
            drag_origin_deg: (0.0, 0.0),
            drag_origin_px: (0.0, 0.0),
            drag_moved: false,
            pending_select: None,
            layer: RectF::default(),
            preview_size: (0, 0),
        }
    }
}

impl OverlayState {
    pub fn reset_for_device(&mut self) {
        self.drafts.clear();
        self.sent.clear();
        self.dragging = None;
        self.drag_start = None;
        self.drag_origin_px = (0.0, 0.0);
        self.drag_moved = false;
        self.pending_select = None;
        self.target = OverlayTarget::Zone;
        self.layer = RectF::default();
        self.preview_size = (0, 0);
    }

    pub fn display(
        &self,
        target: OverlayTarget,
        readback: Option<DegRect>,
    ) -> Option<(DegRect, bool)> {
        if let Some(draft) = self.drafts.get(&target) {
            Some((*draft, true))
        } else {
            readback.map(|rect| (rect, false))
        }
    }

    pub fn has_active_draft(&self) -> bool {
        self.drafts.contains_key(&self.target)
    }
}

impl State {
    pub fn overlay_mapping(&self) -> FrameMapping {
        FrameMapping::from_state(self)
    }

    pub fn overlay_readback(&self, target: OverlayTarget) -> Option<DegRect> {
        readback_deg_rect(self, target)
    }

    pub fn overlay_display(&self, target: OverlayTarget) -> Option<(DegRect, bool)> {
        self.overlay.display(target, self.overlay_readback(target))
    }

    pub fn overlay_draft_dirty(&self, target: OverlayTarget) -> bool {
        let Some(draft) = self.overlay.drafts.get(&target) else {
            return false;
        };
        let Some(readback) = self.overlay_readback(target) else {
            return false;
        };
        !draft.approx_eq(readback, 0.05)
    }

    pub fn overlay_waiting_readback(&self, target: OverlayTarget) -> bool {
        let Some(sent) = self.overlay.sent.get(&target) else {
            return false;
        };
        let Some(readback) = self.overlay_readback(target) else {
            return true;
        };
        !readback.approx_eq(*sent, 0.05)
    }

    fn overlay_preview_ready(&self) -> bool {
        self.preview.state == PreviewState::Running && self.preview.has_frame()
    }

    fn overlay_preview_explanation(&self) -> Option<String> {
        if !self.overlay_preview_ready() {
            return Some(
                "start preview to edit visually; numeric fields remain in Zones and Hand".into(),
            );
        }
        if !self.overlay.visible {
            return Some("preview overlay is hidden".into());
        }
        None
    }

    pub fn overlay_handle_disable_reason(&self, handle: OverlayHandle) -> Option<String> {
        let _ = handle;
        if let Some(reason) = self.overlay_preview_explanation() {
            return Some(reason);
        }
        let target = self.overlay.target;
        if self.overlay_readback(target).is_none() {
            return Some("area readback unavailable".into());
        }
        if self.overlay_waiting_readback(target) {
            return Some("waiting for readback".into());
        }
        self.field_disable_reason(target.pan_path())
            .or_else(|| self.field_disable_reason(target.tilt_path()))
    }

    pub fn overlay_apply_disable_reason(&self) -> Option<String> {
        if let Some(reason) = self.overlay_preview_explanation() {
            return Some(reason);
        }
        let target = self.overlay.target;
        if self.overlay_readback(target).is_none() {
            return Some("area readback unavailable".into());
        }
        if self.overlay_waiting_readback(target) {
            return Some("waiting for readback".into());
        }
        if !self.overlay_draft_dirty(target) {
            return Some("no area changes to apply".into());
        }
        self.field_disable_reason(target.pan_path())
            .or_else(|| self.field_disable_reason(target.tilt_path()))
    }

    pub fn overlay_reset_disable_reason(&self) -> Option<String> {
        let target = self.overlay.target;
        if !self.overlay.drafts.contains_key(&target) {
            return Some("no area draft".into());
        }
        if self.overlay_waiting_readback(target) {
            return Some("waiting for readback".into());
        }
        None
    }

    pub fn overlay_toggle(&mut self) -> Vec<Effect> {
        self.overlay.visible = !self.overlay.visible;
        if !self.overlay.visible {
            self.overlay.dragging = None;
            self.overlay.drag_start = None;
            self.overlay.pending_select = None;
            self.overlay.drag_moved = false;
            self.drag = None;
        }
        self.last_event = if self.overlay.visible {
            "preview overlay shown".into()
        } else {
            "preview overlay hidden".into()
        };
        vec![Effect::Redraw]
    }

    pub fn overlay_select_target(&mut self, target: OverlayTarget) -> Vec<Effect> {
        if self.overlay.target != target {
            self.overlay.target = target;
            self.overlay.dragging = None;
            self.overlay.drag_start = None;
            self.overlay.pending_select = None;
            self.overlay.drag_moved = false;
            self.drag = None;
            if self.overlay.visible {
                self.focus = Some(Hit::OverlayGrip(OverlayHandle::Move));
            }
            self.last_event = format!("area editor target {}", target.label().to_lowercase());
        }
        vec![Effect::Redraw]
    }

    pub fn overlay_handle_down(&mut self, handle: OverlayHandle, x: f32, y: f32) -> Vec<Effect> {
        if let Some(reason) = self.overlay_handle_disable_reason(handle) {
            return self.fail_local(reason);
        }
        let target = self.overlay.target;
        let Some((display, _)) = self.overlay_display(target) else {
            return self.fail_local("area readback unavailable".into());
        };
        let mapping = self.overlay_mapping();
        self.overlay.drafts.entry(target).or_insert(display);
        self.overlay.dragging = Some((target, handle));
        self.overlay.drag_start = Some(display);
        self.overlay.drag_origin_deg = point_deg_from_px(self.overlay.layer, mapping, x, y);
        self.overlay.drag_origin_px = (x, y);
        self.overlay.drag_moved = false;
        self.overlay.pending_select = if handle == OverlayHandle::Move {
            OverlayTarget::all().into_iter().find(|other| {
                *other != target
                    && self.overlay_display(*other).is_some_and(|(other_rect, _)| {
                        let px = norm_to_px(mapping.norm_from_deg(other_rect), self.overlay.layer);
                        px.contains(x, y)
                    })
            })
        } else {
            None
        };
        self.drag = Some(Drag::Overlay);
        self.focus = Some(Hit::OverlayGrip(handle));
        self.focus_visible = false;
        let _ = self.pointer;
        self.pointer = (x, y);
        self.last_event = format!(
            "dragging {} {}",
            target.label().to_lowercase(),
            handle.label()
        );
        vec![Effect::Redraw]
    }

    pub fn overlay_pointer_move(&mut self, x: f32, y: f32) {
        let Some((target, handle)) = self.overlay.dragging else {
            return;
        };
        let Some(start) = self.overlay.drag_start else {
            return;
        };
        if (x - self.overlay.drag_origin_px.0).abs() > 0.5
            || (y - self.overlay.drag_origin_px.1).abs() > 0.5
        {
            self.overlay.drag_moved = true;
        }
        let mapping = self.overlay_mapping();
        let current = point_deg_from_px(self.overlay.layer, mapping, x, y);
        let next = drag_deg_rect(
            start,
            handle,
            self.overlay.drag_origin_deg,
            current,
            mapping,
        );
        self.overlay.drafts.insert(target, next);
        self.last_event = format!("{} draft {}", target.label().to_lowercase(), next.text());
    }

    pub fn overlay_pointer_up(&mut self) -> Vec<Effect> {
        let (target, _) = match self.overlay.dragging.take() {
            Some(dragging) => dragging,
            None => return Vec::new(),
        };
        let moved = self.overlay.drag_moved;
        let pending = self.overlay.pending_select.take();
        self.overlay.drag_start = None;
        self.overlay.drag_moved = false;
        if !moved && let Some(next_target) = pending {
            let readback = self.overlay_readback(target);
            if self.overlay.drafts.get(&target).copied() == readback {
                self.overlay.drafts.remove(&target);
            }
            let mut effects = self.overlay_select_target(next_target);
            if effects.is_empty() {
                effects.push(Effect::Redraw);
            }
            return effects;
        }
        vec![Effect::Redraw]
    }

    pub fn overlay_nudge(&mut self, dx: f32, dy: f32) -> Vec<Effect> {
        let Some(Hit::OverlayGrip(handle)) = self.focus else {
            return Vec::new();
        };
        if let Some(reason) = self.overlay_handle_disable_reason(handle) {
            return self.fail_local(reason);
        }
        let target = self.overlay.target;
        let Some((display, _)) = self.overlay_display(target) else {
            return self.fail_local("area readback unavailable".into());
        };
        let start = self.overlay.drafts.get(&target).copied().unwrap_or(display);
        let next = adjust_deg_rect(start, handle, dx, dy, self.overlay_mapping());
        self.overlay.drafts.insert(target, next);
        self.last_event = format!("{} draft {}", target.label().to_lowercase(), next.text());
        vec![Effect::Redraw]
    }

    pub fn overlay_apply(&mut self) -> Vec<Effect> {
        if let Some(reason) = self.overlay_apply_disable_reason() {
            return self.fail_local(reason);
        }
        let target = self.overlay.target;
        let Some(draft) = self.overlay.drafts.get(&target).copied() else {
            return self.fail_local("no area draft".into());
        };
        let Some(readback) = self.overlay_readback(target) else {
            return self.fail_local("area readback unavailable".into());
        };
        let mut effects = Vec::new();
        if (draft.pan_min - readback.pan_min).abs() > 0.05
            || (draft.pan_max - readback.pan_max).abs() > 0.05
        {
            effects.extend(self.command_effect(UiCommand::Set {
                path: target.pan_path().into(),
                value: range_value(draft.pan_min, draft.pan_max),
            }));
        }
        if (draft.tilt_min - readback.tilt_min).abs() > 0.05
            || (draft.tilt_max - readback.tilt_max).abs() > 0.05
        {
            effects.extend(self.command_effect(UiCommand::Set {
                path: target.tilt_path().into(),
                value: range_value(draft.tilt_min, draft.tilt_max),
            }));
        }
        if effects.is_empty() {
            self.overlay.drafts.remove(&target);
            return vec![Effect::Redraw];
        }
        self.overlay.sent.insert(target, draft);
        self.last_event = format!(
            "applying {} area {}",
            target.label().to_lowercase(),
            draft.text()
        );
        effects
    }

    pub fn overlay_reset(&mut self) -> Vec<Effect> {
        if let Some(reason) = self.overlay_reset_disable_reason() {
            return self.fail_local(reason);
        }
        let target = self.overlay.target;
        self.overlay.drafts.remove(&target);
        self.overlay.sent.remove(&target);
        if matches!(self.overlay.dragging, Some((dragging, _)) if dragging == target) {
            self.overlay.dragging = None;
            self.overlay.drag_start = None;
            self.drag = None;
        }
        self.last_event = format!("{} area draft reset", target.label().to_lowercase());
        vec![Effect::Redraw]
    }

    pub fn overlay_sync_readback(&mut self) {
        for target in OverlayTarget::all() {
            let Some(readback) = self.overlay_readback(target) else {
                continue;
            };
            let Some(draft) = self.overlay.drafts.get(&target).copied() else {
                self.overlay.sent.remove(&target);
                continue;
            };
            if let Some(sent) = self.overlay.sent.get(&target).copied() {
                if readback.approx_eq(sent, 0.05) {
                    self.overlay.sent.remove(&target);
                    if draft.approx_eq(sent, 0.05) {
                        self.overlay.drafts.remove(&target);
                    }
                }
            } else if readback.approx_eq(draft, 0.05) {
                self.overlay.drafts.remove(&target);
            }
        }
    }

    pub fn overlay_command_finished(&mut self, command: &UiCommand, result: &Result<(), String>) {
        if result.is_ok() {
            return;
        }
        let Some(path) = command.path() else {
            return;
        };
        let Some(target) = OverlayTarget::from_path(path) else {
            return;
        };
        self.overlay.sent.remove(&target);
    }
}
