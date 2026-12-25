//! Product name and the version string shown in the app.
//!
//! The storage directory, crate names, file formats and executable name keep
//! their historical identifiers so existing data and launchers continue to work.

/// The product name shown on every user-facing surface.
pub const NAME: &str = "Sketchy";

/// The full package version (`0.5.3`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Short display version: `0.5` for a clean `0.5.0`, otherwise the full version
/// (a nonzero patch and any prerelease or build suffix stay visible).
pub fn short_version() -> String {
    short_version_of(VERSION)
}

pub fn short_version_of(version: &str) -> String {
    let (core, suffix) = match version.find(['-', '+']) {
        Some(index) => (&version[..index], &version[index..]),
        None => (version, ""),
    };
    let mut parts = core.split('.');
    let major = parts.next().unwrap_or(core);
    let minor = parts.next();
    let patch = parts.next();
    match (minor, patch) {
        (Some(minor), Some("0")) => format!("{major}.{minor}{suffix}"),
        _ => version.to_owned(),
    }
}

/// The name and short version shown on the start screen, dock and About dialog.
pub fn display_name() -> String {
    format!("{NAME} {}", short_version())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_version_hides_only_a_zero_patch_on_a_release() {
        assert_eq!(short_version_of("0.5.0"), "0.5");
        assert_eq!(short_version_of("0.5.1"), "0.5.1");
        assert_eq!(short_version_of("0.5.0-beta.1"), "0.5-beta.1");
        assert_eq!(short_version_of("0.5.2-beta.1"), "0.5.2-beta.1");
        assert_eq!(short_version_of("1.0.0+abc"), "1.0+abc");
    }

    #[test]
    fn display_name_is_product_plus_short_version() {
        assert_eq!(
            display_name(),
            format!("Sketchy {}", short_version_of(VERSION))
        );
        assert_eq!(NAME, "Sketchy");
        assert_eq!(VERSION, "0.5.3");
    }
}
