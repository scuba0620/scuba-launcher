// SPDX-License-Identifier: GPL-3.0-or-later
//! The PC's facts this edition decides by: the dedicated NVIDIA card (on a laptop with two, never
//! the processor's own graphics), what it can really do, its memory and the budget Windows gives,
//! the driver, the screen, the processor and the RAM. Read with Windows' own APIs, read-only;
//! nothing is sent anywhere.

use serde::Serialize;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, GlobalMemoryStatusEx, RelationProcessorCore, MEMORYSTATUSEX, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};

pub const NVIDIA: u32 = 0x10DE;
const MICROSOFT: u32 = 0x1414;

/// An NVIDIA architecture, as far as the features here depend on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Arch {
    #[default]
    Unknown,
    /// Before Turing (GTX 10 and older): no mesh shaders, the engine does not run.
    Older,
    /// GTX 16: mesh shaders, no RTX features.
    TuringGtx,
    Turing,
    Ampere,
    Ada,
    Blackwell,
}

impl Arch {
    pub fn name(self) -> &'static str {
        match self {
            Arch::Unknown => "",
            Arch::Older => "Pascal / Maxwell",
            Arch::TuringGtx => "Turing (GTX)",
            Arch::Turing => "Turing",
            Arch::Ampere => "Ampere",
            Arch::Ada => "Ada Lovelace",
            Arch::Blackwell => "Blackwell",
        }
    }
    /// DLSS Super Resolution, DLAA and Ray Reconstruction: every RTX card.
    pub fn rtx(self) -> bool {
        self >= Arch::Turing
    }
    /// The most pictures NVIDIA's own frame generation (DLSS-G) makes a frame into on this card:
    /// none before RTX 40, 2x on RTX 40, up to 6x (Multi Frame Generation) on RTX 50 where the
    /// driver offers it; the engine steps down where it refuses (`MOST_GENERATED_NVIDIA` of
    /// its `dlssfg.rs`).
    pub fn frame_generation(self) -> u32 {
        match self {
            Arch::Ada => 2,
            Arch::Blackwell => 6,
            _ => 1,
        }
    }
    /// DLSS 5: "native" where NVIDIA's driver makes it today (RTX 50), "driver" on the other RTX
    /// cards (the engine asks the driver for it at the start on any card: `dlss/nr.rs` has no gate
    /// of its own), "" without RTX.
    pub fn neural_rendering(self) -> &'static str {
        match self {
            Arch::Blackwell => "native",
            a if a.rtx() => "driver",
            _ => "",
        }
    }
}

/// The architecture by PCI device id (the maker's blocks) with the name for what the ids leave open.
pub fn arch_of(device_id: u32, name: &str) -> Arch {
    let by_id = match device_id {
        0x2B00..=0x2FFF => Arch::Blackwell,
        0x2600..=0x28FF => Arch::Ada,
        0x2200..=0x25FF => Arch::Ampere,
        0x2180..=0x21FF => Arch::TuringGtx,
        0x1E00..=0x1FFF => Arch::Turing,
        1..=0x1DFF => Arch::Older,
        _ => Arch::Unknown,
    };
    let n = name.to_ascii_uppercase();
    // GTX 16 and T-series boards have ids inside the RTX block: only the name tells them apart.
    if by_id == Arch::Turing && !n.contains("RTX") {
        return Arch::TuringGtx;
    }
    if by_id != Arch::Unknown {
        return by_id;
    }
    let Some(at) = n.find("RTX ") else {
        return if n.contains("GTX 16") { Arch::TuringGtx } else if n.contains("GTX ") { Arch::Older } else { Arch::Unknown };
    };
    let digits: String = n[at + 4..].chars().take_while(char::is_ascii_digit).collect();
    match digits.get(..2).filter(|_| digits.len() == 4) {
        Some("50") => Arch::Blackwell,
        Some("40") => Arch::Ada,
        Some("30") => Arch::Ampere,
        Some("20") => Arch::Turing,
        _ => Arch::Unknown,
    }
}

/// `32.0.16.2147` as NVIDIA writes it: the last five digits, `621.47`.
pub fn nvidia_driver(version: [u16; 4]) -> String {
    let five = u32::from(version[2] % 10) * 10_000 + u32::from(version[3]);
    format!("{}.{:02}", five / 100, five % 100)
}

/// One graphics card of the PC.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Card {
    pub index: u32,
    pub name: String,
    pub vendor: u32,
    pub device: u32,
    pub vram_mb: u64,
    pub shared_mb: u64,
    /// What Windows lets a program use of the card now (0: not known).
    pub budget_mb: u64,
    /// `621.47` on NVIDIA, the long Windows number elsewhere.
    pub driver: String,
    pub arch: Arch,
    pub arch_name: &'static str,
    pub feature_level_12: bool,
    pub mesh_shaders: bool,
    /// 10 or 11 for DXR 1.0/1.1, 0 without ray tracing.
    pub ray_tracing: u32,
    pub shader_model: String,
    /// The processor sees all of the card's memory (Resizable BAR).
    pub rebar: bool,
}

/// What the player can be offered: only what this card and this system really do.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Features {
    /// "ok", "no_nvidia" or "unsupported" (an NVIDIA card without mesh shaders).
    pub verdict: &'static str,
    pub dlss: bool,
    pub dlaa: bool,
    pub ray_reconstruction: bool,
    pub reflex: bool,
    /// NVIDIA's own frame generation (DLSS-G): 1 none; 2 Frame Generation; 6 Multi Frame
    /// Generation up to 6x. Where it is 1 on an RTX card the engine generates with FSR at 2x
    /// instead (`options::generation`).
    pub frame_generation: u32,
    /// Why NVIDIA's frame generation is not there: "" (it is), "card" or "hags".
    pub frame_generation_why: &'static str,
    pub ray_tracing: bool,
    /// DLSS 5 (neural rendering): "native" (RTX 50), "driver" (RTX 20 to 40: the driver decides at
    /// the start, and today makes it only on RTX 50) or "" (`Arch::neural_rendering`). Whether it
    /// runs is the driver's answer, said in F9/F10.
    pub neural_rendering: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pc {
    /// The card the engine will use: the dedicated NVIDIA one with the most memory.
    pub card: Option<Card>,
    pub others: Vec<Card>,
    pub hybrid: bool,
    pub features: Features,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    /// Hardware-accelerated GPU scheduling (Frame Generation needs it).
    pub hags: Option<bool>,
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub ram_mb: u64,
    pub free_ram_mb: u64,
    pub commit_free_mb: u64,
    pub windows: String,
}

/// The card this edition runs on: NVIDIA's, with the most memory of its own.
pub fn pick(cards: &[Card]) -> Option<usize> {
    cards.iter().enumerate().filter(|(_, c)| c.vendor == NVIDIA).max_by_key(|(i, c)| (c.vram_mb, std::cmp::Reverse(*i))).map(|(i, _)| i)
}

pub fn features(card: Option<&Card>, hags: Option<bool>) -> Features {
    let Some(c) = card else { return Features { verdict: "no_nvidia", frame_generation: 1, frame_generation_why: "card", ..Features::default() } };
    let rtx = c.arch.rtx();
    let most = c.arch.frame_generation();
    let (frame_generation, why) = if most < 2 {
        (1, "card")
    } else if hags == Some(false) {
        (1, "hags")
    } else {
        (most, "")
    };
    Features {
        verdict: if c.feature_level_12 && c.mesh_shaders { "ok" } else { "unsupported" },
        dlss: rtx,
        dlaa: rtx,
        ray_reconstruction: rtx,
        reflex: c.arch != Arch::Unknown,
        frame_generation,
        frame_generation_why: why,
        ray_tracing: rtx && c.ray_tracing >= 10,
        neural_rendering: c.arch.neural_rendering(),
    }
}

pub(crate) fn reg_string(key: HKEY, sub: &str, value: &str) -> Option<String> {
    let (sub, value) = (HSTRING::from(sub), HSTRING::from(value));
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes are ours and live through the call.
    let r = unsafe { RegGetValueW(key, &sub, &value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
    if r != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).trim_end_matches('\0').trim().to_string())
}

pub(crate) fn reg_dword(key: HKEY, sub: &str, value: &str) -> Option<u32> {
    let (sub, value) = (HSTRING::from(sub), HSTRING::from(value));
    let (mut v, mut size) = (0u32, 4u32);
    // SAFETY: a u32 and its size in bytes, ours for the call.
    let r = unsafe { RegGetValueW(key, &sub, &value, RRF_RT_REG_DWORD, None, Some((&mut v as *mut u32).cast()), Some(&mut size)) };
    (r == ERROR_SUCCESS).then_some(v)
}

/// Asks a D3D12 device for one feature structure.
///
/// # Safety
/// `T` is the structure `feature` documents.
unsafe fn ask<T: Copy>(device: &ID3D12Device, feature: D3D12_FEATURE, mut data: T) -> Option<T> {
    // SAFETY: the caller's contract; the structure and its size are ours.
    unsafe { device.CheckFeatureSupport(feature, (&mut data as *mut T).cast(), std::mem::size_of::<T>() as u32) }.ok().map(|()| data)
}

/// Fills in what Direct3D 12 says of the card (a device is made and dropped at once).
fn capabilities(adapter: &IDXGIAdapter1, card: &mut Card) {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain COM calls with owned results; each structure is the one its feature takes.
    unsafe {
        if D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_err() {
            return;
        }
        let Some(device) = device else { return };
        card.feature_level_12 = true;
        if let Some(o) = ask(&device, D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS7::default()) {
            card.mesh_shaders = o.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED;
        }
        if let Some(o) = ask(&device, D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5::default()) {
            card.ray_tracing = o.RaytracingTier.0 as u32;
        }
        if let Some(o) = ask(&device, D3D12_FEATURE_D3D12_OPTIONS16, D3D12_FEATURE_DATA_D3D12_OPTIONS16::default()) {
            card.rebar = o.GPUUploadHeapSupported.as_bool();
        }
        // A runtime that does not know a model refuses the question: asked from the highest down.
        for model in [0x69, 0x68, 0x67, 0x66, 0x65, 0x60] {
            let asked = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL(model) };
            if let Some(m) = ask(&device, D3D12_FEATURE_SHADER_MODEL, asked) {
                card.shader_model = format!("{}.{}", m.HighestShaderModel.0 >> 4, m.HighestShaderModel.0 & 0xf);
                break;
            }
        }
    }
}

/// Every graphics card with a driver of its own, in DXGI's order. `deep`: also ask Direct3D 12.
pub fn cards(deep: bool) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    // SAFETY: plain COM calls on interfaces we own; descriptions are copied out.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        for i in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(i) else { break };
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 || desc.VendorId == MICROSOFT {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let mut card = Card {
                index: i,
                name: String::from_utf16_lossy(&desc.Description[..end]).trim().to_string(),
                vendor: desc.VendorId,
                device: desc.DeviceId,
                vram_mb: desc.DedicatedVideoMemory as u64 >> 20,
                shared_mb: desc.SharedSystemMemory as u64 >> 20,
                ..Card::default()
            };
            if out.iter().any(|o| o.vendor == card.vendor && o.device == card.device && o.name == card.name) {
                continue;
            }
            if let Ok(v) = adapter.CheckInterfaceSupport(&IDXGIDevice::IID) {
                let v = v as u64;
                let parts = [(v >> 48) as u16, (v >> 32) as u16, (v >> 16) as u16, v as u16];
                card.driver = if card.vendor == NVIDIA { nvidia_driver(parts) } else { parts.map(|p| p.to_string()).join(".") };
            }
            if card.vendor == NVIDIA {
                card.arch = arch_of(card.device, &card.name);
                card.arch_name = card.arch.name();
            }
            if let Ok(a3) = adapter.cast::<IDXGIAdapter3>() {
                let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                if a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info).is_ok() {
                    card.budget_mb = info.Budget >> 20;
                }
            }
            if deep && card.vendor == NVIDIA {
                capabilities(&adapter, &mut card);
            }
            out.push(card);
        }
    }
    out
}

fn cores_threads() -> (u32, u32) {
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get() as u32);
    let mut len = 0u32;
    // SAFETY: the first call only asks for the size.
    let _ = unsafe { GetLogicalProcessorInformation(None, &mut len) };
    let item = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>() as u32;
    let mut items = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); (len / item) as usize + 1];
    // SAFETY: `items` holds at least `len` bytes.
    if len == 0 || unsafe { GetLogicalProcessorInformation(Some(items.as_mut_ptr()), &mut len) }.is_err() {
        return (0, threads);
    }
    let used = ((len / item) as usize).min(items.len());
    (items[..used].iter().filter(|i| i.Relationship == RelationProcessorCore).count() as u32, threads)
}

/// Total RAM, free RAM and what the system still lets programs commit, in MiB.
pub fn memory_now() -> Option<(u64, u64, u64)> {
    let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: our structure with its length set.
    unsafe { GlobalMemoryStatusEx(&mut mem) }.ok()?;
    Some((mem.ullTotalPhys >> 20, mem.ullAvailPhys >> 20, mem.ullAvailPageFile >> 20))
}

pub fn free_gb(path: &std::path::Path) -> Option<u64> {
    let mut at = path;
    while !at.exists() {
        at = at.parent()?;
    }
    let p = HSTRING::from(at.as_os_str());
    let mut free = 0u64;
    // SAFETY: a path string and an out value, ours for the call.
    unsafe { GetDiskFreeSpaceExW(&p, Some(&mut free), None, None) }.ok()?;
    Some(free >> 30)
}

pub fn read() -> Pc {
    let mut cards = cards(true);
    let mut pc = Pc::default();
    let picked = pick(&cards).map(|i| cards.remove(i));
    pc.hybrid = picked.is_some() && !cards.is_empty();
    pc.others = cards;
    // HwSchMode: 2 on, 1 off; missing: the driver's choice, not known here.
    pc.hags = reg_dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").map(|v| v == 2);
    pc.features = features(picked.as_ref(), pc.hags);
    pc.card = picked;
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: the primary display's current mode into our structure.
    if unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool() {
        (pc.width, pc.height, pc.refresh) = (mode.dmPelsWidth, mode.dmPelsHeight, mode.dmDisplayFrequency);
    }
    pc.cpu = reg_string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    (pc.cores, pc.threads) = cores_threads();
    if let Some((total, free, commit)) = memory_now() {
        (pc.ram_mb, pc.free_ram_mb, pc.commit_free_mb) = (total, free, commit);
    }
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = reg_string(HKEY_LOCAL_MACHINE, nt, "CurrentBuild").unwrap_or_default();
    pc.windows = match reg_dword(HKEY_LOCAL_MACHINE, nt, "UBR") {
        Some(ubr) if !build.is_empty() => format!("{build}.{ubr}"),
        _ => build,
    };
    pc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, vendor: u32, device: u32, vram_mb: u64) -> Card {
        let arch = if vendor == NVIDIA { arch_of(device, name) } else { Arch::Unknown };
        Card { name: name.into(), vendor, device, vram_mb, arch, feature_level_12: true, mesh_shaders: arch >= Arch::TuringGtx, ray_tracing: if arch.rtx() { 11 } else { 0 }, ..Card::default() }
    }

    #[test]
    fn should_tell_the_architecture_by_device_id_and_then_by_name() {
        assert_eq!(arch_of(0x2484, "NVIDIA GeForce RTX 3070"), Arch::Ampere);
        assert_eq!(arch_of(0x2520, "NVIDIA GeForce RTX 3060 Laptop GPU"), Arch::Ampere);
        assert_eq!(arch_of(0x2702, "NVIDIA GeForce RTX 4080 SUPER"), Arch::Ada);
        assert_eq!(arch_of(0x2B85, "NVIDIA GeForce RTX 5090"), Arch::Blackwell);
        assert_eq!(arch_of(0x1F82, "NVIDIA GeForce GTX 1650"), Arch::TuringGtx);
        assert_eq!(arch_of(0x2184, "NVIDIA GeForce GTX 1660"), Arch::TuringGtx);
        assert_eq!(arch_of(0x1B80, "NVIDIA GeForce GTX 1080"), Arch::Older);
        assert_eq!(arch_of(0x9999, "NVIDIA GeForce RTX 5070"), Arch::Blackwell);
        assert_eq!(arch_of(0x9999, "NVIDIA something new"), Arch::Unknown);
    }

    #[test]
    fn should_write_the_driver_as_nvidia_does() {
        assert_eq!(nvidia_driver([32, 0, 16, 2147]), "621.47");
        assert_eq!(nvidia_driver([32, 0, 16, 2140]), "621.40");
        assert_eq!(nvidia_driver([31, 0, 15, 5]), "500.05");
    }

    #[test]
    fn should_take_the_dedicated_nvidia_card_of_a_laptop_with_two() {
        let cards = [card("AMD Radeon(TM) Graphics", 0x1002, 0x1638, 512), card("NVIDIA GeForce RTX 3060 Laptop GPU", NVIDIA, 0x2520, 6144)];
        assert_eq!(pick(&cards), Some(1));
        let two = [card("NVIDIA T400", NVIDIA, 0x1FB2, 2048), card("NVIDIA GeForce RTX 3070", NVIDIA, 0x2484, 8192)];
        assert_eq!(pick(&two), Some(1));
        assert_eq!(pick(&[card("AMD Radeon RX 7800 XT", 0x1002, 0x747E, 16384)]), None);
        assert_eq!(features(None, None).verdict, "no_nvidia");
    }

    #[test]
    fn should_offer_only_what_the_card_does() {
        let f = |name: &str, id: u32, hags| features(Some(&card(name, NVIDIA, id, 8192)), hags);
        let rtx30 = f("NVIDIA GeForce RTX 3070", 0x2484, Some(true));
        assert!(rtx30.dlss && rtx30.dlaa && rtx30.reflex && rtx30.ray_tracing && rtx30.verdict == "ok");
        assert_eq!((rtx30.frame_generation, rtx30.frame_generation_why), (1, "card"));
        let rtx40 = f("NVIDIA GeForce RTX 4080 SUPER", 0x2702, Some(true));
        assert_eq!((rtx40.frame_generation, rtx40.frame_generation_why), (2, ""));
        assert_eq!(f("NVIDIA GeForce RTX 4080 SUPER", 0x2702, Some(false)).frame_generation_why, "hags");
        assert_eq!(f("NVIDIA GeForce RTX 5080", 0x2C02, None).frame_generation, 6);
        assert_eq!(f("NVIDIA GeForce RTX 5080", 0x2C02, None).neural_rendering, "native", "DLSS 5 as NVIDIA's driver makes it today");
        let rtx20 = f("NVIDIA GeForce RTX 2070", 0x1F07, Some(true));
        for older in [&rtx20, &rtx30, &rtx40] {
            assert_eq!(older.neural_rendering, "driver", "DLSS 5 asked of the driver on every RTX card");
        }
        let gtx16 = f("NVIDIA GeForce GTX 1660", 0x2184, None);
        assert!(!gtx16.dlss && !gtx16.ray_tracing && gtx16.reflex && gtx16.verdict == "ok" && gtx16.neural_rendering.is_empty());
        assert_eq!(f("NVIDIA GeForce GTX 1080", 0x1B80, None).verdict, "unsupported");
    }

    /// Reads this PC (run with --ignored).
    #[test]
    #[ignore]
    fn reads_this_pc() {
        println!("{:#?}", read());
    }
}
