use xcap::Monitor;

use crate::types::{DisplayCapture, DrawcapError};

pub fn capture_display_at(x: i32, y: i32) -> Result<DisplayCapture, DrawcapError> {
    let monitor = Monitor::from_point(x, y)?;
    let raw_scale = monitor.scale_factor().unwrap_or(1.0);
    let scale = if raw_scale.is_finite() && raw_scale > 0.0 {
        raw_scale
    } else {
        1.0
    };
    let origin_x = monitor.x().unwrap_or(0);
    let origin_y = monitor.y().unwrap_or(0);
    let image = monitor.capture_image()?;
    Ok(DisplayCapture {
        image,
        scale,
        x: origin_x,
        y: origin_y,
    })
}
