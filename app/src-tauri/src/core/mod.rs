pub mod hostenv;
pub mod jsonio;
pub mod paths;
pub mod settings;
pub mod userdata;

/// Commands return `Result<T, String>`: Tauri serializes the error as the rejected
/// promise value, which the frontend shows as-is (Polish, user-facing).
pub type CmdResult<T> = Result<T, String>;

/// The system's file manager, as a message says it ("…zmień w Finderze").
pub const FILE_MANAGER_IN: &str = if cfg!(target_os = "macos") {
    "Finderze"
} else if cfg!(windows) {
    "Eksploratorze plików"
} else {
    "menedżerze plików"
};

/// The TeX distribution to install for latexmk on this system.
pub const TEX_DIST: &str = if cfg!(target_os = "macos") {
    "MacTeX"
} else if cfg!(windows) {
    "MiKTeX albo TeX Live"
} else {
    "TeX Live (pakiety texlive i latexmk)"
};

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
