mod en;
mod fr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    #[serde(rename = "fr")]
    Fr,
    #[serde(rename = "en")]
    En,
}

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
        }
    }

    pub fn all() -> &'static [Lang] {
        &[Lang::Fr, Lang::En]
    }
}

pub struct Strings {
    pub app_title: &'static str,
    pub preset: &'static str,
    pub new: &'static str,
    pub duplicate: &'static str,
    pub delete_preset: &'static str,
    pub rename: &'static str,
    pub apply: &'static str,
    pub settings: &'static str,
    pub hide_settings: &'static str,
    pub source: &'static str,
    pub refresh: &'static str,
    pub language: &'static str,
    pub encounters: &'static str,
    pub armed: &'static str,
    pub locked: &'static str,
    pub start_watching: &'static str,
    pub stop_watching: &'static str,
    pub reset: &'static str,
    pub rearm: &'static str,
    pub color_pickers: &'static str,
    pub pick_on_screen: &'static str,
    pub add_slot: &'static str,
    pub remove_slot_tip: &'static str,
    pub interval: &'static str,
    pub tolerance: &'static str,
    pub preset_notes: &'static str,
    pub port: &'static str,
    pub add_as_obs_source: &'static str,
    pub journal: &'static str,
    pub snapshot: &'static str,
    pub clear_log: &'static str,
    pub no_entries: &'static str,
    pub add_note: &'static str,
    pub note_hint: &'static str,
    pub history: &'static str,
    pub no_hits: &'static str,
    pub since_previous: &'static str,
    pub ready: &'static str,
    pub paused: &'static str,
    pub live: &'static str,
    pub cancel: &'static str,
    pub apply_picks: &'static str,
    pub clear_all: &'static str,
    pub pick_on_screen_title: &'static str,
    pub placed: &'static str,
    pub slot_active: &'static str,
    pub slots: &'static str,
    pub empty: &'static str,
    pub manual_rearm: &'static str,
    pub watching_msg: &'static str,
    pub pick_cancelled: &'static str,
    pub capture_error: &'static str,
    pub picker_oob: &'static str,
    pub save_failed: &'static str,
    pub match_count: &'static str,
    pub rearmed: &'static str,
    pub source_monitor: &'static str,
    pub source_window: &'static str,
    pub source_picker: &'static str,
    pub confirm_reset_title: &'static str,
    pub confirm_reset_msg: &'static str,
    pub confirm_delete_preset_title: &'static str,
    pub confirm_delete_preset_msg: &'static str,
    pub confirm_delete_group_title: &'static str,
    pub confirm_delete_group_msg: &'static str,
    pub confirm_clear_history_title: &'static str,
    pub confirm_clear_history_msg: &'static str,
    pub action_reset: &'static str,
    pub action_delete: &'static str,
    pub action_clear: &'static str,
    pub accent_color: &'static str,
    pub use_os_accent: &'static str,
    pub session: &'static str,
    pub sessions: &'static str,
    pub open_session: &'static str,
    pub duration: &'static str,
    pub hit_singular: &'static str,
    pub hit_plural: &'static str,
    pub no_sessions: &'static str,
    pub page: &'static str,
    pub page_prev: &'static str,
    pub page_next: &'static str,
    pub restore_count: &'static str,
    pub delete_entry: &'static str,
    pub confirm_delete_picker_title: &'static str,
    pub confirm_delete_picker_msg: &'static str,
    pub clear_history: &'static str,
    pub time_to: &'static str,
    pub server_label: &'static str,
    pub server_styled: &'static str,
    pub copy: &'static str,
    pub copied: &'static str,
    pub file_output: &'static str,
    pub file_output_enabled: &'static str,
    pub file_output_path: &'static str,
    pub file_output_browse: &'static str,
    pub file_output_clear: &'static str,
    pub info_file_output: &'static str,
    pub info_server_style: &'static str,
    pub file_output_error: &'static str,
    pub update_check: &'static str,
    pub update_checking: &'static str,
    pub update_uptodate: &'static str,
    pub update_available_title: &'static str,
    pub update_available_msg: &'static str,
    pub update_open: &'static str,
    pub update_download: &'static str,
    pub update_downloading: &'static str,
    pub update_downloaded_title: &'static str,
    pub update_downloaded_msg: &'static str,
    pub update_open_file: &'static str,
    pub update_no_asset: &'static str,
    pub update_later: &'static str,
    pub update_auto_download: &'static str,
    pub update_error: &'static str,
    pub info_obs_overlay: &'static str,
    pub info_tolerance: &'static str,
    pub info_interval: &'static str,
    pub info_source: &'static str,
    pub info_accent: &'static str,
    pub info_armed: &'static str,
    pub info_session: &'static str,
    pub info_pick: &'static str,
    pub info_auto_update: &'static str,
    pub picks_applied: &'static str,
    pub show: &'static str,
    pub to_place: &'static str,
    pub copy_suffix: &'static str,
    pub zone: &'static str,
    pub delete_zone: &'static str,
    pub add_zone: &'static str,
    pub remove_last_slot: &'static str,
    pub expand_session: &'static str,
    pub collapse_session: &'static str,
    pub confirm_clear_log_title: &'static str,
    pub confirm_clear_log_msg: &'static str,
    pub server_enabled: &'static str,
    pub server_retry: &'static str,
    pub target_color: &'static str,
    pub hex_code: &'static str,
    pub text_file: &'static str,
    pub snapshot_note: &'static str,
    pub restore_note: &'static str,
    pub count_restored: &'static str,
    pub place_pickers_first: &'static str,
    pub capture_interrupted: &'static str,
    pub capture_resumed: &'static str,
    pub already_running: &'static str,
    pub config_restored: &'static str,
    pub config_missing: &'static str,
    pub config_reset: &'static str,
    pub saving_disabled: &'static str,
    pub open_failed: &'static str,
}

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Fr => &fr::FR,
        Lang::En => &en::EN,
    }
}

/// Returns the singular form when `n` should be considered singular for the
/// given language, otherwise the plural form. French follows the rule
/// `n <= 1 => singular`, English follows `n == 1 => singular`.
pub fn pluralize<'a>(lang: Lang, n: usize, singular: &'a str, plural: &'a str) -> &'a str {
    match lang {
        Lang::Fr => {
            if n <= 1 {
                singular
            } else {
                plural
            }
        }
        Lang::En => {
            if n == 1 {
                singular
            } else {
                plural
            }
        }
    }
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_with_or_without_hash() {
        assert_eq!(parse_hex("#FFA500"), Some((255, 165, 0)));
        assert_eq!(parse_hex("ffa500"), Some((255, 165, 0)));
        assert_eq!(parse_hex("  #123456 "), Some((0x12, 0x34, 0x56)));
    }

    #[test]
    fn rejects_invalid_hex() {
        assert_eq!(parse_hex("zzz"), None);
        assert_eq!(parse_hex("#1234"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("+1+2+3"), None);
        // Six bytes, with a character boundary inside a colour pair.
        assert_eq!(parse_hex("aé123"), None);
    }
}
