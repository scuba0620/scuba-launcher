//! Why a row cannot be changed, or does nothing as things stand: another option, the card, its files or the
//! screen. Told from the values as the player has prepared them, so that a choice says it before it is applied.

use scuba_gpu::overlay::scuba::scene::Rgb;
use scuba_gpu::overlay::scuba::theme;
use scuba_gpu::running::{self, State, Which};
use scuba_ingame_ui::settings::{row_disabled_reason, value};
use scuba_ingame_ui::{Feature, SettingId, Settings, Truth};
use scuba_ingame_ui::host::LockReason;
use scuba_settings_core::own::OWN;

use super::held::Lock;
use super::rows::{Row, own};
use super::words::{self, say, t};
use super::{Menu, draft, saved};

pub(super) struct Reason {
    pub(super) text: String,
    /// The card, its driver, a file or the screen stands in the way, not another option.
    pub(super) cannot: bool,
    /// The row is marked for it; otherwise it is only said beside it.
    pub(super) marked: bool,
}

fn unused(key: &'static str) -> Option<Reason> {
    Some(Reason { text: t(key).to_owned(), cannot: false, marked: true })
}

fn told(key: &'static str) -> Option<Reason> {
    Some(Reason { text: t(key).to_owned(), cannot: false, marked: false })
}

/// What fixes the row for this start, in words.
pub(super) fn of_lock(lock: Lock) -> String {
    match lock {
        Lock::Reason(LockReason::Override) => t("menu.lock.override").to_owned(),
        Lock::Reason(LockReason::Benchmark) => t("menu.lock.benchmark").to_owned(),
        Lock::Reason(LockReason::Launch) => t("menu.lock.launch").to_owned(),
        Lock::Variable(name) => say("menu.lock.variable", &[&name]),
    }
}

/// The engine's values with what is prepared on top.
pub(super) fn as_prepared(menu: &Menu) -> Settings {
    menu.draft.iter().fold(*menu.held.engine(), |all, (row, v)| if let Row::Engine(id) = row { all.with(*id, *v) } else { all })
}

/// What the engine makes of the prepared values on this PC.
pub(super) fn truth(menu: &Menu) -> Option<Truth> {
    menu.held.pipeline().map(|base| Truth::resolve(&as_prepared(menu), base, menu.held.locked_rows()))
}

/// The features whose standing is a row's own.
fn features(id: SettingId, all: &Settings) -> &'static [Feature] {
    match id {
        SettingId::Upscaler => &[Feature::Upscaler],
        SettingId::RayReconstruction => &[Feature::RayReconstruction],
        SettingId::FrameGen | SettingId::StreamlineFg => &[Feature::FrameGen],
        SettingId::MfgUnlocker => &[Feature::MfgUnlocker],
        SettingId::DlssNr | SettingId::DlssNrBuild => &[Feature::Dlss5Nr],
        SettingId::FrameWarp => &[Feature::FrameWarp],
        SettingId::Reflex if all.known(SettingId::FrameWarp) == Some(value::ON) => &[Feature::FrameWarp, Feature::Latency],
        SettingId::Reflex => &[Feature::Latency],
        SettingId::Hdr => &[Feature::Hdr],
        _ => &[],
    }
}

fn of_the_engine(id: SettingId, all: &Settings, truth: Option<&Truth>) -> Option<Reason> {
    if let Some(why) = row_disabled_reason(all, id) {
        return Some(Reason { text: words::reason(why), cannot: false, marked: true });
    }
    if matches!(id, SettingId::FrameGen | SettingId::StreamlineFg) && all.known(SettingId::Upscaler) == Some(value::UPSCALER_OFF) {
        return unused("running.why.needs_upscaler");
    }
    let truth = truth?;
    let status = features(id, all).iter().map(|&feature| truth.status(feature)).find(|status| status.is_warning())?;
    // Where the way out is another option it is that one's fault; without one, or with this row turned off, this PC's.
    let another = status.fix().is_some_and(|(fix, _)| fix != id);
    let limited = matches!(status, scuba_ingame_ui::Status::Adjusted(_));
    Some(Reason { text: words::reason(status.reason()), cannot: !another && !limited, marked: !limited })
}

/// Whether the picture goes out in HDR now.
fn hdr_out() -> bool {
    scuba_gpu::hdr::hdr_active()
}

/// Whether the player sets HDR in the title's own menu.
fn titles_hdr_menu() -> bool {
    crate::settings::own::on("hdr_game_menu")
}

fn needs_another(id: SettingId, all: &Settings) -> Option<Reason> {
    use SettingId as S;
    let off = |id: SettingId| all.known(id) == Some(value::OFF);
    let upscaler_off = all.known(S::Upscaler) == Some(value::UPSCALER_OFF);
    match id {
        S::UpscaleQuality if upscaler_off => unused("running.why.needs_upscaler"),
        S::ScalingMode if !upscaler_off => unused("menu.why.upscaler_sets_size"),
        S::Sharpening if upscaler_off => unused("running.why.sharpen_own"),
        S::SharpenMode if upscaler_off || off(S::Sharpening) => unused("running.why.sharpening_off"),
        S::MotionBlurScale | S::MotionBlurLimit if off(S::MotionBlur) => unused("menu.why.motion_blur_off"),
        S::AimVignette if off(S::Vignette) => unused("menu.why.vignette_off"),
        S::StreamlineFg | S::FgCamera | S::MfgUnlocker if off(S::FrameGen) => unused("running.why.fg_off"),
        S::FrameWarpWithFg if off(S::FrameWarp) => unused("menu.why.frame_warp_off"),
        S::RrPreset if off(S::RayReconstruction) => unused("menu.why.rr_off"),
        S::DlssNrIntensity | S::DlssNrStructure | S::DlssNrTone | S::DlssNrSkin | S::DlssNrBuild if off(S::DlssNr) => unused("running.why.nr_off"),
        S::FirstPersonFov if off(S::FirstPerson) => told("menu.why.first_person_off"),
        S::DsTriggerStrength | S::DsTriggerRumble if off(S::DsTriggers) => unused("menu.why.triggers_off"),
        S::DsHapticsGain if off(S::DsHaptics) => unused("menu.why.haptics_off"),
        S::DsSpeakerGain | S::DsPoliceRadio if off(S::DsSpeaker) => unused("menu.why.speaker_off"),
        S::DsTriggers | S::DsHaptics | S::DsPs5Feel | S::DsSpeaker | S::DsLightbar | S::TouchpadMap
            if !crate::modules::gameinput::playstation_pad_present() =>
        {
            told("menu.why.no_dualsense")
        }
        S::LookSensitivity | S::InvertY | S::WheelInvert | S::KeyboardDriving | S::VehicleAutoCenter | S::ControlPreset | S::MixedInput
            if off(S::KbmEnabled) =>
        {
            unused("menu.why.mnk_off")
        }
        S::HdrPeak | S::HdrPaperWhite | S::HdrBrightness | S::HdrTonemap if !hdr_out() => told("menu.why.hdr_off"),
        _ if id.game_key().is_some_and(|key| key.starts_with("hdr_")) && !hdr_out() => told("menu.why.hdr_off"),
        S::HdrBrightness | S::HdrTonemap | S::HdrExposure if titles_hdr_menu() => unused("menu.why.hdr_game_menu"),
        _ => None,
    }
}

fn of_an_own_option(menu: &Menu, i: usize, all: &Settings) -> Option<Reason> {
    let key = OWN[i].key;
    let word = |key: &str| {
        let row = own(key)?;
        let Row::Own(i) = row else { return None };
        draft::chosen(menu, row).and_then(|v| words::own_words(&OWN[i]).get(usize::from(v)).copied())
    };
    let off = |id: SettingId| all.known(id) == Some(value::OFF);
    match key {
        _ if key.starts_with("monitor_") && key != "monitor_key" && word("monitor") == Some("off") => told("menu.why.monitor_off"),
        "ray_tracing" if word("host_ray_tracing") == Some("off") => unused("running.why.needs_rt"),
        "neural_rendering_scale" | "neural_rendering_route" if off(SettingId::DlssNr) => unused("running.why.nr_off"),
        "frame_warp_reach" if off(SettingId::FrameWarp) => unused("menu.why.frame_warp_off"),
        "game_hdr_peak" | "game_hdr_black_level" | "game_hdr_brightness" if !hdr_out() => told("menu.why.hdr_off"),
        "game_hdr_peak" | "game_hdr_black_level" | "game_hdr_brightness" if word("hdr_game_menu") == Some("on") => unused("menu.why.hdr_game_menu"),
        "ds_strength_left" | "ds_strength_right" if off(SettingId::DsTriggers) => unused("menu.why.triggers_off"),
        "ds_lightbar_color" if off(SettingId::DsLightbar) => unused("menu.why.lightbar_off"),
        _ if key.starts_with("native_") && key != "native_actions" && word("native_actions") == Some("off") => unused("menu.why.native_off"),
        _ if key.starts_with("native_") && off(SettingId::KbmEnabled) => unused("menu.why.mnk_off"),
        _ => None,
    }
}

/// Why `row` does nothing as it stands, or cannot on this PC; `None` where nothing is known against it.
pub(super) fn why_not(menu: &Menu, row: Row, all: &Settings, truth: Option<&Truth>) -> Option<Reason> {
    let known = match row {
        Row::Engine(id) => of_the_engine(id, all, truth).or_else(|| needs_another(id, all)).or_else(|| {
            // The engine holds a value below the chosen one: too much for the card or known to break the picture.
            menu.held.clamped.contains(id).then(|| Reason { text: t("menu.why.clamped").to_owned(), cannot: false, marked: false })
        }),
        Row::Own(i) => of_an_own_option(menu, i, all),
        Row::Notice(super::rows::Notice::Filter) | Row::Medal(_) => None,
        Row::Notice(_) | Row::Press(super::rows::Press::TestToast) if !menu.held.achievements.settings.enabled => unused("menu.why.achievements_off"),
        Row::Bind(_) if all.known(SettingId::KbmEnabled) == Some(value::OFF) => unused("menu.why.mnk_off"),
        _ => None,
    };
    known.or_else(|| held_back(menu, row))
}

/// The technology a row is the choice of.
fn runs_as(row: Row) -> Option<Which> {
    use SettingId as S;
    Some(match row {
        Row::Engine(S::Upscaler) => Which::Upscaler,
        Row::Engine(S::RayReconstruction) => Which::RayReconstruction,
        Row::Engine(S::FrameGen) => Which::FrameGeneration,
        Row::Engine(S::Reflex) => Which::Reflex,
        Row::Engine(S::FrameWarp) => Which::FrameWarp,
        Row::Engine(S::DlssNr) => Which::NeuralRendering,
        Row::Engine(S::Sharpening) => Which::Sharpening,
        Row::Engine(S::Hdr) => Which::Hdr,
        Row::Own(i) if OWN[i].key == "host_ray_tracing" => Which::HostRayTracing,
        _ => return None,
    })
}

/// Whether the row as it runs asks for its technology.
fn asked_for(menu: &Menu, row: Row) -> bool {
    menu.held.running(row).and_then(|v| saved::word(row, v)).is_none_or(|word| !matches!(word, "off" | "0"))
}

/// How a row's technology stands now: what runs, what it waits for or that it does not; `None` for the other rows.
pub(super) fn running_now(menu: &Menu, row: Row) -> Option<(String, Rgb)> {
    Some(match running::standing(runs_as(row)?) {
        State::On(words) => (words, theme::GREEN),
        State::Held(_) if !asked_for(menu, row) => (t("menu.choice.off").to_owned(), theme::DIM),
        State::Held(why) if running::passing(&why) => (why, theme::AMBER),
        State::Held(_) => (t("perf.not_running").to_owned(), theme::AMBER),
        State::Off => (t("menu.choice.off").to_owned(), theme::DIM),
    })
}

/// Why a technology that was asked for does not run, as it says itself; not of a choice only prepared, or saved for
/// the next start.
fn held_back(menu: &Menu, row: Row) -> Option<Reason> {
    let which = runs_as(row).filter(|_| !draft::staged(menu, row) && !menu.held.pending(row) && asked_for(menu, row))?;
    match running::standing(which) {
        State::Held(why) if !running::passing(&why) => {
            let cannot = ["running.why.rt_unsupported", "running.why.reflex_missing"].iter().any(|key| t(key) == why);
            Some(Reason { text: why, cannot, marked: true })
        }
        _ => None,
    }
}

/// How the engine says the part of it a row is about stands now; empty with nothing to say.
pub(super) fn standing(id: SettingId) -> String {
    use SettingId as S;
    match id {
        S::Upscaler | S::UpscaleQuality | S::RayReconstruction | S::RrRaw => scuba_gpu::dlss::status(),
        S::FrameGen | S::StreamlineFg | S::MfgUnlocker => scuba_gpu::dlssfg::status(),
        S::Reflex => scuba_gpu::reflex::status(),
        S::FrameWarp => scuba_gpu::framewarp::status().unwrap_or_default(),
        S::Sharpening | S::SharpenMode => scuba_gpu::sharpen::status(),
        S::DlssNr => scuba_gpu::nr::status(),
        S::NvapiCvv => scuba_gpu::nvapi::status(),
        S::HdrTonemap => scuba_gpu::tonemap::status(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use scuba_ingame_ui::{IdSet, PipelineBase};
    use scuba_settings_core::pipeline::{GpuVendor, NvidiaArch, PipelineIntent, SystemCaps};

    use super::*;

    fn machines() -> [SystemCaps; 5] {
        let rtx = SystemCaps {
            gpu_vendor: GpuVendor::Nvidia,
            nvidia_arch: NvidiaArch::Blackwell50,
            vram_mib: 16_384,
            hags_enabled: true,
            has_streamline_dll: true,
            has_dlssg_dll: true,
            has_mfg_unlocker_dll: true,
            has_xess_fg_dll: true,
            has_dlss5_fp8: true,
            has_dlss5_fp16: true,
            hdr_capable: true,
            vrr_capable: true,
            refresh_hz: Some(144),
        };
        [
            rtx,
            SystemCaps { gpu_vendor: GpuVendor::Amd, nvidia_arch: NvidiaArch::None, ..rtx },
            SystemCaps { nvidia_arch: NvidiaArch::Ampere30, has_mfg_unlocker_dll: false, has_xess_fg_dll: false, has_dlss5_fp16: false, ..rtx },
            SystemCaps { hdr_capable: false, has_streamline_dll: false, has_dlss5_fp8: false, ..rtx },
            SystemCaps { hdr_capable: false, has_dlssg_dll: false, has_dlss5_fp8: false, has_dlss5_fp16: false, hags_enabled: false, ..rtx },
        ]
    }

    #[test]
    fn every_reason_the_engine_gives_has_its_words() {
        use scuba_core::i18n::own;
        let axes = [
            (SettingId::Upscaler, 6),
            (SettingId::RayReconstruction, 2),
            (SettingId::FrameGen, 5),
            (SettingId::StreamlineFg, 7),
            (SettingId::Reflex, 4),
            (SettingId::DlssNr, 2),
            (SettingId::DlssNrBuild, 3),
            (SettingId::Hdr, 2),
        ];
        let mut said = std::collections::BTreeSet::new();
        let total: u32 = axes.iter().map(|(_, n)| n).product();
        for caps in machines() {
            let base = PipelineBase { intent: PipelineIntent::default(), caps };
            for mut i in 0..total {
                let mut all = Settings::defaults();
                for (id, n) in axes {
                    all = all.with(id, (i % n) as u16);
                    i /= n;
                }
                let truth = Truth::resolve(&all, &base, &IdSet::default());
                said.extend(truth.warnings().map(|(_, status)| status.reason().to_owned()));
                said.extend(SettingId::ALL.into_iter().filter_map(|id| row_disabled_reason(&all, id)).map(str::to_owned));
            }
        }
        assert!(said.len() > 15, "{said:?}");
        for text in said {
            assert!(own::lookup(&format!("truth.{}", own::slug(&text))).is_some(), "{text}");
        }
    }

    #[test]
    fn another_options_fault_is_told_from_this_pcs() {
        let [rtx, amd, ..] = machines();
        let resolve = |all: &Settings, caps| Truth::resolve(all, &PipelineBase { intent: PipelineIntent::default(), caps }, &IdSet::default());
        let fsr_with_rr = Settings::defaults().with(SettingId::Upscaler, 1).with(SettingId::RayReconstruction, value::ON);
        let why = of_the_engine(SettingId::RayReconstruction, &fsr_with_rr, Some(&resolve(&fsr_with_rr, rtx))).unwrap();
        assert!(!why.cannot && why.marked, "{}", why.text);
        let dlss = Settings::defaults();
        let why = of_the_engine(SettingId::Upscaler, &dlss, Some(&resolve(&dlss, amd))).unwrap();
        assert!(why.cannot && why.marked, "{}", why.text);
        assert!(of_the_engine(SettingId::Upscaler, &dlss, Some(&resolve(&dlss, rtx))).is_none());
    }
}
