// Theme and settings of Baladeur: the shared reader of the fili-ui kit (fili_ui::theme), the same for every Filigrane
// application. Layers: ~/.config/filigrane/fili-music.toml > ~/.config/filigrane/theme.toml > the named theme in use
// ([theme] base) > the kit's themes/filigrane.toml (embedded). Plain settings ([behavior], [debug]...) live in fili-music.toml.
use fili_ui::theme as kit;
use std::path::PathBuf;

pub const APP: &str = "fili-music";

pub fn path() -> PathBuf {
    kit::app_path(APP)
}

// A plain setting of fili-music.toml: `[section] key = value` (no theme layers); None when the file or the key is absent
pub fn setting(section: &str, key: &str) -> Option<String> {
    kit::setting(APP, section, key)
}

// `[window] header|footer` of fili-music.toml, then of theme.toml; the flags --no-header / --header win over both
pub fn window_part(key: &str, args: &[String]) -> bool {
    kit::window_part(APP, key, args)
}

pub fn theme_json() -> String {
    kit::theme_json(Some(APP))
}

// Folders to watch to follow the theme live: the settings folder (fili-music.toml, theme.toml, where [theme] base
// changes) and the theme folders that exist (a theme edited in place; the watcher would create a missing one)
pub fn watch_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![kit::config_dir()];
    dirs.extend(kit::theme_dirs().into_iter().take(2).filter(|d| d.is_dir()));
    dirs
}
