// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's icon (window, taskbar, program file) is branding/scuba-private.ico, copied to
// icons/icon.ico where Tauri looks for it.

fn main() {
    let logo = std::path::Path::new("..").join("branding").join("scuba-private.ico");
    let icon = std::path::Path::new("icons").join("icon.ico");
    let bytes = std::fs::read(&logo).expect("launcher/branding/scuba-private.ico");
    assert!(bytes.starts_with(&[0, 0, 1, 0]), "scuba-private.ico is not an .ico file");
    if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::create_dir_all("icons").expect("icons folder");
        std::fs::write(&icon, &bytes).expect("write the icon");
    }
    println!("cargo:rerun-if-changed=../branding/scuba-private.ico");
    println!("cargo:rerun-if-changed=../ui");
    // Where updates come from, "owner/name" on GitHub; with an empty file there are none.
    println!("cargo:rerun-if-changed=update-repo.txt");
    println!("cargo:rerun-if-changed=update-keys.txt");
    let repo = std::fs::read_to_string("update-repo.txt").expect("update-repo.txt");
    let repo = repo.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("none/none");
    let part = |p: &str| !p.is_empty() && !p.starts_with('.') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    assert!(repo.split_once('/').is_some_and(|(owner, name)| part(owner) && part(name)), "update-repo.txt: owner/name");
    println!("cargo:rustc-env=SCUBA_REPO={repo}");
    // The program's Windows manifest: Tauri's (Common Controls 6) plus asInvoker, Windows 10/11 and the
    // DPI mode tao asks for when it starts (windows-app-manifest.xml).
    println!("cargo:rerun-if-changed=windows-app-manifest.xml");
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows-app-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri-build");
}
