use obsbot4windows_gui_core::model::RectF;
use obsbot4windows_gui_core::overlay::{
    DegRect, FrameMapping, NormRect, OverlayHandle, adjust_deg_rect, clamp_deg_rect, contain_rect,
    drag_deg_rect, handle_at, handle_hit_rects, handle_points, norm_to_px, point_deg_from_px,
    px_to_norm, round_deg, round_deg_rect,
};

#[test]
fn mapping_round_trips_norm_deg_and_points_with_clamping() {
    let mapping = FrameMapping::default_tiny2lite();
    let norm = NormRect::new(0.2, 0.1, 0.7, 0.8);
    let deg = mapping.deg_from_norm(norm);
    assert!(deg.pan_min < deg.pan_max);
    assert!(deg.tilt_min < deg.tilt_max);
    let back = mapping.norm_from_deg(deg);
    assert!((back.left - norm.left).abs() < 0.002);
    assert!((back.top - norm.top).abs() < 0.002);
    assert!((back.right - norm.right).abs() < 0.002);
    assert!((back.bottom - norm.bottom).abs() < 0.002);
    let clamped = mapping.deg_from_norm(NormRect::new(-1.0, -2.0, 3.0, 4.0));
    assert!((clamped.pan_min + 150.0).abs() < 0.11);
    assert!((clamped.pan_max - 150.0).abs() < 0.11);
    assert!((clamped.tilt_min + 70.0).abs() < 0.11);
    assert!((clamped.tilt_max - 90.0).abs() < 0.11);
    let (nx, ny) = mapping.point_norm_from_deg(0.0, 10.0);
    let (pan, tilt) = mapping.point_deg_from_norm(nx, ny);
    assert!((pan - 0.0).abs() < 0.01);
    assert!((tilt - 10.0).abs() < 0.01);
    assert_eq!(mapping.point_norm_from_deg(999.0, -999.0), (1.0, 1.0));
}

#[test]
fn rounding_precision_and_round_trip_fit() {
    assert_eq!(round_deg(12.34), 12.3);
    assert_eq!(round_deg(-12.36), -12.4);
    let rect = round_deg_rect(DegRect::ordered(1.26, 10.04, -5.05, 4.94));
    assert_eq!(rect.pan_min, 1.3);
    assert_eq!(rect.tilt_max, 4.9);
}

#[test]
fn resize_and_move_handles_clamp_bounds_and_minimum_span() {
    let mapping = FrameMapping::default_tiny2lite();
    let start = DegRect::ordered(-30.0, 30.0, -20.0, 20.0);
    let moved = adjust_deg_rect(start, OverlayHandle::Move, 500.0, -500.0, mapping);
    assert!((moved.pan_max - 150.0).abs() < 0.11);
    assert!((moved.pan_min - 90.0).abs() < 0.11);
    assert!((moved.tilt_min + 70.0).abs() < 0.11);
    assert!((moved.tilt_max + 30.0).abs() < 0.11);
    let left = adjust_deg_rect(start, OverlayHandle::Left, -500.0, 0.0, mapping);
    assert!((left.pan_min + 150.0).abs() < 0.11);
    assert_eq!(left.pan_max, 30.0);
    let cross = adjust_deg_rect(start, OverlayHandle::Left, 500.0, 0.0, mapping);
    assert!(cross.pan_max - cross.pan_min >= 2.0 - 0.11);
    let corner = adjust_deg_rect(start, OverlayHandle::TopRight, 500.0, 500.0, mapping);
    assert!((corner.pan_max - 150.0).abs() < 0.11);
    assert!(corner.tilt_max - corner.tilt_min >= 2.0 - 0.11);
    let drag = drag_deg_rect(
        start,
        OverlayHandle::Bottom,
        (0.0, 0.0),
        (0.0, 10.0),
        mapping,
    );
    assert!((drag.tilt_min - (-10.0)).abs() < 0.11);
    assert_eq!(drag.pan_min, start.pan_min);
    let clamped = clamp_deg_rect(
        DegRect {
            pan_min: 200.0,
            pan_max: 200.0,
            tilt_min: -200.0,
            tilt_max: -200.0,
        },
        mapping,
    );
    assert!(clamped.pan_max - clamped.pan_min >= 2.0 - 0.11);
    assert!(clamped.tilt_max - clamped.tilt_min >= 2.0 - 0.11);
    assert!(clamped.pan_max <= 150.0 && clamped.pan_min >= -150.0);
    assert!(clamped.tilt_max <= 90.0 && clamped.tilt_min >= -70.0);
}

#[test]
fn handle_points_hit_rects_and_body_hit_are_ordered() {
    let rect = RectF::new(100.0, 100.0, 200.0, 100.0);
    let points = handle_points(rect);
    assert_eq!(points.len(), 8);
    assert_eq!(points[0].0, OverlayHandle::TopLeft);
    assert_eq!(handle_hit_rects(rect, 12.0).len(), 8);
    assert_eq!(
        handle_at(rect, 100.0, 100.0, 12.0),
        Some(OverlayHandle::TopLeft)
    );
    assert_eq!(
        handle_at(rect, 300.0, 150.0, 12.0),
        Some(OverlayHandle::Right)
    );
    assert_eq!(
        handle_at(rect, 200.0, 100.0, 12.0),
        Some(OverlayHandle::Top)
    );
    assert_eq!(
        handle_at(rect, 150.0, 150.0, 12.0),
        Some(OverlayHandle::Move)
    );
    assert_eq!(handle_at(rect, 10.0, 10.0, 12.0), None);
    assert!(OverlayHandle::TopLeft.uses_left() && OverlayHandle::TopLeft.uses_top());
    assert!(!OverlayHandle::TopLeft.uses_right());
    assert!(OverlayHandle::BottomRight.uses_right() && OverlayHandle::BottomRight.uses_bottom());
}

#[test]
fn letterbox_containment_and_pixel_norm_mapping() {
    let frame = RectF::new(0.0, 0.0, 308.0, 148.0);
    let landscape = contain_rect((640, 480), frame);
    assert!((landscape.h - 148.0).abs() < 0.01);
    assert!((landscape.w - 197.33).abs() < 0.1);
    assert!((landscape.x - 55.33).abs() < 0.1);
    assert!((landscape.y - 0.0).abs() < 0.01);
    let portrait = contain_rect((480, 640), frame);
    assert!((portrait.w - 111.0).abs() < 0.01);
    assert!((portrait.h - 148.0).abs() < 0.01);
    assert!(portrait.x > 0.0 && portrait.y.abs() < 0.01);
    assert_eq!(contain_rect((0, 0), frame), frame);
    let norm = NormRect::new(0.25, 0.5, 0.75, 0.75);
    let px = norm_to_px(norm, landscape);
    let (nx, ny) = px_to_norm(landscape, px.x + px.w * 0.5, px.y + px.h * 0.25);
    assert!((nx - 0.5).abs() < 0.001);
    assert!((ny - 0.5625).abs() < 0.001);
    let mapping = FrameMapping::default_tiny2lite();
    let deg = point_deg_from_px(
        landscape,
        mapping,
        landscape.x + landscape.w * 0.5,
        landscape.y + landscape.h * 0.5,
    );
    assert!(deg.0.abs() < 0.01);
    assert!((deg.1 - 10.0).abs() < 0.01);
}

#[test]
fn mapping_spans_cover_tilt_and_pan_ranges() {
    let m = FrameMapping::default_tiny2lite();
    assert_eq!(m.pan_min, -150.0);
    assert_eq!(m.tilt_max, 90.0);
    assert_eq!(m.pan_span(), 300.0);
    assert_eq!(m.tilt_span(), 160.0);
}
