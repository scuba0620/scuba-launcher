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
    // The program's Windows manifest: Tauri's (Common Controls 6) plus asInvoker, Windows 10/11 and the
    // DPI mode tao asks for when it starts (windows-app-manifest.xml).
    println!("cargo:rerun-if-changed=windows-app-manifest.xml");
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows-app-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri-build");
}
