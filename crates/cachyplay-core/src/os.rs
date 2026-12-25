// SPDX-License-Identifier: GPL-3.0-or-later
//! CachyPlay is made for CachyOS, and runs only there: `ID=cachyos` in `/etc/os-release`. Other
//! systems (plain Arch, EndeavourOS, Manjaro, any other Linux) get a message instead, except that a
//! game whose launch options still go through CachyPlay always starts, untouched.

use std::path::{Path, PathBuf};

/// For the checks only (they run on Ubuntu and Arch): the os-release file to read instead of the
/// system's. Set by `scripts/check.sh` and the end-to-end tests to a file saying `ID=cachyos`.
pub const TEST_OS_RELEASE: &str = "CACHYPLAY_TEST_OS_RELEASE";

/// What /etc/os-release says about this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    /// `ID=cachyos`.
    pub cachyos: bool,
    /// `PRETTY_NAME` (or `NAME`, or `ID`): "CachyOS", "Arch Linux", "Ubuntu 24.04.5 LTS"…
    pub name: String,
}

/// This system, from its os-release file. A system without one is not CachyOS.
pub fn system() -> System {
    // Core's own unit tests call the launch helper directly, on whatever system runs them: there,
    // CachyOS unless a test points elsewhere. Not in any program CachyPlay ships.
    #[cfg(test)]
    if std::env::var_os(TEST_OS_RELEASE).is_none() {
        return parse("PRETTY_NAME=\"CachyOS\"\nID=cachyos\n");
    }
    let file = std::env::var_os(TEST_OS_RELEASE)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/etc/os-release"));
    read(&file)
        .or_else(|| {
            std::env::var_os(TEST_OS_RELEASE)
                .is_none()
                .then(|| read(Path::new("/usr/lib/os-release")))
                .flatten()
        })
        .unwrap_or(System {
            cachyos: false,
            name: "an unknown system".into(),
        })
}

/// Whether this is CachyOS.
pub fn is_cachyos() -> bool {
    system().cachyos
}

fn read(file: &Path) -> Option<System> {
    std::fs::read_to_string(file).ok().map(|t| parse(&t))
}

/// Read an os-release file's text.
pub fn parse(text: &str) -> System {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let v = l.trim().strip_prefix(key)?.strip_prefix('=')?;
            Some(v.trim().trim_matches('"').trim_matches('\'').to_string())
        })
    };
    let id = value("ID").unwrap_or_default();
    let name = value("PRETTY_NAME")
        .or_else(|| value("NAME"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            if id.is_empty() {
                "an unknown system".into()
            } else {
                id.clone()
            }
        });
    System {
        cachyos: id == "cachyos",
        name,
    }
}

/// What CachyPlay says on another system.
pub fn not_cachyos_message(s: &System) -> String {
    format!(
        "CachyPlay is made for CachyOS, and this is {}. It doesn't run here, and changes nothing. \
         Games set to start through CachyPlay still start, without its fixes.",
        s.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cachyos_counts() {
        let cachy =
            parse("NAME=\"CachyOS Linux\"\nPRETTY_NAME=\"CachyOS\"\nID=cachyos\nID_LIKE=arch\n");
        assert!(cachy.cachyos);
        assert_eq!(cachy.name, "CachyOS");
        // Arch-based, but not CachyOS.
        for (text, name) in [
            ("NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n", "Arch Linux"),
            ("NAME=\"EndeavourOS\"\nPRETTY_NAME=\"EndeavourOS\"\nID=\"endeavouros\"\nID_LIKE=\"arch\"\n", "EndeavourOS"),
            ("NAME=\"Manjaro Linux\"\nID=manjaro\nID_LIKE=arch\n", "Manjaro Linux"),
            ("PRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\nID=ubuntu\nID_LIKE=debian\n", "Ubuntu 24.04.5 LTS"),
            // ID_LIKE naming CachyOS isn't CachyOS either.
            ("ID=somethingelse\nID_LIKE=\"cachyos arch\"\n", "somethingelse"),
        ] {
            let s = parse(text);
            assert!(!s.cachyos, "{text}");
            assert_eq!(s.name, name);
        }
        assert_eq!(parse("").name, "an unknown system");
    }

    #[test]
    fn the_message_names_the_system() {
        let m = not_cachyos_message(&parse("PRETTY_NAME=\"Arch Linux\"\nID=arch\n"));
        assert!(
            m.starts_with("CachyPlay is made for CachyOS, and this is Arch Linux."),
            "{m}"
        );
    }
}
