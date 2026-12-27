pub const MIN_WINDOW_WIDTH: f64 = 640.0;
pub const MIN_WINDOW_HEIGHT: f64 = 420.0;
const FRAME_WIDTH: f64 = 32.0;
const FRAME_HEIGHT: f64 = 48.0;

pub fn fit_window(
    current: (f64, f64),
    work_area: (f64, f64),
    minimum: (f64, f64),
    frame: (f64, f64),
) -> (f64, f64) {
    let max_width = (work_area.0 - frame.0).max(minimum.0);
    let max_height = (work_area.1 - frame.1).max(minimum.1);
    (
        current.0.clamp(minimum.0, max_width),
        current.1.clamp(minimum.1, max_height),
    )
}

pub fn fit_to_work_area(current: (f64, f64), work_area: (f64, f64)) -> (f64, f64) {
    fit_window(
        current,
        work_area,
        (MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        (FRAME_WIDTH, FRAME_HEIGHT),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_100_percent_1080p_desktop_keeps_the_default_size() {
        assert_eq!(
            fit_to_work_area((1180.0, 820.0), (1920.0, 1040.0)),
            (1180.0, 820.0)
        );
    }

    #[test]
    fn a_200_percent_1080p_desktop_fits_the_default_window() {
        assert_eq!(
            fit_to_work_area((1180.0, 820.0), (960.0, 520.0)),
            (928.0, 472.0)
        );
    }

    #[test]
    fn a_150_percent_laptop_desktop_fits_the_default_window() {
        let fitted = fit_to_work_area((1180.0, 820.0), (910.6666667, 480.0));
        assert!(fitted.0 <= 878.7);
        assert_eq!(fitted.1, 432.0);
    }

    #[test]
    fn a_tiny_work_area_never_returns_less_than_the_minimum() {
        assert_eq!(
            fit_to_work_area((1180.0, 820.0), (500.0, 300.0)),
            (640.0, 420.0)
        );
    }

    #[test]
    fn an_oversized_restored_window_is_clamped() {
        assert_eq!(
            fit_to_work_area((2000.0, 1400.0), (1920.0, 1040.0)),
            (1888.0, 992.0)
        );
    }
}
