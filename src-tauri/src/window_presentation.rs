use dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use serde::{Deserialize, Serialize};

pub const QUICK_DEFAULT: LogicalSize<f64> = LogicalSize::new(380.0, 520.0);
pub const QUICK_MIN: LogicalSize<f64> = LogicalSize::new(340.0, 400.0);
pub const QUICK_MAX: LogicalSize<f64> = LogicalSize::new(520.0, 760.0);

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WindowPresentation {
    #[default]
    Quick,
    Manager,
}

// Physical coordinates throughout; negative monitor origins and DPI scaling
// must be handled before clamping, not mixed with logical window dimensions.
pub fn panel_bounds(
    origin: (i32, i32),
    area: (u32, u32),
    cursor: (f64, f64),
    scale: f64,
    preferred: LogicalSize<f64>,
) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let margin = (8.0 * scale).round() as i64;
    let width = (preferred.width.clamp(QUICK_MIN.width, QUICK_MAX.width) * scale)
        .round()
        .max(1.0) as i64;
    let height = (preferred.height.clamp(QUICK_MIN.height, QUICK_MAX.height) * scale)
        .round()
        .max(1.0) as i64;
    let available_width = i64::from(area.0).max(1);
    let available_height = i64::from(area.1).max(1);
    let inset_x = margin.min((available_width - 1) / 2);
    let inset_y = margin.min((available_height - 1) / 2);
    let width = width.min(available_width - inset_x * 2);
    let height = height.min(available_height - inset_y * 2);
    let left = i64::from(origin.0) + inset_x;
    let top = i64::from(origin.1) + inset_y;
    let right = i64::from(origin.0) + available_width - inset_x - width;
    let bottom = i64::from(origin.1) + available_height - inset_y - height;
    let x = (cursor.0.round() as i64 + margin).clamp(left, right);
    let y = (cursor.1.round() as i64 + margin).clamp(top, bottom);
    (
        PhysicalPosition::new(x as i32, y as i32),
        PhysicalSize::new(width as u32, height as u32),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_panel_fits_bottom_right_without_taskbar_overlap() {
        let (position, size) =
            panel_bounds((0, 0), (1920, 1040), (1918.0, 1038.0), 1.0, QUICK_DEFAULT);
        assert_eq!(size, PhysicalSize::new(380, 520));
        assert_eq!(position, PhysicalPosition::new(1532, 512));
    }

    #[test]
    fn negative_monitor_origin_and_high_dpi_stay_in_work_area() {
        let (position, size) = panel_bounds(
            (-2560, -200),
            (2560, 1400),
            (-5.0, 1198.0),
            1.5,
            QUICK_DEFAULT,
        );
        assert_eq!(size, PhysicalSize::new(570, 780));
        assert!(position.x >= -2548 && position.x + size.width as i32 <= -12);
        assert!(position.y >= -188 && position.y + size.height as i32 <= 1188);
    }

    #[test]
    fn tiny_work_area_and_invalid_scale_do_not_panic_or_escape() {
        for scale in [0.0, f64::NAN, 3.0] {
            let (position, size) = panel_bounds(
                (-10, 20),
                (100, 80),
                (-9000.0, 9000.0),
                scale,
                QUICK_DEFAULT,
            );
            assert!(position.x >= -10 && position.x + size.width as i32 <= 90);
            assert!(position.y >= 20 && position.y + size.height as i32 <= 100);
        }
    }

    #[test]
    fn resized_panel_keeps_logical_size_across_dpi_and_fits_work_area() {
        let preferred = LogicalSize::new(460.0, 700.0);
        for scale in [1.0, 1.5, 2.0] {
            let (position, size) =
                panel_bounds((-2560, 0), (2560, 1440), (-2.0, 1438.0), scale, preferred);
            assert_eq!(size, preferred.to_physical::<u32>(scale));
            assert!(position.x >= -2560 && position.x + size.width as i32 <= 0);
            assert!(position.y >= 0 && position.y + size.height as i32 <= 1440);
        }
    }

    #[test]
    fn resizing_is_bounded_but_small_work_areas_take_priority() {
        for (preferred, expected) in [
            (LogicalSize::new(1.0, 1.0), QUICK_MIN),
            (LogicalSize::new(2000.0, 2000.0), QUICK_MAX),
        ] {
            let (_, size) = panel_bounds((0, 0), (1920, 1040), (0.0, 0.0), 1.0, preferred);
            assert_eq!(size, expected.to_physical::<u32>(1.0));
        }
        let (_, size) = panel_bounds((0, 0), (300, 350), (0.0, 0.0), 1.0, QUICK_MAX);
        assert_eq!(size, PhysicalSize::new(284, 334));
    }

    #[test]
    fn presentation_ipc_is_explicit_and_rejects_unknown_values() {
        assert_eq!(
            serde_json::to_string(&WindowPresentation::Quick).unwrap(),
            "\"quick\""
        );
        assert_eq!(
            serde_json::from_str::<WindowPresentation>("\"manager\"").unwrap(),
            WindowPresentation::Manager
        );
        assert!(serde_json::from_str::<WindowPresentation>("\"other\"").is_err());
    }
}
