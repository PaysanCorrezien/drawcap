use std::time::{Duration, Instant};
use xcap::{image::RgbaImage, Monitor, XCapError, XCapResult};

pub struct RegionCapture {
    pub image: RgbaImage,
    pub monitor_id: u32,
    pub origin: (i32, i32),
    pub scale: f32,
    pub elapsed: Duration,
}

fn axis(center: i32, origin: i32, extent: u32, requested: u32) -> XCapResult<(u32, u32)> {
    let size = requested.min(extent);
    let offset = i64::from(center) - i64::from(origin);
    if size == 0 || !(0..i64::from(extent)).contains(&offset) {
        return Err(XCapError::InvalidCaptureRegion(
            "invalid center or size".into(),
        ));
    }
    Ok((
        (offset as u32).saturating_sub(size / 2).min(extent - size),
        size,
    ))
}

pub fn capture_region_at(x: i32, y: i32, width: u32, height: u32) -> XCapResult<RegionCapture> {
    let started = Instant::now();
    let monitor = Monitor::from_point(x, y)?;
    let scale = monitor.scale_factor()?;
    if !scale.is_finite() || scale <= 0.0 {
        return Err(XCapError::InvalidCaptureRegion(
            "invalid display scale".into(),
        ));
    }
    #[cfg(target_os = "linux")]
    if scale != 1.0
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
    {
        return Err(XCapError::InvalidCaptureRegion(
            "use a compositor-aware capture for scaled X11 or Wayland".into(),
        ));
    }
    let (mx, my) = (monitor.x()?, monitor.y()?);
    let (left, width) = axis(x, mx, monitor.width()?, width)?;
    let (top, height) = axis(y, my, monitor.height()?, height)?;
    let image = monitor.capture_region(left, top, width, height)?;
    Ok(RegionCapture {
        image,
        monitor_id: monitor.id()?,
        origin: (
            mx.saturating_add_unsigned(left),
            my.saturating_add_unsigned(top),
        ),
        scale,
        elapsed: started.elapsed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_context_within_display() {
        assert_eq!(axis(-1, -1920, 1920, 760).unwrap(), (1160, 760));
        assert_eq!(axis(-1920, -1920, 1920, 760).unwrap(), (0, 760));
        assert_eq!(axis(150, 100, 100, 760).unwrap(), (0, 100));
        assert_eq!(axis(200, 100, 300, 41).unwrap(), (80, 41));
        assert!(axis(0, -1920, 1920, 760).is_err());
        assert!(axis(0, 0, 100, 0).is_err());
    }
}
