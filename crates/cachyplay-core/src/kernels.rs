// SPDX-License-Identifier: GPL-3.0-or-later
//! Other kernels installed beside the one running, each with the NVIDIA module it needs. Booting
//! one of them is the cheapest test of whether a kernel or its NVIDIA module update caused GPU
//! crashes: nothing has to be downgraded. Read from files only.

use crate::pccheck::Root;
use std::fs;

/// A kernel package installed besides the running one ("linux-cachyos-lts"), with its version.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize)]
pub struct OtherKernel {
    pub package: String,
    /// "6.18.66-2-cachyos-lts" (the folder under /usr/lib/modules).
    pub release: String,
}

/// Whether a kernel package has an NVIDIA module to go with it: a prebuilt one ("<kernel>-nvidia",
/// "<kernel>-nvidia-open"), or nvidia-dkms / nvidia-open-dkms that builds one for every kernel.
fn has_nvidia_module(root: &Root, package: &str) -> bool {
    let installed: Vec<String> = fs::read_dir(root.p("/var/lib/pacman/local"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let has = |name: &str| {
        installed.iter().any(|d| {
            d.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
        })
    };
    has(&format!("{package}-nvidia-open"))
        || has(&format!("{package}-nvidia"))
        || has("nvidia-open-dkms")
        || has("nvidia-dkms")
}

/// Kernels installed besides the running one. For an NVIDIA card (`nvidia`), only those with an
/// NVIDIA module, since booting one without it gives no graphics driver at all.
pub fn others(root: &Root, nvidia: bool) -> Vec<OtherKernel> {
    let running = fs::read_to_string(root.p("/proc/sys/kernel/osrelease"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let mut out: Vec<OtherKernel> = fs::read_dir(root.p("/usr/lib/modules"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let release = e.file_name().to_string_lossy().into_owned();
            let package = fs::read_to_string(e.path().join("pkgbase")).ok()?;
            Some(OtherKernel {
                package: package.trim().to_string(),
                release,
            })
        })
        .filter(|k| k.release != running && !k.package.is_empty())
        .filter(|k| !nvidia || has_nvidia_module(root, &k.package))
        .collect();
    // The running kernel's own package can have an older folder left over: that isn't another
    // kernel to boot.
    let running_pkg = fs::read_to_string(root.p(&format!("/usr/lib/modules/{running}/pkgbase")))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    out.retain(|k| k.package != running_pkg);
    out.sort_by(|a, b| a.package.cmp(&b.package));
    out.dedup_by(|a, b| a.package == b.package);
    out
}

/// The running kernel's package ("linux-cachyos"), from /usr/lib/modules/<release>/pkgbase.
pub fn running_package(root: &Root) -> Option<String> {
    let running = fs::read_to_string(root.p("/proc/sys/kernel/osrelease")).ok()?;
    let p =
        fs::read_to_string(root.p(&format!("/usr/lib/modules/{}/pkgbase", running.trim()))).ok()?;
    Some(p.trim().to_string()).filter(|p| !p.is_empty())
}

/// Whether a package update matters on this PC: not another vendor's graphics driver (Mesa and
/// Radeon on an NVIDIA PC, NVIDIA on an AMD one), and not a kernel that isn't the one running.
pub fn relevant(package: &str, nvidia: Option<bool>, running: Option<&str>) -> bool {
    let p = package.strip_prefix("lib32-").unwrap_or(package);
    if p.starts_with("linux") {
        return match running {
            // "linux-cachyos" and "linux-cachyos-nvidia-open", not "linux-cachyos-lts…".
            Some(k) => {
                p == k
                    || p.strip_prefix(k)
                        .is_some_and(|rest| rest.starts_with("-nvidia"))
            }
            None => true,
        };
    }
    let other_vendor = match nvidia {
        Some(true) => {
            p.starts_with("mesa")
                || p.starts_with("vulkan-radeon")
                || p.starts_with("vulkan-intel")
                || p.starts_with("vulkan-mesa")
        }
        Some(false) => p.starts_with("nvidia") || p.starts_with("opencl-nvidia"),
        None => false,
    };
    !other_vendor
}

/// Which graphics driver is loaded: Some(true) NVIDIA, Some(false) AMD or Intel only, None when
/// it can't be told (then nothing is left out).
pub fn nvidia_loaded(root: &Root) -> Option<bool> {
    if root.p("/sys/module/nvidia").exists() {
        Some(true)
    } else if root.p("/sys/module/amdgpu").exists()
        || root.p("/sys/module/i915").exists()
        || root.p("/sys/module/xe").exists()
    {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_this_pcs_driver_and_running_kernel_matter() {
        let k = Some("linux-cachyos");
        assert!(relevant("linux-cachyos", Some(true), k));
        assert!(relevant("linux-cachyos-nvidia-open", Some(true), k));
        assert!(!relevant("linux-cachyos-lts", Some(true), k));
        assert!(!relevant("linux-cachyos-lts-nvidia-open", Some(true), k));
        assert!(relevant("nvidia-utils", Some(true), k));
        assert!(!relevant("lib32-mesa", Some(true), k));
        assert!(!relevant("vulkan-radeon", Some(true), k));
        assert!(!relevant("vulkan-mesa-implicit-layers", Some(true), k));
        assert!(relevant("mesa", Some(false), k));
        assert!(!relevant("nvidia-utils", Some(false), k));
        // Can't tell the card: nothing left out but other kernels.
        assert!(relevant("lib32-mesa", None, k));
    }

    use super::*;

    fn w(root: &std::path::Path, p: &str, s: &str) {
        let f = root.join(p.trim_start_matches('/'));
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, s).unwrap();
    }

    #[test]
    fn finds_the_lts_kernel_with_its_nvidia_module() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        w(r, "/proc/sys/kernel/osrelease", "7.3.7-2-cachyos\n");
        w(
            r,
            "/usr/lib/modules/7.3.7-2-cachyos/pkgbase",
            "linux-cachyos\n",
        );
        w(
            r,
            "/usr/lib/modules/6.18.66-2-cachyos-lts/pkgbase",
            "linux-cachyos-lts\n",
        );
        let root = Root(r.to_path_buf());
        // No NVIDIA module for it: not offered on an NVIDIA PC.
        assert!(others(&root, true).is_empty());
        assert_eq!(others(&root, false).len(), 1);
        fs::create_dir_all(r.join("var/lib/pacman/local/linux-cachyos-lts-nvidia-open-6.18.66-2"))
            .unwrap();
        let got = others(&root, true);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].package, "linux-cachyos-lts");
        assert_eq!(got[0].release, "6.18.66-2-cachyos-lts");
    }
}
