use crate::types::{CaptureSource, Color};
use anyhow::{anyhow, Result};
use image::RgbaImage;
use xcap::{Monitor, Window};

/// A monitor or window offered in the source list. The UI builds its label.
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub source: CaptureSource,
    /// Pixel size reported by the OS; zero for windows.
    pub size: (u32, u32),
}

pub fn list_sources() -> Vec<SourceInfo> {
    let monitors = Monitor::all().unwrap_or_default();
    let windows = Window::all().unwrap_or_default();
    let monitors = monitors.iter().enumerate().map(|(index, m)| SourceInfo {
        source: CaptureSource::Monitor {
            index,
            name: m.name().unwrap_or_default(),
        },
        size: (m.width().unwrap_or(0), m.height().unwrap_or(0)),
    });
    let windows = windows.iter().filter_map(|w| {
        let title = w.title().unwrap_or_default();
        if title.trim().is_empty() || w.is_minimized().unwrap_or(false) {
            return None;
        }
        Some(SourceInfo {
            source: CaptureSource::Window {
                id: w.id().ok()?,
                title,
                app: w.app_name().unwrap_or_default(),
            },
            size: (0, 0),
        })
    });
    monitors.chain(windows).collect()
}

/// Full-screen capture — used only for the picker UI (one-shot, not hot path).
pub fn capture(source: &CaptureSource) -> Result<RgbaImage> {
    match source {
        CaptureSource::Monitor { index, name } => Ok(find_monitor(*index, name)?.capture_image()?),
        CaptureSource::Window { id, title, app } => capture_window(*id, title, app),
    }
}

/// Find the configured monitor. Falling back to another one would silently
/// watch the wrong picture, so a missing monitor is an error.
fn find_monitor(index: usize, name: &str) -> Result<Monitor> {
    let mut monitors = Monitor::all()?;
    let names: Vec<String> = monitors
        .iter()
        .map(|m| m.name().unwrap_or_default())
        .collect();
    let position = monitor_position(&names, index, name)
        .ok_or_else(|| anyhow!("monitor {index} ({name}) not available"))?;
    Ok(monitors.swap_remove(position))
}

fn monitor_position(names: &[String], index: usize, name: &str) -> Option<usize> {
    if name.is_empty() || names.get(index).is_some_and(|n| n == name) {
        return (index < names.len()).then_some(index);
    }
    // The order changed: accept the saved monitor only if it is unambiguous.
    let mut matches = (0..names.len()).filter(|&i| names[i] == name);
    let found = matches.next()?;
    matches.next().is_none().then_some(found)
}

fn capture_window(id: u32, title_hint: &str, app_hint: &str) -> Result<RgbaImage> {
    let windows = Window::all()?;
    let resolved = windows
        .iter()
        .find(|w| {
            w.id().ok() == Some(id)
                && (field_matches(w.app_name(), app_hint) || field_matches(w.title(), title_hint))
        })
        .or_else(|| {
            windows.iter().find(|w| {
                w.title().as_deref().ok() == Some(title_hint)
                    && w.app_name().as_deref().ok() == Some(app_hint)
            })
        })
        .or_else(|| {
            windows
                .iter()
                .find(|w| w.title().as_deref().ok() == Some(title_hint))
        })
        .ok_or_else(|| anyhow!("window not found (id {id}, title \"{title_hint}\")"))?;
    Ok(resolved.capture_image()?)
}

/// A frame cropped around every configured picker. Coordinates passed to
/// `color_at` remain relative to the original source, so callers do not need
/// to know whether the monitor capture was cropped.
pub(crate) struct SamplingFrame {
    image: RgbaImage,
    origin_x: i32,
    origin_y: i32,
}

impl SamplingFrame {
    pub(crate) fn color_at(&self, x: i32, y: i32) -> Option<Color> {
        sample_color(
            &self.image,
            x.checked_sub(self.origin_x)?,
            y.checked_sub(self.origin_y)?,
        )
    }
}

/// Capture what the pickers need: on a monitor, the smallest rectangle that
/// contains them when the platform allows it, otherwise the complete frame.
pub(crate) fn capture_for_sampling<I>(source: &CaptureSource, points: I) -> Result<SamplingFrame>
where
    I: IntoIterator<Item = (i32, i32)>,
{
    let image = match source {
        CaptureSource::Monitor { index, name } => {
            let monitor = find_monitor(*index, name)?;
            if let Some(frame) = capture_cropped(&monitor, points)? {
                return Ok(frame);
            }
            monitor.capture_image()?
        }
        CaptureSource::Window { id, title, app } => capture_window(*id, title, app)?,
    };
    Ok(SamplingFrame {
        image,
        origin_x: 0,
        origin_y: 0,
    })
}

/// `None` when a partial capture would not share the pixel coordinates of the
/// full screenshot the pickers were placed on.
fn capture_cropped<I>(monitor: &Monitor, points: I) -> Result<Option<SamplingFrame>>
where
    I: IntoIterator<Item = (i32, i32)>,
{
    let Some(scale) = region_scale(monitor)? else {
        return Ok(None);
    };
    let size = (monitor.width()?, monitor.height()?);
    crop_with(points, size, scale, |x, y, w, h| {
        Ok(monitor.capture_region(x, y, w, h)?)
    })
}

/// `None` when the announced size or scale does not match the pickers or the
/// image received: only the full screenshot can then tell where they are.
fn crop_with<I>(
    points: I,
    (width, height): (u32, u32),
    scale: u32,
    capture_region: impl FnOnce(u32, u32, u32, u32) -> Result<RgbaImage>,
) -> Result<Option<SamplingFrame>>
where
    I: IntoIterator<Item = (i32, i32)>,
{
    let Some((x, y, w, h)) = sampling_bounds(points, width, height, scale) else {
        return Ok(None);
    };
    let image = capture_region(x, y, w, h)?;
    if image.dimensions() != (w * scale, h * scale) {
        return Ok(None);
    }
    Ok(Some(SamplingFrame {
        image,
        origin_x: (x * scale) as i32,
        origin_y: (y * scale) as i32,
    }))
}

/// Screenshot pixels per region unit, or `None` when regions are unusable.
#[cfg(target_os = "windows")]
fn region_scale(_monitor: &Monitor) -> Result<Option<u32>> {
    Ok(Some(1))
}

/// macOS regions are in points while screenshots are in Retina pixels.
#[cfg(target_os = "macos")]
fn region_scale(monitor: &Monitor) -> Result<Option<u32>> {
    let scale = monitor.scale_factor()?;
    Ok((scale >= 1.0 && scale.fract() == 0.0).then_some(scale as u32))
}

/// On Linux, `xcap` divides the monitor size by the scale factor but not the
/// region, and its Wayland region ignores which monitor was asked for.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn region_scale(monitor: &Monitor) -> Result<Option<u32>> {
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var_os("XDG_SESSION_TYPE").is_some_and(|kind| kind == "wayland");
    Ok((!is_wayland && monitor.scale_factor()? == 1.0).then_some(1))
}

/// Smallest region containing the valid points, in region units. `points` are
/// screenshot pixels; `width` and `height` are the monitor size in region units.
fn sampling_bounds<I>(
    points: I,
    width: u32,
    height: u32,
    scale: u32,
) -> Option<(u32, u32, u32, u32)>
where
    I: IntoIterator<Item = (i32, i32)>,
{
    let (min_x, min_y, max_x, max_y) = points
        .into_iter()
        .filter_map(|(x, y)| {
            Some((
                u32::try_from(x).ok()? / scale,
                u32::try_from(y).ok()? / scale,
            ))
        })
        .filter(|&(x, y)| x < width && y < height)
        .map(|(x, y)| (x, y, x, y))
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
    Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

fn field_matches<E>(value: Result<String, E>, hint: &str) -> bool {
    !hint.trim().is_empty() && value.as_deref().ok() == Some(hint)
}

pub fn sample_color(img: &RgbaImage, x: i32, y: i32) -> Option<Color> {
    if x < 0 || y < 0 {
        return None;
    }
    let (x, y) = (x as u32, y as u32);
    if x >= img.width() || y >= img.height() {
        return None;
    }
    let p = img.get_pixel(x, y);
    Some(Color {
        r: p.0[0],
        g: p.0[1],
        b: p.0[2],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn sample_in_bounds_returns_color() {
        let mut img = RgbaImage::new(10, 10);
        img.put_pixel(3, 4, Rgba([12, 34, 56, 255]));
        assert_eq!(sample_color(&img, 3, 4), Some(Color::new(12, 34, 56)));
    }

    #[test]
    fn sample_out_of_bounds_returns_none() {
        let img = RgbaImage::new(10, 10);
        assert_eq!(sample_color(&img, -1, 0), None);
        assert_eq!(sample_color(&img, 0, -1), None);
        assert_eq!(sample_color(&img, 10, 5), None);
        assert_eq!(sample_color(&img, 5, 10), None);
    }

    #[test]
    fn sampling_bounds_crop_to_valid_picker_coordinates() {
        assert_eq!(
            sampling_bounds([(-1, 0), (7, 8), (2, 3), (20, 2)], 10, 10, 1),
            Some((2, 3, 6, 6))
        );
        assert_eq!(sampling_bounds([(-1, 0), (10, 2)], 10, 10, 1), None);
    }

    #[test]
    fn sampling_bounds_convert_retina_pixels_to_points() {
        // Pixels (5, 7) and (19, 19) on a 10x10-point display at 2x.
        assert_eq!(
            sampling_bounds([(5, 7), (19, 19)], 10, 10, 2),
            Some((2, 3, 8, 7))
        );
        assert_eq!(sampling_bounds([(20, 0)], 10, 10, 2), None);
    }

    #[test]
    fn pickers_outside_the_announced_size_need_the_full_frame() {
        // Announced as 10x10 at 1x, but the screenshot is really 20x20.
        let frame = crop_with([(15, 15)], (10, 10), 1, |_, _, _, _| {
            panic!("no region can hold these pickers")
        });
        assert!(frame.unwrap().is_none());
    }

    #[test]
    fn a_region_of_unexpected_size_needs_the_full_frame() {
        let doubled = |_, _, w, h| Ok(RgbaImage::new(w * 2, h * 2));
        assert!(crop_with([(5, 5), (15, 15)], (10, 10), 1, doubled)
            .unwrap()
            .is_none());
    }

    #[test]
    fn a_matching_region_is_used_as_is() {
        let exact = |_, _, w, h| Ok(RgbaImage::new(w * 2, h * 2));
        let frame = crop_with([(6, 8)], (10, 10), 2, exact).unwrap().unwrap();
        assert_eq!((frame.origin_x, frame.origin_y), (6, 8));
        assert_eq!(frame.color_at(6, 8), Some(Color::new(0, 0, 0)));
    }

    #[test]
    fn a_missing_monitor_is_never_replaced_by_another() {
        let names = ["A".to_string(), "B".to_string()];
        assert_eq!(monitor_position(&names, 1, "B"), Some(1));
        assert_eq!(monitor_position(&names, 1, ""), Some(1));
        assert_eq!(monitor_position(&names, 2, ""), None);
        assert_eq!(monitor_position(&names, 0, "C"), None);
    }

    #[test]
    fn a_reordered_monitor_is_found_by_name_only_when_unambiguous() {
        let swapped = ["B".to_string(), "A".to_string()];
        assert_eq!(monitor_position(&swapped, 0, "A"), Some(1));
        let twins = ["B".to_string(), "A".to_string(), "A".to_string()];
        assert_eq!(monitor_position(&twins, 0, "A"), None);
        assert_eq!(monitor_position(&twins, 2, "A"), Some(2));
    }

    #[test]
    fn cropped_frame_preserves_source_coordinates() {
        let mut image = RgbaImage::new(2, 2);
        image.put_pixel(1, 1, Rgba([9, 8, 7, 255]));
        let frame = SamplingFrame {
            image,
            origin_x: 5,
            origin_y: 7,
        };

        assert_eq!(frame.color_at(6, 8), Some(Color::new(9, 8, 7)));
        assert_eq!(frame.color_at(4, 8), None);
        assert_eq!(frame.color_at(i32::MIN, i32::MIN), None);
    }
}
