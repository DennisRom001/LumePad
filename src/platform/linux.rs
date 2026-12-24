use std::path::Path;

pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub const EMOJI_FONT: &str = "Noto Color Emoji";

pub fn allow_focus() {}
