use crate::theme::{field_label, ghost_button, BORDER};
use eframe::egui;
use shiny_counter::i18n::{Lang, Strings};
use shiny_counter::storage::replace_file;
use shiny_counter::types::Color;
use std::time::{SystemTime, UNIX_EPOCH};
use time::{OffsetDateTime, UtcOffset};

pub(super) fn color_swatch(ui: &mut egui::Ui, c: Color, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 5.0, egui::Color32::from_rgb(c.r, c.g, c.b));
    ui.painter().rect_stroke(
        rect,
        5.0,
        egui::Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn short_str(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}...")
    }
}

pub(super) fn epoch_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(super) fn format_local_now(lang: Lang) -> String {
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    format_datetime(now, lang)
}

pub(super) fn format_datetime(dt: OffsetDateTime, lang: Lang) -> String {
    let y = dt.year();
    let m = u8::from(dt.month());
    let d = dt.day();
    let hh = dt.hour();
    let mm = dt.minute();
    let ss = dt.second();
    match lang {
        Lang::Fr => format!("{d:02}/{m:02}/{y} {hh:02}:{mm:02}:{ss:02}"),
        Lang::En => {
            let ampm = if hh < 12 { "AM" } else { "PM" };
            let h12 = match hh % 12 {
                0 => 12,
                h => h,
            };
            format!("{}/{}/{y} {:02}:{:02}:{:02} {}", m, d, h12, mm, ss, ampm)
        }
    }
}

/// Local date and time, like the encounter timestamps shown next to it.
pub(super) fn datetime_from_epoch(epoch_secs: i64) -> OffsetDateTime {
    let utc = OffsetDateTime::from_unix_timestamp(epoch_secs).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    UtcOffset::local_offset_at(utc).map_or(utc, |offset| utc.to_offset(offset))
}

/// Write `text` to a sibling temporary file, then swap it in, so a program
/// reading the file (OBS, a script) never sees a half-written value.
pub(super) fn write_text_file(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(path.file_name().unwrap_or_default());
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = std::fs::write(&tmp, text).and_then(|()| replace_file(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

pub(super) fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(super) fn format_delta(seconds: i64) -> String {
    if seconds < 0 {
        return "0s".into();
    }
    let s = seconds as u64;
    if s < 60 {
        return format!("{s}s");
    }
    let m = s / 60;
    let rem = s % 60;
    if m < 60 {
        return format!("{m}m {rem:02}s");
    }
    let h = m / 60;
    let mm = m % 60;
    format!("{h}h {mm:02}m {rem:02}s")
}

/// Previous/next controls, hidden for a single page. Returns the new page.
pub(super) fn pager(ui: &mut egui::Ui, s: &Strings, page: usize, pages: usize) -> usize {
    if pages < 2 {
        return page;
    }
    let mut target = page;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(page > 0, |ui| {
            if ghost_button(ui, s.page_prev).clicked() {
                target = page - 1;
            }
        });
        field_label(ui, &format!("{} {} / {pages}", s.page, page + 1));
        ui.add_enabled_ui(page + 1 < pages, |ui| {
            if ghost_button(ui, s.page_next).clicked() {
                target = page + 1;
            }
        });
    });
    target
}

/// Last resort for problems the main window cannot show: another instance is
/// running, or the final save failed.
pub(crate) fn show_error_dialog(message: &str) {
    eprintln!("{message}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Shiny Counter")
        .set_description(message)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_times_use_the_same_time_zone_as_encounters() {
        let now = OffsetDateTime::now_local().unwrap();
        let shown = datetime_from_epoch(now.unix_timestamp());
        assert_eq!(
            format_datetime(shown, Lang::Fr),
            format_datetime(now, Lang::Fr)
        );
    }
}
