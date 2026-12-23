//! Experimental DLSS 5 neural rendering over DLSS's upscaled picture, off unless `SUSPECT_DLSS_NR` opts in.
//! A missing `nvngx_dlssnr.dll`, an unsupported GPU or an old driver turns it off for the run with a warning.

mod opennr;
mod scale;

pub use opennr::{FOLDER as OPENNR_FOLDER, session_ended, session_mark};
pub use scale::ask as ask_scale;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use crate::barriers::{
    ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, ACCESS_SHADER_RESOURCE, LAYOUT_COMMON,
    LAYOUT_UNORDERED_ACCESS,
};
use crate::dlss::{Map, Ngx, Params, result_text, succeeded};
use crate::host::HostList;

const FIRST: [u32; 6] = [0; 6];
const DLL_NAME: &str = "nvngx_dlssnr.dll";
const LATEWARP_FEATURE_ID: u32 = 15;

#[derive(Clone, Debug, PartialEq)]
struct Settings {
    intensity: f32,
    structure: f32,
    tone: f32,
    skin: f32,
    model: i32,
    preset: u32,
    auto_mask: bool,
    build: String,
    build_named: bool,
    feature: Option<u32>,
}

fn parse_enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

fn parse_preset(value: Option<&str>) -> u32 {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "a" | "1" => 1,
        "" | "b" | "2" | "default" => 2,
        _ => 2,
    }
}

fn parse_model(value: Option<&str>) -> i32 {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "0" | "a" => 0,
        "1" | "b" => 1,
        "2" | "c" => 2,
        other => other.parse::<i32>().unwrap_or(2).clamp(0, 2),
    }
}

fn parse_auto_mask(value: Option<&str>) -> bool {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => false,
        "1" | "on" | "true" | "yes" | "" => true,
        other => !matches!(other.parse::<i32>(), Ok(0)),
    }
}

#[doc(hidden)]
pub fn resolve_build(value: Option<&str>, arch: crate::mfg::Arch) -> String {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("fp16") => "fp16".to_owned(),
        Some("fp8") => "fp8".to_owned(),
        Some("standard" | "std") => "standard".to_owned(),
        None | Some("" | "auto" | "default") => match arch {
            crate::mfg::Arch::Ada | crate::mfg::Arch::AmpereTuring => "fp16".to_owned(),
            crate::mfg::Arch::Blackwell | crate::mfg::Arch::Other => "standard".to_owned(),
        },
        Some(_) => "standard".to_owned(),
    }
}

fn parse_build(value: Option<&str>) -> String {
    resolve_build(value, crate::mfg::arch())
}

fn build_named(value: Option<&str>) -> bool {
    value
        .map(str::trim)
        .is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("auto") && !v.eq_ignore_ascii_case("default"))
}

fn build_folders(build: &str, named: bool, blackwell: bool) -> Vec<&str> {
    if build == "fp8" {
        vec!["fp8", "standard"]
    } else if named || blackwell {
        vec![build]
    } else if build == "fp16" {
        vec!["fp16", "standard"]
    } else {
        vec![build, "fp16"]
    }
}

fn number<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

fn settings() -> Option<&'static Settings> {
    static S: OnceLock<Option<Settings>> = OnceLock::new();
    S.get_or_init(|| {
        let asked = asked_at_start();
        if !asked && !parse_enabled(std::env::var(READY).ok().as_deref()) {
            return None;
        }
        if asked {
            SWITCH.compare_exchange(0, SWITCHED_ON, Relaxed, Relaxed).ok();
        }
        let preset_raw = std::env::var("SUSPECT_DLSS_NR_PRESET")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| std::env::var("SUSPECT_DLSS_NR_NETWORK").ok());
        let s = Settings {
            intensity: number("SUSPECT_DLSS_NR_INTENSITY", 0.09f32).clamp(0.0, 1.0),
            structure: number("SUSPECT_DLSS_NR_STRUCTURE", 0.26f32).clamp(0.0, 1.0),
            tone: number("SUSPECT_DLSS_NR_TONE", 0.16f32).clamp(0.0, 1.0),
            skin: number("SUSPECT_DLSS_NR_SKIN", 0.18f32).clamp(0.0, 1.0),
            model: parse_model(std::env::var("SUSPECT_DLSS_NR_MODEL").ok().as_deref()),
            preset: parse_preset(preset_raw.as_deref()),
            auto_mask: parse_auto_mask(std::env::var("SUSPECT_DLSS_NR_AUTOMASK").ok().as_deref()),
            build: parse_build(std::env::var("SUSPECT_DLSS_NR_BUILD").ok().as_deref()),
            build_named: build_named(std::env::var("SUSPECT_DLSS_NR_BUILD").ok().as_deref()),
            feature: std::env::var("SUSPECT_DLSS_NR_FEATURE").ok().and_then(|v| v.trim().parse().ok()),
        };
        tracing::info!(
            intensity = s.intensity,
            structure = s.structure,
            tone = s.tone,
            skin = s.skin,
            model = s.model,
            preset = if s.preset == 1 { "A" } else { "B" },
            auto_mask = s.auto_mask,
            build = %s.build,
            on = asked,
            "DLSS 5 neural rendering (experimental): ready; initialized on the first DLSS frame it is switched on for"
        );
        Some(s)
    })
    .as_ref()
}

/// Set at the start where DLSS 5 is off and could run on this PC: the model's folder is given to NGX all the same, so
/// that the menu can switch it on without a restart. Nothing of it is made or run until then.
pub const READY: &str = "SUSPECT_DLSS_NR_READY";

/// Off or on now; 0 until [`settings`] was read.
static SWITCH: AtomicU32 = AtomicU32::new(0);
const SWITCHED_ON: u32 = 1;
const SWITCHED_OFF: u32 = 2;
/// The model has not seen the last frames: its history is not of this picture.
static STALE: AtomicBool = AtomicBool::new(false);

fn asked_at_start() -> bool {
    parse_enabled(std::env::var("SUSPECT_DLSS_NR").ok().as_deref())
}

/// Whether DLSS 5 neural rendering is switched on.
#[inline]
pub fn wanted() -> bool {
    settings().is_some() && SWITCH.load(Relaxed) == SWITCHED_ON
}

/// Whether it can be switched on and off in this run.
pub fn switchable() -> bool {
    settings().is_some()
}

/// Switches it on or off from the next frame on. `false` where this run started without it.
pub fn switch(on: bool) -> bool {
    if settings().is_none() {
        return false;
    }
    if SWITCH.swap(if on { SWITCHED_ON } else { SWITCHED_OFF }, Relaxed) == SWITCHED_ON && !on {
        STALE.store(true, Relaxed);
    }
    tracing::info!(on, "DLSS 5 neural rendering: switched");
    true
}

fn find_dll_dir(
    explicit: Option<&Path>,
    dlss_path: Option<&Path>,
    exe_dir: Option<&Path>,
    builds: &[&str],
) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit.filter(|p| !p.as_os_str().is_empty()) {
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(DLL_NAME)) {
            if let Some(parent) = p.parent() {
                dirs.push(parent.to_path_buf());
            }
        } else {
            dirs.push(p.to_path_buf());
        }
    }
    if let Some(dir) = exe_dir {
        for build in builds {
            dirs.push(dir.join("dlssnr").join(build));
        }
        dirs.push(dir.join("dlssnr"));
        dirs.push(dir.join("dlss-nr-compat"));
        if let Some(root) = dir.parent() {
            for build in builds {
                dirs.push(root.join("dlssnr").join(build));
            }
            dirs.push(root.join("dlssnr"));
        }
    }
    if let Some(p) = dlss_path.filter(|p| !p.as_os_str().is_empty()) {
        dirs.push(p.to_path_buf());
    }
    if let Some(dir) = exe_dir {
        dirs.push(dir.join("dlss"));
        dirs.push(dir.to_path_buf());
    }
    dirs.into_iter().find(|dir| dir.join(DLL_NAME).is_file())
}

fn probed_builds(s: &Settings) -> Vec<&str> {
    // Streamline requests the NR model path from inside Host::create.
    // Never re-enter HOST.get_or_init here. DXGI can identify the GPU before publication.
    let blackwell = crate::host::host_if_initialized().is_some_and(crate::host::Host::is_nvidia_blackwell)
        || matches!(crate::mfg::arch(), crate::mfg::Arch::Blackwell);
    build_folders(&s.build, s.build_named, blackwell)
}

fn explicit_dir(path: Option<std::ffi::OsString>, dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    [path, dir].into_iter().flatten().find(|v| !v.is_empty()).map(PathBuf::from)
}

pub(crate) fn ngx_dir() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let s = settings()?;
    // NGX has nothing to look for where openNR runs in its place.
    if opennr::wanted() {
        return None;
    }
    DIR.get_or_init(|| {
        let explicit = explicit_dir(std::env::var_os("SUSPECT_DLSS_NR_PATH"), std::env::var_os("SUSPECT_DLSS_NR_DIR"));
        let dlss_path = std::env::var("SUSPECT_DLSS_PATH").ok().map(PathBuf::from);
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let found = find_dll_dir(explicit.as_deref(), dlss_path.as_deref(), exe_dir.as_deref(), &probed_builds(s));
        if let Some(dir) = &found {
            tracing::info!(dir = %dir.display(), "DLSS 5 neural rendering: model folder");
        }
        found
    })
    .as_ref()
}

fn feature_candidates(found: u32, explicit: Option<u32>, latewarp_available: bool) -> Vec<u32> {
    if found != 0 {
        return vec![found];
    }
    if let Some(f) = explicit {
        return vec![f];
    }
    // NVSDK_NGX_Feature_Reserved18 (18) is DLSS 5 Neural Rendering; probe it first.
    if latewarp_available {
        vec![18, 14, 16, 17]
    } else {
        vec![18, 14, 16, 17, LATEWARP_FEATURE_ID]
    }
}

static LIVE: [AtomicU32; 6] = [const { AtomicU32::new(UNSET) }; 6];
const UNSET: u32 = u32::MAX;

/// Updates a live DLSS 5 parameter (`field`: 0 intensity, 1 structure, 2 tone, 3 characters, 4 look, 5 auto mask).
pub fn ask(field: u8, value: Option<f64>) {
    let Some(slot) = LIVE.get(usize::from(field)) else { return };
    let v = value.map(|v| v as f32).filter(|v| v.is_finite());
    slot.store(v.map_or(UNSET, f32::to_bits), Relaxed);
}

fn live(field: usize, start: f32) -> f32 {
    match LIVE[field].load(Relaxed) {
        UNSET => start,
        bits => f32::from_bits(bits),
    }
}

pub(crate) fn on() -> bool {
    wanted() && GIVEN_UP.get().is_none()
}

static GIVEN_UP: OnceLock<String> = OnceLock::new();

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("DLSS 5 neural rendering: off for this run: {why}");
    }
}

/// How neural rendering stands this moment ([`crate::running`]).
pub(crate) fn standing() -> crate::running::State {
    use crate::running::{State, Work, recent};
    use suspect_core::i18n::own::text;
    if !wanted() {
        return State::Off;
    }
    let why = if GIVEN_UP.get().is_some() {
        "running.why.stopped"
    } else if recent(Work::Rendered) {
        return State::On(text("menu.choice.on").to_owned());
    } else if !matches!(crate::dlss::answering(), crate::dlss::DLSS | crate::dlss::DLSS_RR) {
        "running.why.only_dlss"
    } else {
        "running.why.nr_waiting"
    };
    State::Held(text(why).to_owned())
}

static FEATURE: AtomicU32 = AtomicU32::new(0);
static RUNS: AtomicU64 = AtomicU64::new(0);

struct Feature {
    handle: usize,
    params: usize,
    output: [u32; 2],
    /// What made it in place of NGX, which it is run and released with and which it outlives.
    through: Option<Arc<opennr::Session>>,
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Some(ngx) = crate::dlss::ngx() else { return };
        let _held = crate::dlss::lock();
        // SAFETY: handle and params came from NGX and no in-flight list references them.
        unsafe {
            match &self.through {
                Some(session) => session.release(self.handle as *mut c_void),
                None => {
                    (ngx.release)(self.handle as *mut c_void);
                }
            }
            (ngx.destroy)(self.params as *mut Params);
        }
    }
}

static MADE: Mutex<Option<Arc<Feature>>> = Mutex::new(None);
static COPY: Mutex<Option<ID3D12Resource>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Capabilities {
    available: Option<i32>,
    needs_newer_driver: Option<i32>,
    init_result: Option<i32>,
    latewarp_available: bool,
}

fn query_capabilities(ngx: &Ngx) -> Capabilities {
    let mut caps = std::ptr::null_mut();
    // SAFETY: NGX capability export writes the allocated parameter map pointer.
    if !succeeded(unsafe { (ngx.capability)(&mut caps) }) || caps.is_null() {
        return Capabilities::default();
    }
    let map = Map { params: caps, layout: ngx.layout };
    let info = Capabilities {
        available: map.get_i32(c"DLSSNR.Available"),
        needs_newer_driver: map.get_i32(c"DLSSNR.NeedsUpdatedDriver"),
        init_result: map.get_i32(c"DLSSNR.FeatureInitResult"),
        latewarp_available: map.get_i32(c"Latewarp.Available").is_some_and(|v| v != 0),
    };
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        let init_hex = info.init_result.map(|v| result_text(v as u32));
        tracing::info!(
            available = ?info.available,
            needs_newer_driver = ?info.needs_newer_driver,
            init_result = ?info.init_result,
            init_result_text = ?init_hex,
            model_dir = ?ngx_dir().map(|p| p.display().to_string()),
            latewarp_available = info.latewarp_available,
            "DLSS 5 neural rendering: NGX capability report"
        );
    }
    // SAFETY: capability map owned by caller.
    unsafe { (ngx.destroy)(caps) };
    info
}

fn capability_block_reason(caps: Capabilities, explicit_feature: bool) -> Option<String> {
    if caps.needs_newer_driver.is_some_and(|v| v != 0) {
        return Some("NVIDIA driver update required for DLSS 5 neural rendering".to_owned());
    }
    if caps.available == Some(0) {
        const NGX_FEATURE_NOT_FOUND: i32 = 0xBAD0_0004u32 as i32;
        let detail = caps.init_result.map_or_else(
            || "none".to_owned(),
            |code| format!("{code} / {}", result_text(code as u32)),
        );
        let hint = if caps.init_result == Some(NGX_FEATURE_NOT_FOUND) {
            r" — NGX did not load nvngx_dlssnr.dll (verify a signed NVIDIA Blackwell nvngx_dlssnr.dll is in bin\dlssnr\ or bin\dlssnr\standard\; unsigned community openNR builds are rejected by signed NGX)"
        } else {
            ""
        };
        return Some(format!(
            "NGX reports DLSS 5 neural rendering unavailable on this GPU/driver (init_result={detail}{hint})"
        ));
    }
    if caps.available.is_none() && !explicit_feature {
        return Some(
            "NGX does not report DLSS 5 neural rendering support on this GPU/driver (SUSPECT_DLSS_NR_FEATURE names a feature to try)"
                .to_owned(),
        );
    }
    None
}

fn make(ngx: &Ngx, s: &Settings, list: *mut c_void, output: [u32; 2], through: Option<&Arc<opennr::Session>>) -> Option<Feature> {
    let tries = if through.is_some() {
        vec![18]
    } else {
        let caps = query_capabilities(ngx);
        if let Some(reason) = capability_block_reason(caps, s.feature.is_some()) {
            give_up(reason);
            return None;
        }
        feature_candidates(FEATURE.load(Relaxed), s.feature, caps.latewarp_available)
    };
    let mut last = 0;
    for feature in tries {
        let mut params = std::ptr::null_mut();
        // SAFETY: NGX parameter map allocation under NGX lock.
        // (openNR takes a map with the core's answers in it.)
        let result = unsafe { if through.is_some() { (ngx.capability)(&mut params) } else { (ngx.allocate)(&mut params) } };
        if !succeeded(result) || params.is_null() {
            give_up(format!("NGX parameter map allocation failed ({})", result_text(result)));
            return None;
        }
        let map = Map { params, layout: ngx.layout };
        map.set_u32(c"CreationNodeMask", 1);
        map.set_u32(c"VisibilityNodeMask", 1);
        map.set_u32(c"Width", output[0]);
        map.set_u32(c"Height", output[1]);
        map.set_u32(c"DLSSNR.Width", output[0]);
        map.set_u32(c"DLSSNR.Height", output[1]);
        map.set_i32(c"DLSSNR.Hint.Render.Preset", s.preset as i32);
        map.set_i32(c"FreeMemOnReleaseFeature", 1);
        if through.is_some() {
            opennr::configure(&map);
        }
        let mut handle = std::ptr::null_mut();
        // SAFETY: open host list, valid parameter map, and out pointer under NGX lock.
        let result = unsafe {
            match through {
                Some(session) => session.create(list, feature as i32, params, &mut handle),
                None => (ngx.create)(list, feature as i32, params, &mut handle),
            }
        };
        if succeeded(result) && !handle.is_null() {
            if FEATURE.swap(feature, Relaxed) != feature {
                tracing::info!(
                    feature,
                    output = format_args!("{}x{}", output[0], output[1]),
                    "DLSS 5 neural rendering: feature created"
                );
            }
            return Some(Feature { handle: handle as usize, params: params as usize, output, through: through.cloned() });
        }
        last = result;
        // SAFETY: parameter map from `allocate`.
        unsafe { (ngx.destroy)(params) };
    }
    give_up(format!(
        "NGX refused DLSS-NR feature creation (last {}); check GPU/driver support and {DLL_NAME} build ({})",
        result_text(last),
        s.build
    ));
    None
}

fn copy_for(device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC) -> Option<ID3D12Resource> {
    let mut slot = COPY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = slot.as_ref() {
        // SAFETY: live D3D12 resource.
        let d = unsafe { c.GetDesc() };
        if (d.Width, d.Height, d.Format) == (desc.Width, desc.Height, desc.Format) {
            return Some(c.clone());
        }
    }
    let made_desc = D3D12_RESOURCE_DESC {
        MipLevels: 1,
        Alignment: 0,
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_NONE,
        ..*desc
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain committed texture creation in COMMON state.
    let result = unsafe {
        device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &made_desc,
            D3D12_RESOURCE_STATE_COMMON,
            None,
            &mut made,
        )
    };
    let made = match (result, made) {
        (Ok(()), Some(t)) => t,
        (result, _) => {
            give_up(format!("color copy allocation failed ({}x{}: {result:?})", desc.Width, desc.Height));
            return None;
        }
    };
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
    *slot = Some(made.clone());
    Some(made)
}

pub(crate) struct Frame {
    pub output: *mut c_void,
    pub depth: *mut c_void,
    pub vectors: *mut c_void,
    pub render: [u32; 2],
    pub upscale: [u32; 2],
    pub vectors_scale: [f32; 2],
    pub jitter: [f32; 2],
    pub reset: bool,
    pub depth_inverted: bool,
}

/// What the model reads at an evaluation, `work` being the size of the picture it is shown and of its answer.
fn give(map: &Map, s: &Settings, frame: &Frame, [color, target]: [*mut c_void; 2], work: [u32; 2]) {
    map.set_resource(c"DLSSNR.Color", color);
    map.set_resource(c"DLSSNR.Output", target);
    map.set_resource(c"DLSSNR.MVec", frame.vectors);
    map.set_resource(c"DLSSNR.Depth", frame.depth);
    for (name, [x, y, w, h]) in [
        ("Color", [0, 0, work[0], work[1]]),
        ("Output", [0, 0, work[0], work[1]]),
        ("MVec", [0, 0, frame.render[0], frame.render[1]]),
        ("Depth", [0, 0, frame.render[0], frame.render[1]]),
    ] {
        let key = |part: &str| {
            std::ffi::CString::new(format!("DLSSNR.{name}Subrect{part}")).unwrap_or_default()
        };
        map.set_u32(&key("BaseX"), x);
        map.set_u32(&key("BaseY"), y);
        map.set_u32(&key("Width"), w);
        map.set_u32(&key("Height"), h);
    }
    let scale = |v: f32| if v == 0.0 { 1.0 } else { v };
    map.set_f32(c"DLSSNR.MVecScaleX", scale(frame.vectors_scale[0]));
    map.set_f32(c"DLSSNR.MVecScaleY", scale(frame.vectors_scale[1]));
    map.set_f32(c"Jitter.Offset.X", frame.jitter[0]);
    map.set_f32(c"Jitter.Offset.Y", frame.jitter[1]);
    map.set_i32(c"DLSSNR.Reset", i32::from(frame.reset || STALE.swap(false, Relaxed)));
    map.set_i32(c"DLSSNR.DepthInverted", i32::from(frame.depth_inverted));
    map.set_i32(c"DLSSNR.Enabled", 1);
    let auto_mask = live(5, if s.auto_mask { 1.0 } else { 0.0 }) >= 0.5;
    map.set_f32(c"DLSSNR.Intensity", live(0, s.intensity).clamp(0.0, 1.0));
    map.set_f32(c"DLSSNR.LocalStructureStrength", live(1, s.structure).clamp(0.0, 1.0));
    map.set_f32(c"DLSSNR.LocalToneStrength", live(2, s.tone).clamp(0.0, 1.0));
    map.set_f32(
        c"DLSSNR.SkinStructureStrength",
        if auto_mask { live(3, s.skin).clamp(0.0, 1.0) } else { 0.0 },
    );
    map.set_i32(c"DLSSNR.Style", (live(4, s.model as f32).round() as i32).clamp(0, 2));
    map.set_i32(c"DLSSNR.UseAutoMask", i32::from(auto_mask));
}

pub(crate) fn record(list: &HostList, state: &mut crate::draw::State, ngx: &Ngx, frame: &Frame) {
    let Some(s) = settings().filter(|_| wanted()) else { return };
    if GIVEN_UP.get().is_some() {
        return;
    }
    if !opennr::wanted() && ngx_dir().is_none() {
        give_up(format!(
            "{DLL_NAME} not found (expected in SUSPECT_DLSS_NR_PATH, SUSPECT_DLSS_NR_DIR, bin\\dlssnr\\{}, bin\\dlssnr, SUSPECT_DLSS_PATH or bin\\dlss)",
            probed_builds(s).join(", bin\\dlssnr\\")
        ));
        return;
    }
    if frame.output.is_null()
        || frame.depth.is_null()
        || frame.vectors.is_null()
        || frame.render[0] == 0
        || frame.render[1] == 0
    {
        return;
    }
    let Some(host) = crate::host::host() else { return };
    // SAFETY: device health query.
    if unsafe { host.device.GetDeviceRemovedReason() }.is_err() {
        return;
    }
    // SAFETY: host texture of the title's output, alive through this call.
    let Some(output) = (unsafe { ID3D12Resource::from_raw_borrowed(&frame.output) }) else { return };
    // SAFETY: live D3D12 resource.
    let desc = unsafe { output.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    if size[0] == 0 || size[1] == 0 {
        return;
    }
    let work = scale::work_size(size, scale::now());
    // The model's own pictures and our passes where it works at a part of the size; without them, not this frame.
    let part = if work == size {
        None
    } else {
        let (Some(passes), Some(small)) = (scale::passes(&host.device), scale::small(&host.device, work, desc.Format)) else {
            return;
        };
        Some((passes, small))
    };
    let through = if opennr::wanted() {
        match opennr::session(&host.device, ngx, work) {
            Ok(Some(session)) => Some(session),
            Ok(None) => return,
            Err(why) => return give_up(why),
        }
    } else {
        None
    };
    let raw = list.list.as_raw();
    let cached = MADE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|f| f.output == work)
        .cloned();
    let feature = if let Some(f) = cached {
        f
    } else {
        let made = {
            let _held = crate::dlss::lock();
            list.foreign(|| make(ngx, s, raw, work, through.as_ref()))
        };
        state.after_foreign(list);
        let Some(made) = made else { return };
        let made = Arc::new(made);
        let old = MADE.lock().unwrap_or_else(|e| e.into_inner()).replace(made.clone());
        if let Some(old) = old {
            list.hold(Box::new(old));
        }
        made
    };
    let Some(copy) = copy_for(&host.device, &desc) else { return };
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed pointer not released by D3D12_TEXTURE_COPY_LOCATION.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let [output_there, output_back] =
        crate::barriers::around(output, FIRST, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
    let [copy_there, copy_back] =
        crate::barriers::around(&copy, FIRST, LAYOUT_COMMON, ACCESS_COPY_DEST);
    let [read_there, read_back] =
        crate::barriers::around(&copy, FIRST, LAYOUT_COMMON, ACCESS_SHADER_RESOURCE);
    crate::cardzones::own(list, "layer: DLSS 5 neural rendering");
    let l = &list.list;
    // SAFETY: open command list; output and copy remain live until list execution finishes.
    unsafe {
        crate::barriers::record_textures(l, &[output_there, copy_there]);
        l.CopyTextureRegion(&location(&copy), 0, 0, 0, &location(output), None);
        crate::barriers::record_textures(l, &[output_back, copy_back]);
        crate::barriers::record_textures(l, &[read_there]);
    }
    if let Some((passes, small)) = &part {
        // SAFETY: an open list; the copy, readable by shaders now, and the small pictures live until it has run.
        list.foreign(|| unsafe { passes.down(&host.device, l, &copy, size, small) });
        list.keep(&small.shown);
        list.keep(&small.given);
    }
    let (color, target) = match &part {
        Some((_, small)) => (small.shown.as_raw(), small.given.as_raw()),
        None => (copy.as_raw(), frame.output),
    };
    let map = Map { params: feature.params as *mut Params, layout: ngx.layout };
    let result = {
        let _held = crate::dlss::lock();
        give(&map, s, frame, [color, target], work);
        // SAFETY: open host list, live feature, and parameter map under NGX lock.
        list.foreign(|| unsafe {
            match &feature.through {
                Some(session) => session.evaluate(raw, feature.handle as *const c_void, map.params),
                None => (ngx.evaluate)(raw, feature.handle as *const c_void, map.params, std::ptr::null()),
            }
        })
    };
    if let Some((passes, small)) = part.as_ref().filter(|_| succeeded(result)) {
        // SAFETY: as for the pass before; the title's output is in its unordered access layout, as NGX takes it.
        list.foreign(|| unsafe { passes.lay(&host.device, l, &copy, output, size, small) });
    }
    crate::barriers::record_textures(l, &[read_back]);
    list.keep(&copy);
    list.hold(Box::new(feature));
    state.after_foreign(list);
    if succeeded(result) {
        crate::running::saw(crate::running::Work::Rendered);
        let n = RUNS.fetch_add(1, Relaxed);
        if n == 0 {
            tracing::info!(
                output = format_args!("{}x{}", size[0], size[1]),
                works_at = format_args!("{}x{}", work[0], work[1]),
                upscale = format_args!("{}x{}", frame.upscale[0], frame.upscale[1]),
                render = format_args!("{}x{}", frame.render[0], frame.render[1]),
                "DLSS 5 neural rendering: first frame evaluated"
            );
        }
    } else {
        give_up(format!("evaluation failed ({})", result_text(result)));
    }
}

/// Retires any cached DLSS 5 feature and scratch copy once in-flight
/// submissions finish (called when the last upscaler context is destroyed).
pub(crate) fn clear() {
    let old = MADE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(old) = old {
        crate::host::retire(old);
    }
    scale::clear();
    opennr::clear();
    let copy = COPY.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(copy) = copy {
        crate::host::retire(copy);
    }
}

/// Status string for diagnostics and settings UI.
pub fn status() -> String {
    if settings().is_none() {
        return "Off (experimental): enable DLSS 5 Neural Rendering and restart to use.".to_owned();
    }
    if !wanted() {
        return "DLSS 5 neural rendering is off; it can be switched on at once.".to_owned();
    }
    status_with(GIVEN_UP.get().map(String::as_str), RUNS.load(Relaxed), opennr::paused())
}

fn status_with(given_up: Option<&str>, runs: u64, paused: Option<&str>) -> String {
    match given_up {
        Some(why) => format!("DLSS 5 neural rendering is off: {why}."),
        None if paused.is_some() => format!("DLSS 5 neural rendering: openNR {}.", paused.unwrap_or_default()),
        None if runs > 0 => "DLSS 5 neural rendering active.".to_owned(),
        None => "DLSS 5 neural rendering armed; waiting for first DLSS frame.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes the feature with `session`, runs it over a picture as the engine does and lets it go (`opennr`'s test on a
    /// real card).
    pub(super) fn runs_over_a_picture(device: &ID3D12Device, ngx: &Ngx, session: Arc<opennr::Session>) {
        use windows::Win32::Graphics::Dxgi::Common::*;
        use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
        const SIZE: [u32; 2] = [1280, 720];
        let s = Settings { intensity: 1.0, structure: 0.5, tone: 0.5, skin: 0.5, model: 2, preset: 2, auto_mask: true, build: "fp16".into(), build_named: false, feature: None };
        let texture = |format, state| {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(SIZE[0]),
                Height: SIZE[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            };
            let mut made: Option<ID3D12Resource> = None;
            unsafe { device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
            made.unwrap()
        };
        let buffer = |kind, state| {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: u64::from(SIZE[0] * 8 * SIZE[1]),
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let mut made: Option<ID3D12Resource> = None;
            unsafe { device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
            made.unwrap()
        };
        let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let color = texture(DXGI_FORMAT_R16G16B16A16_FLOAT, D3D12_RESOURCE_STATE_COPY_DEST);
        let output = texture(DXGI_FORMAT_R16G16B16A16_FLOAT, write);
        let depth = texture(DXGI_FORMAT_R32_FLOAT, read);
        let vectors = texture(DXGI_FORMAT_R16G16_FLOAT, read);
        let (up, back) = (buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ), buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST));
        /// Half floats of 0, 0.25, 0.5, 1 and 2.
        const HALVES: [u16; 5] = [0, 0x3400, 0x3800, 0x3C00, 0x4000];
        unsafe {
            let mut at = std::ptr::null_mut();
            up.Map(0, None, Some(&mut at)).unwrap();
            for y in 0..SIZE[1] {
                for x in 0..SIZE[0] {
                    let pixel = [HALVES[(x / 90 % 5) as usize], HALVES[(y / 90 % 5) as usize], HALVES[((x + y) / 160 % 4) as usize], 0x3C00];
                    at.cast::<[u16; 4]>().add((y * SIZE[0] + x) as usize).write(pixel);
                }
            }
            up.Unmap(0, None);
        }
        let place = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: unsafe { std::mem::transmute_copy(resource) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, Width: SIZE[0], Height: SIZE[1], Depth: 1, RowPitch: SIZE[0] * 8 },
                },
            },
        };
        let whole = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: unsafe { std::mem::transmute_copy(resource) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }) }.unwrap();
        let run = |record: &mut dyn FnMut(&ID3D12GraphicsCommandList)| unsafe {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            record(&list);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            let event = CreateEventW(None, false, false, None).unwrap();
            fence.SetEventOnCompletion(1, event).unwrap();
            WaitForSingleObject(event, INFINITE);
            device.GetDeviceRemovedReason().expect("the device is well");
        };
        let transition = crate::host::transition;
        let mut feature = None;
        run(&mut |list| unsafe {
            list.CopyTextureRegion(&whole(&color), 0, 0, 0, &place(&up), None);
            list.ResourceBarrier(&[transition(&color, D3D12_RESOURCE_STATE_COPY_DEST, read)]);
            let _held = crate::dlss::lock();
            feature = make(ngx, &s, list.as_raw(), SIZE, Some(&session));
        });
        let feature = feature.unwrap_or_else(|| panic!("no feature: {}", GIVEN_UP.get().map_or("no reason", String::as_str)));
        let map = Map { params: feature.params as *mut Params, layout: ngx.layout };
        let started = std::time::Instant::now();
        const FRAMES: u32 = 8;
        for n in 0..FRAMES {
            let frame = Frame {
                output: output.as_raw(),
                depth: depth.as_raw(),
                vectors: vectors.as_raw(),
                render: SIZE,
                upscale: SIZE,
                vectors_scale: [1.0; 2],
                jitter: [0.0; 2],
                reset: n == 0,
                depth_inverted: true,
            };
            run(&mut |list| unsafe {
                let _held = crate::dlss::lock();
                give(&map, &s, &frame, [color.as_raw(), output.as_raw()], SIZE);
                let result = session.evaluate(list.as_raw(), feature.handle as *const c_void, map.params);
                assert!(succeeded(result), "evaluation {n}: {}", result_text(result));
            });
        }
        eprintln!("openNR: {FRAMES} frames of {}x{} in {:.1} ms each, with the waits", SIZE[0], SIZE[1], started.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES));
        run(&mut |list| unsafe {
            list.ResourceBarrier(&[transition(&output, write, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&place(&back), 0, 0, 0, &whole(&output), None);
        });
        drop(feature);
        drop(session);
        let value = |half: u16| {
            let (exponent, fraction) = (i32::from(half >> 10 & 31), f32::from(half & 1023));
            let size = if exponent == 0 { fraction * 2f32.powi(-24) } else { (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15) };
            if exponent == 31 { f32::NAN } else if half >> 15 != 0 { -size } else { size }
        };
        let (mut sums, mut apart) = ([[0.0f64; 3]; 2], 0u32);
        unsafe {
            let (mut given, mut shown) = (std::ptr::null_mut(), std::ptr::null_mut());
            back.Map(0, None, Some(&mut given)).unwrap();
            up.Map(0, None, Some(&mut shown)).unwrap();
            for i in 0..(SIZE[0] * SIZE[1]) as usize {
                let (was, is) = (shown.cast::<[u16; 4]>().add(i).read(), given.cast::<[u16; 4]>().add(i).read());
                for channel in 0..3 {
                    let (was, is) = (value(was[channel]), value(is[channel]));
                    assert!(is.is_finite(), "pixel {i} is not a number");
                    sums[0][channel] += f64::from(was);
                    sums[1][channel] += f64::from(is);
                    apart += u32::from((was - is).abs() > 0.01);
                }
            }
        }
        let pixels = f64::from(SIZE[0] * SIZE[1]);
        let mean = sums.map(|sum| sum.map(|v| v / pixels));
        eprintln!("openNR: mean of the picture {:.3?}, of the answer {:.3?}; {:.1} % of the values changed", mean[0], mean[1], f64::from(apart) * 100.0 / pixels / 3.0);
        assert!(apart > 0, "the model changed nothing");
        for channel in 0..3 {
            let (was, is) = (mean[0][channel], mean[1][channel]);
            assert!(is > was * 0.5 && is < was * 2.0, "channel {channel}: the answer is another picture ({was} to {is})");
        }
    }
    /// Off at the start and made ready: the menu switches it at once, and its history is not that of the last time.
    #[test]
    fn what_is_made_ready_is_switched_without_a_restart() {
        if crate::overlay::ingame::tests::run_in_child_of("nr::tests", "what_is_made_ready_is_switched_without_a_restart") {
            return;
        }
        // SAFETY: the only test of this process.
        unsafe {
            std::env::remove_var("SUSPECT_DLSS_NR");
            std::env::set_var(READY, "1");
        }
        assert!(switchable() && !wanted() && !on());
        assert!(status().contains("off"), "{}", status());
        assert!(switch(true) && wanted() && on() && !STALE.load(Relaxed));
        assert!(switch(false) && !wanted() && !on() && STALE.load(Relaxed));
        assert!(switch(false) && switch(true) && on());
    }

    #[test]
    fn strict_opt_in_and_option_parsing() {
        assert!(!parse_enabled(None));
        assert!(!parse_enabled(Some("")));
        assert!(!parse_enabled(Some("0")));
        assert!(!parse_enabled(Some("off")));
        assert!(!parse_enabled(Some("false")));
        for v in ["1", "on", "ON", "true", "True", "yes"] {
            assert!(parse_enabled(Some(v)), "{v}");
        }
        assert_eq!(parse_preset(None), 2);
        assert_eq!(parse_preset(Some("b")), 2);
        assert_eq!(parse_preset(Some("A")), 1);
        assert_eq!(parse_preset(Some("1")), 1);
        assert_eq!(parse_model(None), 2);
        assert_eq!(parse_model(Some("a")), 0);
        assert_eq!(parse_model(Some("B")), 1);
        assert_eq!(parse_model(Some("c")), 2);
        assert_eq!(parse_model(Some("0")), 0);
        assert_eq!(parse_model(Some("9")), 2);
        assert!(parse_auto_mask(None));
        assert!(parse_auto_mask(Some("on")));
        assert!(parse_auto_mask(Some("1")));
        assert!(!parse_auto_mask(Some("off")));
        assert!(!parse_auto_mask(Some("0")));
        assert_eq!(resolve_build(None, crate::mfg::Arch::Ada), "fp16");
        assert_eq!(resolve_build(None, crate::mfg::Arch::AmpereTuring), "fp16");
        assert_eq!(resolve_build(Some(""), crate::mfg::Arch::Ada), "fp16");
        assert_eq!(resolve_build(None, crate::mfg::Arch::Blackwell), "standard");
        assert_eq!(resolve_build(None, crate::mfg::Arch::Other), "standard");
        assert_eq!(resolve_build(Some("standard"), crate::mfg::Arch::Ada), "standard");
        assert_eq!(resolve_build(Some("FP16"), crate::mfg::Arch::Blackwell), "fp16");
        assert_eq!(resolve_build(Some(" fp8 "), crate::mfg::Arch::Ada), "fp8");
        assert_eq!(resolve_build(Some("int4"), crate::mfg::Arch::Ada), "standard");
    }

    #[test]
    fn an_unset_build_also_looks_in_the_fp16_folder_on_cards_before_blackwell() {
        assert!(!build_named(None));
        assert!(!build_named(Some("")));
        assert!(!build_named(Some("  ")));
        assert!(!build_named(Some("auto")));
        assert!(!build_named(Some("default")));
        assert_eq!(build_folders("standard", false, false), ["standard", "fp16"]);
        assert_eq!(build_folders("fp16", false, false), ["fp16", "standard"]);
    }

    #[test]
    fn a_blackwell_card_or_a_named_build_looks_in_its_own_folder_only() {
        assert_eq!(build_folders("standard", false, true), ["standard"]);
        assert!(build_named(Some("standard")));
        assert!(build_named(Some("FP16")));
        assert_eq!(build_folders("standard", true, false), ["standard"]);
        assert_eq!(build_folders("standard", true, true), ["standard"]);
        assert_eq!(build_folders("fp16", true, false), ["fp16"]);
        assert_eq!(build_folders("fp16", true, true), ["fp16"]);
    }

    #[test]
    fn the_fp16_only_install_is_found_when_no_build_is_named_and_not_when_standard_is() {
        let root = std::env::temp_dir().join(format!("suspect-nr-fp16-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fp16 = root.join("dlssnr").join("fp16");
        std::fs::create_dir_all(&fp16).unwrap();
        std::fs::write(fp16.join(DLL_NAME), b"stub").unwrap();
        let unset_before_blackwell = build_folders("standard", false, false);
        assert_eq!(find_dll_dir(None, None, Some(&root), &unset_before_blackwell), Some(fp16.clone()));
        assert_eq!(find_dll_dir(None, None, Some(&root), &build_folders("standard", true, false)), None);
        assert_eq!(find_dll_dir(None, None, Some(&root), &build_folders("standard", false, true)), None);

        let standard = root.join("dlssnr").join("standard");
        std::fs::create_dir_all(&standard).unwrap();
        std::fs::write(standard.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &unset_before_blackwell), Some(standard));
        let _ = std::fs::remove_dir_all(&root);
    }


    #[test]
    fn the_launcher_nr_folder_and_fp8_build_are_found() {
        let os = |v: &str| Some(std::ffi::OsString::from(v));
        assert_eq!(explicit_dir(os("a"), os("b")), Some(PathBuf::from("a")));
        assert_eq!(explicit_dir(os(""), os("b")), Some(PathBuf::from("b")));
        assert_eq!(explicit_dir(None, os("b")), Some(PathBuf::from("b")));
        assert_eq!(explicit_dir(None, os("")), None);

        let root = std::env::temp_dir().join(format!("suspect-nr-fp8-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fp8 = root.join("dlssnr").join("fp8");
        std::fs::create_dir_all(&fp8).unwrap();
        std::fs::write(fp8.join(DLL_NAME), b"stub").unwrap();
        let build = resolve_build(Some("fp8"), crate::mfg::Arch::Blackwell);
        let folders = build_folders(&build, build_named(Some("fp8")), true);
        assert_eq!(folders, ["fp8", "standard"]);
        assert_eq!(find_dll_dir(None, None, Some(&root), &folders), Some(fp8.clone()));
        let launcher = explicit_dir(None, Some(fp8.clone().into_os_string()));
        assert_eq!(find_dll_dir(launcher.as_deref(), None, None, &folders), Some(fp8));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn feature_probing_avoids_latewarp_collision() {
        assert_eq!(feature_candidates(0, None, true), vec![18, 14, 16, 17]);
        assert_eq!(feature_candidates(0, None, false), vec![18, 14, 16, 17, 15]);
        assert_eq!(feature_candidates(0, Some(16), true), vec![16]);
        assert_eq!(feature_candidates(17, None, true), vec![17]);
    }

    #[test]
    fn capabilities_block_missing_driver_or_unavailable_feature() {
        let ok = Capabilities {
            available: Some(1),
            needs_newer_driver: Some(0),
            init_result: Some(1),
            latewarp_available: false,
        };
        assert_eq!(capability_block_reason(ok, false), None);

        let old_drv = Capabilities {
            available: Some(1),
            needs_newer_driver: Some(1),
            init_result: None,
            latewarp_available: false,
        };
        assert!(capability_block_reason(old_drv, false).unwrap().contains("driver"));

        let unavail = Capabilities {
            available: Some(0),
            needs_newer_driver: Some(0),
            init_result: Some(-1160773621),
            latewarp_available: false,
        };
        assert!(capability_block_reason(unavail, false).unwrap().contains("unavailable"));

        let not_found = Capabilities {
            available: Some(0),
            needs_newer_driver: Some(0),
            init_result: Some(-1160773628), // 0xBAD00004 NVSDK_NGX_Result_FAIL_FeatureNotFound
            latewarp_available: false,
        };
        let reason = capability_block_reason(not_found, false).unwrap();
        assert!(reason.contains("0xbad00004") || reason.contains("0xBAD00004"), "{reason}");
        assert!(reason.contains("nvngx_dlssnr.dll"), "{reason}");

        let unreported = Capabilities::default();
        assert!(capability_block_reason(unreported, false).unwrap().contains("does not report"));
        assert_eq!(capability_block_reason(unreported, true), None);
    }

    #[test]
    fn dll_discovery_prefers_build_folder_and_handles_missing_cleanly() {
        let root = std::env::temp_dir().join(format!(
            "suspect-nr-test-{}-{}",
            std::process::id(),
            RUNS.load(Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), None);

        let dlss = root.join("dlss");
        std::fs::create_dir_all(&dlss).unwrap();
        std::fs::write(dlss.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), Some(dlss.clone()));

        let fp16 = root.join("dlssnr").join("fp16");
        std::fs::create_dir_all(&fp16).unwrap();
        std::fs::write(fp16.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&root), &["fp16"]), Some(fp16.clone()));
        assert_eq!(find_dll_dir(None, None, Some(&root), &["standard"]), Some(dlss));

        // Root `dlssnr` beside `bin/` and `bin/dlss-nr-compat` fallback are also discovered.
        let nested_bin = root.join("nested").join("bin");
        let root_nr = root.join("nested").join("dlssnr");
        std::fs::create_dir_all(&nested_bin).unwrap();
        std::fs::create_dir_all(&root_nr).unwrap();
        std::fs::write(root_nr.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&nested_bin), &["standard"]), Some(root_nr));
        let compat = nested_bin.join("dlss-nr-compat");
        std::fs::create_dir_all(&compat).unwrap();
        std::fs::write(compat.join(DLL_NAME), b"stub").unwrap();
        assert_eq!(find_dll_dir(None, None, Some(&nested_bin), &["standard"]), Some(compat));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn live_override_roundtrip_and_reset() {
        ask(0, Some(0.42));
        assert!((live(0, 0.09) - 0.42).abs() < 1e-6);
        ask(0, Some(f64::NAN));
        assert!((live(0, 0.09) - 0.09).abs() < 1e-6);
        ask(0, None);
        assert!((live(0, 0.09) - 0.09).abs() < 1e-6);
    }

    #[test]
    fn clear_releases_cached_feature_cleanly() {
        let dummy = Arc::new(Feature { handle: 0, params: 0, output: [1920, 1080], through: None });
        *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(dummy);
        assert!(MADE.lock().unwrap_or_else(|e| e.into_inner()).is_some());
        clear();
        assert!(MADE.lock().unwrap_or_else(|e| e.into_inner()).is_none());
        // Idempotent when already empty.
        clear();
        assert!(MADE.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    }
}
