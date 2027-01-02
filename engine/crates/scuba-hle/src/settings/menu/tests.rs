use std::path::PathBuf;

use scuba_ingame_ui::OverlayHost;
use scuba_settings_core::own::OWN;
use scuba_settings_core::toml::UnifiedDoc;

use super::pages::{go_to, tag_of, text_of};
use super::rows::{LEFT_OUT, Notice, Press, at_once, own};
use super::*;
use crate::settings::{OverlaySettings, unified_config};

const ENTER: Poll<'static> = Poll { held: CONFIRM, anything: true, keys: &[0x0D], buttons: [false; 5], pointer: None, wheel: 0 };
const NOTHING: Poll<'static> = Poll { held: 0, anything: false, keys: &[], buttons: [false; 5], pointer: None, wheel: 0 };

/// The settings, the file and the menu are the process's, so each of these tests runs in one of its own. `None` in
/// the one that only starts it.
fn alone(test: &str) -> Option<Rig> {
    alone_with(test, "[graphics]\nupscaler = \"dlss\"\n")
}

/// The same with `settings` as the settings file.
fn alone_with(test: &str, settings: &str) -> Option<Rig> {
    const CHILD: &str = "SCUBA_TEST_MENU";
    if std::env::var(CHILD).as_deref() != Ok(test) {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("settings::menu::tests::{test}"), "--nocapture"])
            .env(CHILD, test)
            .env("SCUBA_CONTROLS", "mnk")
            .env("SCUBA_LANGUAGE", "en")
            .env_remove("SCUBA_LOCK_ENV")
            .env_remove("SCUBA_BENCH_PROFILE")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&output.stderr));
        return None;
    }
    scuba_core::i18n::initialize(Some("en"));
    let dir = std::env::temp_dir().join(format!("scuba-menu-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scuba.toml");
    std::fs::write(&file, settings).unwrap();
    unified_config::set_active_path(Some(file.clone()));
    crate::settings::own::start(&UnifiedDoc::parse(&std::fs::read_to_string(&file).unwrap()));
    crate::settings::load(dir.join("settings.ini"));
    follow_keys();
    let mut menu = Menu::at_start();
    menu.open();
    Some(Rig { dir, file, menu })
}

struct Rig {
    dir: PathBuf,
    file: PathBuf,
    menu: Menu,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    fn saved(&self, section: &str, key: &str) -> Option<String> {
        unified_config::flush_unified_writes_sync().unwrap();
        UnifiedDoc::parse(&std::fs::read_to_string(&self.file).unwrap()).get(section, key).and_then(|value| value.scalar_text())
    }

    /// The value the settings file has for `row`, its default where it has none.
    fn in_file(&self, row: Row) -> Option<u16> {
        saved::value_or(&unified_config::canonical_snapshot(&self.file).unwrap(), row, self.menu.held.default_of(row))
    }

    /// Puts the cursor on a line of the recommendations' page.
    fn tune(&mut self, line: optimize::Line) {
        self.menu.page = Page::Optimize;
        let at = self.menu.rows().iter().position(|row| *row == Row::Tune(line));
        self.menu.set_cursor(at.unwrap_or_else(|| panic!("{line:?} is not shown")));
    }

    fn items(&self) -> usize {
        self.menu.rows().iter().filter(|row| matches!(row, Row::Tune(optimize::Line::Item(_)))).count()
    }

    /// A press of `action`, let go again.
    fn tap(&mut self, action: u32) {
        self.menu.poll(&Poll { held: action, anything: true, ..NOTHING });
        self.menu.poll(&NOTHING);
    }

    /// Chooses `v` for `row` as the arrows would, and applies it.
    fn choose(&mut self, row: Row, v: u16) {
        go_to(&mut self.menu, row);
        self.menu.set(row, v);
        self.apply();
    }

    fn apply(&mut self) {
        if draft::prepared(&self.menu) == 0 {
            return;
        }
        self.tap(APPLY);
        while self.menu.dialog.is_some() {
            // "Save for the next start", "Keep it".
            self.tap(CONFIRM);
        }
    }

    /// Reset, everything: only prepared.
    fn reset_everything(&mut self) {
        draft::act(&mut self.menu, 2);
        self.tap(RIGHT);
        self.tap(CONFIRM);
    }

    fn note(&self) -> &str {
        self.menu.note.as_deref().unwrap_or_default()
    }

    fn click(&mut self, at: [f32; 2]) {
        for down in [false, true, false] {
            mouse::step(&mut self.menu, at, [down, false], 0);
        }
        self.menu.show_if_open();
    }

    /// The middle of the row the cursor is on.
    fn slot(&self) -> usize {
        self.menu.cursor() - self.menu.top[self.menu.page as usize]
    }
}

fn engine(id: SettingId) -> Row {
    Row::Engine(id)
}

fn same(saved: &str, token: &str) -> bool {
    let (saved, token) = (saved.trim_end_matches('%'), token.trim_end_matches('%'));
    let on = |text: &str| scuba_settings_core::toml::parse_tolerant_bool(text);
    saved.eq_ignore_ascii_case(token)
        || matches!((saved.parse::<f64>(), token.parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 1e-6)
        || matches!((on(saved), on(token)), (Some(a), Some(b)) if a == b)
}

#[test]
fn every_row_of_the_engine_is_changed_and_saved_under_its_own_key() {
    let Some(mut rig) = alone("every_row_of_the_engine_is_changed_and_saved_under_its_own_key") else { return };
    // Two views of one option, a set of the others, and a switch of this menu.
    const APART: [SettingId; 7] = [
        SettingId::Upscaler,
        SettingId::RayReconstruction,
        SettingId::RrRaw,
        SettingId::FrameWarp,
        SettingId::GraphicsPreset,
        SettingId::RawTweaks,
        SettingId::ControlPreset,
    ];
    rig.choose(engine(SettingId::RawTweaks), value::ON);
    let (mut checked, mut wrong) = (0, Vec::new());
    for id in SettingId::ALL.into_iter().filter(|id| !LEFT_OUT.contains(id) && !APART.contains(id)) {
        let row = engine(id);
        let now = rig.menu.held.value(row);
        let choices = rig.menu.held.choices(row);
        let Some(&v) = choices.iter().rev().find(|&&v| Some(v) != now) else {
            assert_eq!(id, SettingId::RrRtBlend, "{id:?} has nothing to choose");
            continue;
        };
        rig.choose(row, v);
        assert_eq!(OverlaySettings.current(id), Some(v), "{id:?}: {:?}", rig.menu.note);
        assert_eq!(rig.menu.held.value(row), Some(v), "{id:?}");
        let option = id.spec().options[usize::from(v)];
        let (section, key, token) = match (id.canon(), id.game_key()) {
            (Some(canon), _) => (canon.section, canon.key, canon.tokens[usize::from(v)]),
            (None, Some(key)) => {
                let (section, key) = unified_config::game_setting_location(key);
                (section, key, option)
            }
            (None, None) => {
                let key = match id {
                    SettingId::LookSensitivity => "sensitivity",
                    SettingId::InvertY => "invert_y",
                    SettingId::WheelInvert => "wheel_invert",
                    SettingId::VehicleAutoCenter => "vehicle_auto_center",
                    _ => panic!("{id:?} is saved nowhere known"),
                };
                ("controls", key, option)
            }
        };
        let saved = rig.saved(section, key);
        let kept = match (id, saved.as_deref()) {
            // The strength is a key of its own.
            (SettingId::MotionBlur, saved) => saved.is_some_and(|text| same(text, "on") || same(text, token)),
            // An option at its default may have no key.
            (_, None) => token.is_empty() || v == id.spec().default,
            (_, Some(text)) => same(text, token),
        };
        if !kept {
            wrong.push(format!("{id:?}: {saved:?} for {token:?}"));
        }
        // And what a copy of the file is read as.
        let read = rig.in_file(row);
        if !at_once(row) && read != Some(v) {
            wrong.push(format!("{id:?}: read back as {read:?} for {v}"));
        }
        checked += 1;
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(checked > 185, "{checked}");
}

#[test]
fn every_option_of_the_scuba_section_is_changed_and_saved() {
    let Some(mut rig) = alone("every_option_of_the_scuba_section_is_changed_and_saved") else { return };
    for (i, def) in OWN.iter().enumerate() {
        let row = Row::Own(i);
        let words = words::own_words(def);
        assert_eq!(rig.menu.held.value(row).map(|v| words[usize::from(v)]), Some(crate::settings::own::get(def.key)), "{}", def.key);
        // The two keys are of one list and never the same.
        let wished = |word: &str| word != def.default && if def.key == "menu_key" { word == "Insert" } else { word != "F10" };
        let other = words.iter().rposition(|word| wished(word)).unwrap();
        rig.choose(row, u16::try_from(other).unwrap());
        assert_eq!(crate::settings::own::get(def.key), words[other], "{}: {:?}", def.key, rig.menu.note);
        if def.key == "menu_key" {
            assert_eq!(key(), def.number(words[other]).unwrap() as u8);
            rig.choose(row, rig.menu.held.default_of(row).unwrap());
            assert_eq!(rig.saved("scuba", def.key), None, "a default needs no key");
            continue;
        }
        assert_eq!(rig.saved("scuba", def.key).as_deref(), Some(words[other]), "{}", def.key);
    }
}

#[test]
fn choices_wait_until_they_are_applied_together_and_can_be_undone() {
    let Some(mut rig) = alone("choices_wait_until_they_are_applied_together_and_can_be_undone") else { return };
    let (sharpen, detail) = (engine(SettingId::Sharpening), engine(SettingId::TextureDetail));
    go_to(&mut rig.menu, sharpen);
    draft::stage(&mut rig.menu, sharpen, 2);
    draft::stage(&mut rig.menu, detail, 1);
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), OverlaySettings.current(SettingId::TextureDetail)), (Some(0), Some(0)));
    let text = text_of(&mut rig.menu);
    assert!(text.contains("Apply changes (2)") && text.contains("was "), "{text}");

    rig.tap(DISCARD);
    assert!(rig.menu.draft.is_empty());
    assert_eq!(rig.saved("graphics", "sharpening"), None);

    draft::stage(&mut rig.menu, sharpen, 3);
    draft::stage(&mut rig.menu, detail, 1);
    draft::stage(&mut rig.menu, detail, 0);
    assert_eq!(rig.menu.draft, [(sharpen, 3)], "a choice put back is none");
    draft::stage(&mut rig.menu, detail, 2);
    rig.tap(APPLY);
    assert!(rig.menu.dialog.is_none(), "nothing of it waits for a restart");
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), OverlaySettings.current(SettingId::TextureDetail)), (Some(3), Some(2)));
    assert_eq!(rig.saved("graphics", "sharpening").as_deref(), Some("0.3"));

    rig.tap(DISCARD);
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), OverlaySettings.current(SettingId::TextureDetail)), (Some(0), Some(0)));
    assert!(rig.menu.note.as_deref().unwrap().contains("undone: 2"), "{:?}", rig.menu.note);
}

/// What one does with a pad: nothing changes until the button that applies, and one press takes it back.
#[test]
fn nothing_changes_until_it_is_applied_and_one_press_takes_it_back() {
    let Some(mut rig) = alone("nothing_changes_until_it_is_applied_and_one_press_takes_it_back") else { return };
    let (sharpen, blur) = (engine(SettingId::Sharpening), engine(SettingId::DepthOfField));
    go_to(&mut rig.menu, sharpen);
    rig.tap(RIGHT);
    rig.tap(RIGHT);
    let dof = OverlaySettings.current(SettingId::DepthOfField);
    go_to(&mut rig.menu, blur);
    rig.tap(CONFIRM);
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), OverlaySettings.current(SettingId::DepthOfField)), (Some(0), dof), "only prepared");
    assert_eq!((rig.menu.draft.len(), rig.saved("graphics", "sharpening")), (2, None));
    rig.tap(APPLY);
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), rig.saved("graphics", "sharpening").as_deref()), (Some(2), Some("0.2")));
    assert!(rig.menu.open && rig.menu.draft.is_empty() && rig.menu.dialog.is_none() && rig.note().contains("applied: 2"), "{}", rig.note());
    rig.tap(DISCARD);
    assert_eq!((OverlaySettings.current(SettingId::Sharpening), rig.in_file(sharpen)), (Some(0), Some(0)), "both of them");
}

/// The arrows go along the choices as they are shown and stop at the ends; the button goes round.
#[test]
fn the_arrows_go_along_the_choices_as_they_are_shown() {
    let Some(mut rig) = alone("the_arrows_go_along_the_choices_as_they_are_shown") else { return };
    let quality = engine(SettingId::UpscaleQuality);
    go_to(&mut rig.menu, quality);
    let text = text_of(&mut rig.menu);
    assert!(text.contains("Ultra Perf\nPerformance\nBalanced\nQuality\n70%\nUltra Quality\nNative"), "all, from the most frames to the most pixels: {text}");
    let shown = |rig: &Rig| rig.menu.held.text(quality, draft::chosen(&rig.menu, quality));
    assert_eq!(shown(&rig), "Quality");
    rig.tap(LEFT);
    assert_eq!(shown(&rig), "Balanced");
    for _ in 0..9 {
        rig.tap(LEFT);
    }
    assert_eq!(shown(&rig), "Ultra Perf", "the end");
    rig.tap(RIGHT);
    assert_eq!(shown(&rig), "Performance");
    // A click on one of them takes it.
    rig.menu.show();
    let (i, x, w) = rig.menu.shown.pills.iter().find(|&(i, ..)| i == 2).unwrap();
    let y = view::row_middle(rig.menu.shown, rig.slot()) + 40.0;
    rig.click([x + w / 2.0, y]);
    assert_eq!((i, shown(&rig).as_str()), (2, "Balanced"));
    // A switch: left is off, right is on, and again changes nothing.
    let vsync = engine(SettingId::Vsync);
    go_to(&mut rig.menu, vsync);
    rig.tap(RIGHT);
    rig.tap(RIGHT);
    assert_eq!(draft::chosen(&rig.menu, vsync), Some(value::ON));
    rig.tap(CONFIRM);
    assert_eq!(draft::chosen(&rig.menu, vsync), Some(value::OFF));
}

/// A direction held on a level goes on by itself, and nothing is written.
#[test]
fn a_level_held_goes_by_and_waits() {
    let Some(mut rig) = alone("a_level_held_goes_by_and_waits") else { return };
    let sharpen = engine(SettingId::Sharpening);
    go_to(&mut rig.menu, sharpen);
    let held = Poll { held: RIGHT, anything: true, ..NOTHING };
    rig.menu.poll(&held);
    for _ in 0..3 {
        rig.menu.repeat.as_mut().unwrap().next = Instant::now();
        rig.menu.poll(&held);
    }
    rig.menu.poll(&NOTHING);
    assert_eq!((draft::chosen(&rig.menu, sharpen), OverlaySettings.current(SettingId::Sharpening)), (Some(4), Some(0)));
    assert_eq!(rig.saved("graphics", "sharpening"), None);
}

/// What is more or less of one thing is a slider, from the least to the most; names, and amounts with a "Default" or an
/// "Auto" beside them, are picked side by side.
#[test]
fn amounts_are_sliders_from_the_least_to_the_most() {
    let Some(mut rig) = alone("amounts_are_sliders_from_the_least_to_the_most") else { return };
    use SettingId::{DlssNrIntensity, DsHapticsGain, DsSpeakerGain, DsTriggerStrength, FrameGen, LookSensitivity, MotionBlur, Refresh, StreamBudget, UpscaleQuality};
    let sliders = [DsTriggerStrength, DsHapticsGain, DsSpeakerGain, DlssNrIntensity, MotionBlur, LookSensitivity].map(engine);
    let own_sliders = ["left_stick_sensitivity", "right_stick_sensitivity", "crowd_density", "monitor_scale", "neural_rendering_scale"];
    for row in sliders.into_iter().chain(own_sliders.map(|key| own(key).unwrap())) {
        assert!(pages::is_level(row), "{row:?}");
        go_to(&mut rig.menu, row);
        let choices = rig.menu.held.choices(row);
        let (least, most) = (choices[0], choices[choices.len() - 1]);
        rig.menu.show();
        assert_eq!(rig.menu.shown.rail_slot, None, "{row:?}: no buttons under it");
        // To both ends with the mouse.
        for (x, end) in [(view::TRACK[1], most), (view::TRACK[0], least)] {
            let y = view::row_middle(rig.menu.shown, rig.slot());
            rig.click([x, y]);
            assert_eq!(draft::chosen(&rig.menu, row), Some(end), "{row:?}");
        }
        rig.tap(LEFT);
        assert_eq!(draft::chosen(&rig.menu, row), Some(least), "{row:?}: the end");
        rig.tap(RIGHT);
        assert_eq!(draft::chosen(&rig.menu, row), Some(choices[1]), "{row:?}");
        let amount = |v: &u16| held::amount(&rig.menu.held.text(row, Some(*v))).map(|(amount, _)| amount);
        assert!(choices.iter().filter_map(amount).is_sorted(), "{row:?}");
    }
    let picked = [UpscaleQuality, FrameGen, Refresh, StreamBudget].map(engine);
    for row in picked.into_iter().chain(["left_stick_curve", "ds_strength_left", "kept_textures_mb"].map(|key| own(key).unwrap())) {
        assert!(!pages::is_level(row), "{row:?}");
    }
}

/// A number in the file that is none of a slider's places is shown between them, and the arrows go on from there.
#[test]
fn a_slider_at_a_number_of_the_players_own_goes_to_the_next_place() {
    let text = "[display]\nhdr_paper_white = 90\n";
    let Some(mut rig) = alone_with("a_slider_at_a_number_of_the_players_own_goes_to_the_next_place", text) else { return };
    let white = engine(SettingId::HdrPaperWhite);
    for (way, nits) in [(RIGHT, "100 nits"), (LEFT, "80 nits")] {
        go_to(&mut rig.menu, white);
        let choices = rig.menu.held.choices(white);
        assert_eq!((draft::chosen(&rig.menu, white), pages::level_at(&rig.menu, white, &choices)), (None, Some(0.5)));
        rig.tap(way);
        assert_eq!(rig.menu.held.text(white, draft::chosen(&rig.menu, white)), nits);
        rig.tap(DISCARD);
    }
}

/// B goes from the rows to the categories and from there out; the shoulders change the category from both.
#[test]
fn a_pad_goes_through_the_categories_and_out() {
    let Some(mut rig) = alone("a_pad_goes_through_the_categories_and_out") else { return };
    assert_eq!((rig.menu.page, rig.menu.side), (Page::Quick, false));
    rig.tap(NEXT_PAGE);
    assert_eq!((rig.menu.page, rig.menu.side), (PAGES[1].page, false));
    rig.tap(PAD_BACK);
    assert!(rig.menu.side && rig.menu.open);
    rig.tap(DOWN);
    rig.tap(DOWN);
    rig.tap(UP);
    assert_eq!(rig.menu.page, PAGES[2].page);
    rig.tap(CONFIRM);
    assert!(!rig.menu.side);
    let cursor = rig.menu.cursor();
    rig.tap(DOWN);
    assert_eq!(rig.menu.cursor(), cursor + 1);
    rig.tap(PAD_BACK);
    rig.tap(PAD_BACK);
    assert!(!rig.menu.open);
    rig.tap(TOGGLE);
    assert!(rig.menu.open && !rig.menu.side && rig.menu.page == PAGES[2].page, "where it was left");
}

#[test]
fn what_waits_for_a_restart_is_told() {
    let Some(mut rig) = alone("what_waits_for_a_restart_is_told") else { return };
    let row = engine(SettingId::Resolution);
    go_to(&mut rig.menu, row);
    rig.tap(RIGHT);
    assert_eq!(tag_of(&rig.menu, row), Some("Restart"));
    rig.tap(APPLY);
    assert!(rig.menu.dialog.is_none() && rig.note().contains("1 of them start after a restart"), "{}", rig.note());
    assert_eq!(rig.saved("display", "resolution").as_deref(), Some("5120x2160"));
    assert_eq!(tag_of(&rig.menu, row), Some("Next start"));
    let text = text_of(&mut rig.menu);
    assert!(text.contains("Restart to apply: 1") && text.contains("Saved, after a restart"), "{text}");

    let own_row = own("fps_mode").unwrap();
    rig.choose(own_row, 1);
    assert_eq!(tag_of(&rig.menu, own_row), Some("Next start"));
    // Without the camera's hook of a start that wanted it.
    let camera = engine(SettingId::VehicleAutoCenter);
    rig.choose(camera, 1);
    assert!(rig.menu.note.as_deref().unwrap().contains("restart"), "{:?}", rig.menu.note);
    assert_eq!(tag_of(&rig.menu, camera), Some("Next start"));
    rig.choose(camera, 0);
    rig.choose(own_row, 0);
    rig.choose(row, 0);
    for row in [camera, own_row, row] {
        assert_eq!(tag_of(&rig.menu, row), None, "back at what runs");
    }
}

#[test]
fn a_change_of_the_screen_goes_back_unless_it_is_kept() {
    let Some(mut rig) = alone("a_change_of_the_screen_goes_back_unless_it_is_kept") else { return };
    let row = engine(SettingId::Vsync);
    let try_it = |rig: &mut Rig| {
        rig.menu.set(row, value::ON);
        rig.tap(APPLY);
        assert!(matches!(&rig.menu.dialog, Some(draft::Dialog { ask: draft::Ask::Keep { .. }, .. })));
        assert_eq!(OverlaySettings.current(SettingId::Vsync), Some(value::ON), "in force while it is asked");
    };
    go_to(&mut rig.menu, row);
    try_it(&mut rig);
    assert!(!draft::tick(&mut rig.menu, Instant::now()));
    assert!(draft::tick(&mut rig.menu, Instant::now() + draft::KEEP_WITHIN + Duration::from_secs(1)));
    assert_eq!(OverlaySettings.current(SettingId::Vsync), Some(value::OFF));
    try_it(&mut rig);
    rig.tap(CONFIRM);
    assert_eq!((OverlaySettings.current(SettingId::Vsync), rig.menu.note.as_deref()), (Some(value::ON), Some("Kept.")));
    // Closing without an answer is no yes.
    rig.choose(row, value::OFF);
    try_it(&mut rig);
    rig.tap(TOGGLE);
    assert!(!rig.menu.open);
    assert_eq!(OverlaySettings.current(SettingId::Vsync), Some(value::OFF));
}

#[test]
fn closing_with_prepared_changes_asks_first() {
    let Some(mut rig) = alone("closing_with_prepared_changes_asks_first") else { return };
    let row = engine(SettingId::Sharpening);
    go_to(&mut rig.menu, row);
    draft::stage(&mut rig.menu, row, 1);
    rig.tap(BACK);
    assert!(rig.menu.side && rig.menu.dialog.is_none(), "to the categories first");
    rig.tap(BACK);
    assert!(rig.menu.open && text_of(&mut rig.menu).contains("Changes not applied: 1"));
    rig.tap(BACK);
    assert!(rig.menu.open && rig.menu.dialog.is_none(), "keep editing");
    rig.tap(TOGGLE);
    rig.tap(TOGGLE);
    assert!(!rig.menu.open, "the menu's key again leaves them");
    assert_eq!(OverlaySettings.current(SettingId::Sharpening), Some(0));

    rig.tap(TOGGLE);
    assert!(rig.menu.open && rig.menu.draft.is_empty());
    go_to(&mut rig.menu, row);
    draft::stage(&mut rig.menu, row, 1);
    rig.tap(TOGGLE);
    rig.tap(CONFIRM);
    assert!(!rig.menu.open, "apply and close");
    assert_eq!(OverlaySettings.current(SettingId::Sharpening), Some(1));
}

#[test]
fn rows_that_are_one_option_move_together() {
    let Some(mut rig) = alone("rows_that_are_one_option_move_together") else { return };
    use SettingId::{FrameWarp, MotionBlur, MotionBlurScale, RayReconstruction, Reflex, RrRaw, RtQuality, Upscaler};
    let now = |rig: &Rig, id| draft::chosen(&rig.menu, engine(id));
    draft::stage(&mut rig.menu, engine(RayReconstruction), value::ON);
    assert_eq!(now(&rig, Upscaler), Some(value::UPSCALER_DLSS_RR));
    draft::stage(&mut rig.menu, engine(Upscaler), 1);
    assert_eq!(now(&rig, RayReconstruction), Some(value::OFF));
    draft::stage(&mut rig.menu, engine(RayReconstruction), value::ON);
    assert_eq!(now(&rig, RayReconstruction), Some(value::OFF), "not with FSR");
    assert!(rig.menu.note.as_deref().unwrap().contains("DLSS"), "{:?}", rig.menu.note);

    draft::stage(&mut rig.menu, engine(RrRaw), value::ON);
    assert_eq!((now(&rig, Upscaler), now(&rig, RtQuality)), (Some(value::UPSCALER_DLSS_RR), Some(value::RT_CRISP)));
    draft::stage(&mut rig.menu, engine(Upscaler), 0);
    assert_eq!(now(&rig, RrRaw), Some(value::OFF), "raw reflections need Ray Reconstruction");
    draft::stage(&mut rig.menu, engine(RrRaw), value::ON);
    rig.apply();
    for (id, v) in [(Upscaler, value::UPSCALER_DLSS_RR), (RayReconstruction, value::ON), (RrRaw, value::ON), (RtQuality, value::RT_CRISP)] {
        assert_eq!(OverlaySettings.current(id), Some(v), "{id:?}");
    }

    rig.choose(engine(Reflex), 3);
    assert_eq!(OverlaySettings.current(FrameWarp), Some(value::ON));
    assert_eq!(rig.saved("graphics", "latency_mode").as_deref(), Some("frame_warp"));
    rig.choose(engine(FrameWarp), value::OFF);
    assert_eq!(OverlaySettings.current(Reflex), Some(1));
    rig.choose(engine(MotionBlur), 2);
    assert_eq!(OverlaySettings.current(MotionBlurScale), Some(1));
    rig.choose(engine(MotionBlurScale), 5);
    assert_eq!(OverlaySettings.current(MotionBlur), Some(6));
}

#[test]
fn the_mouse_steps_drags_resets_and_presses() {
    let Some(mut rig) = alone("the_mouse_steps_drags_resets_and_presses") else { return };
    let vsync = engine(SettingId::Vsync);
    go_to(&mut rig.menu, vsync);
    rig.menu.show();
    let at = [view::RESET[0], view::row_middle(rig.menu.shown, rig.slot())];
    rig.click(at);
    assert_eq!(rig.menu.draft, [(vsync, value::ON)]);
    rig.click(view::action_middle(rig.menu.shown, 1));
    assert!(rig.menu.draft.is_empty(), "Discard");

    let sharpen = engine(SettingId::Sharpening);
    go_to(&mut rig.menu, sharpen);
    rig.menu.show();
    let y = view::row_middle(rig.menu.shown, rig.slot());
    let track = view::TRACK;
    mouse::step(&mut rig.menu, [track[0], y], [false, false], 0);
    mouse::step(&mut rig.menu, [track[0], y], [true, false], 0);
    mouse::step(&mut rig.menu, [track[1] + 60.0, y + 200.0], [true, false], 0);
    assert_eq!(draft::chosen(&rig.menu, sharpen), Some(10), "past the end is the end");
    mouse::step(&mut rig.menu, [(track[0] + track[1]) / 2.0, y], [true, false], 0);
    mouse::step(&mut rig.menu, [(track[0] + track[1]) / 2.0, y], [false, false], 0);
    assert_eq!((rig.menu.draft.as_slice(), rig.saved("graphics", "sharpening")), (&[(sharpen, 5)][..], None));
    rig.menu.show();
    rig.click([view::RESET[0] + 5.0, y]);
    assert!(rig.menu.draft.is_empty(), "back to the default");

    let row = rig.menu.cursor();
    mouse::step(&mut rig.menu, [track[0], y], [false, false], 0);
    mouse::step(&mut rig.menu, [track[0], y], [false, false], -2);
    assert_eq!(rig.menu.cursor(), row + 2);
    // The right button at the rows goes to the categories, and from there out.
    for down in [true, false, true, false] {
        assert!(rig.menu.open);
        mouse::step(&mut rig.menu, [track[0], y], [false, down], 0);
    }
    assert!(!rig.menu.open);
}

#[test]
fn the_field_of_view_changes_when_it_is_applied() {
    let Some(mut rig) = alone("the_field_of_view_changes_when_it_is_applied") else { return };
    go_to(&mut rig.menu, engine(SettingId::FirstPersonFov));
    rig.tap(RIGHT);
    rig.tap(RIGHT);
    assert_eq!(crate::settings::first_person_fov(), None);
    rig.tap(APPLY);
    assert_eq!(crate::settings::first_person_fov(), Some(61.0));
    let canon = SettingId::FirstPersonFov.canon().unwrap();
    assert_eq!(rig.saved(canon.section, canon.key).as_deref(), Some("61"));
    rig.tap(DISCARD);
    assert_eq!(crate::settings::first_person_fov(), None);
}

#[test]
fn a_new_key_is_waited_for_and_bound() {
    let Some(mut rig) = alone("a_new_key_is_waited_for_and_bound") else { return };
    let at = rebind::binds().iter().position(|key| *key == "horn").unwrap();
    let row = Row::Bind(at);
    let press = |rig: &mut Rig, keys: &'static [u8], buttons: [bool; 5], held: u32| {
        assert!(rig.menu.poll(&Poll { held, anything: true, keys, buttons, ..NOTHING }));
    };
    let begin = |rig: &mut Rig| {
        go_to(&mut rig.menu, row);
        press(rig, &[0x0D], [false; 5], CONFIRM);
        assert!(rig.menu.rebind.is_some());
        press(rig, &[0x0D, b'K'], [false; 5], CONFIRM);
        press(rig, b"K", [false; 5], 0);
        press(rig, b"K", [false; 5], 0);
        assert!(rig.menu.rebind.is_some(), "a key held since before is not the new one");
        rig.menu.poll(&NOTHING);
    };
    begin(&mut rig);
    press(&mut rig, b"K", [false; 5], 0);
    assert_eq!(rebind::keys_of("horn"), [b'K'], "{:?}", rig.menu.note);
    assert!(rig.menu.rebind.is_none());
    assert_eq!(rig.saved("controls.bindings", "horn").as_deref(), Some("K"));
    assert!(text_of(&mut rig.menu).contains("Horn is now on K."));

    begin(&mut rig);
    press(&mut rig, &[], [false, false, false, true, false], 0);
    assert_eq!(rebind::keys_of("horn"), [5], "a side button of the mouse");
    begin(&mut rig);
    press(&mut rig, &[0x74], [false; 5], 0);
    assert_eq!(rebind::keys_of("horn"), [5], "F5 is the engine's");
    begin(&mut rig);
    press(&mut rig, &[0x1B], [false; 5], BACK);
    assert_eq!((rebind::keys_of("horn").as_slice(), rig.menu.open), (&[5][..], true), "Escape leaves it as it was");
    rig.menu.poll(&NOTHING);
    begin(&mut rig);
    press(&mut rig, &[0x2E], [false; 5], 0);
    assert!(rebind::keys_of("horn").is_empty(), "Delete leaves it without one");

    go_to(&mut rig.menu, Row::Press(Press::ResetKeys));
    rig.tap(CONFIRM);
    assert_eq!(crate::modules::gameinput::mouse::profile(), crate::modules::gameinput::mouse::Profile::Modern);
}

#[test]
fn the_keys_of_the_menu_and_the_monitor_are_never_the_same() {
    let Some(mut rig) = alone("the_keys_of_the_menu_and_the_monitor_are_never_the_same") else { return };
    let (menu_key, monitor_key) = (own("menu_key").unwrap(), own("monitor_key").unwrap());
    let word = |row: Row, word: &str| {
        let Row::Own(i) = row else { unreachable!() };
        words::own_words(&OWN[i]).iter().position(|w| *w == word).and_then(|i| u16::try_from(i).ok()).unwrap()
    };
    rig.menu.set(menu_key, word(menu_key, "F9"));
    assert!(rig.menu.draft.is_empty());
    assert!(rig.menu.note.as_deref().unwrap().contains("Monitor key"), "{:?}", rig.menu.note);
    rig.menu.set(monitor_key, word(monitor_key, "F2"));
    rig.menu.set(menu_key, word(menu_key, "F9"));
    rig.apply();
    assert_eq!((key(), scuba_gpu::overlay::perf::key_code()), (0x78, 0x71));
    // Back to the defaults together, though the menu has the monitor's own key now; and where the two are swapped.
    let keys = || (crate::settings::own::get("menu_key"), crate::settings::own::get("monitor_key"));
    rig.reset_everything();
    rig.apply();
    assert_eq!(keys(), ("F10", "F9"));
    for (row, name) in [(monitor_key, "F2"), (menu_key, "F9"), (monitor_key, "F10")] {
        rig.choose(row, word(row, name));
    }
    assert_eq!(keys(), ("F9", "F10"));
    rig.menu.page = Page::Monitor;
    draft::act(&mut rig.menu, 2);
    rig.tap(CONFIRM);
    rig.apply();
    assert_eq!(keys(), ("F10", "F9"));
    // An action of the game's on one of the two defaults keeps both keys as they are.
    for (row, name) in [(monitor_key, "F2"), (menu_key, "F9")] {
        rig.choose(row, word(row, name));
    }
    rebind::bind("horn", Some(0x79)).unwrap();
    rig.reset_everything();
    rig.apply();
    assert_eq!(keys(), ("F9", "F2"));
    // And the pad's way in follows its switch.
    assert!(chord());
    rig.choose(engine(SettingId::PadChord), value::OFF);
    assert!(!chord());
}

#[test]
fn the_titles_achievements_button_opens_them() {
    let Some(mut rig) = alone("the_titles_achievements_button_opens_them") else { return };
    rig.tap(TOGGLE);
    assert!(!rig.menu.open);
    scuba_gpu::overlay::ingame::request_open_achievements();
    assert!(rig.menu.poll(&NOTHING));
    assert_eq!((rig.menu.open, rig.menu.page), (true, Page::Achievements));
    let text = text_of(&mut rig.menu);
    for word in ["Achievements", "Notices", "Position", "Sound volume", "Progress notices", "Hide the secret ones", "Show a sample notice", "List"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    let volume = Row::Notice(Notice::Volume);
    let was = rig.menu.held.value(volume).unwrap();
    go_to(&mut rig.menu, volume);
    rig.tap(RIGHT);
    rig.tap(APPLY);
    assert_eq!(crate::achievements::config().volume, (was as u8 + 1) * 10);
    assert_eq!(rig.saved("achievements", "volume").as_deref(), Some(((was + 1) * 10).to_string().as_str()));
}

#[test]
fn defaults_come_back_prepared_and_a_page_at_a_time() {
    let Some(mut rig) = alone("defaults_come_back_prepared_and_a_page_at_a_time") else { return };
    let (sharpen, exposure) = (engine(SettingId::Sharpening), engine(SettingId::Exposure));
    rig.choose(sharpen, 4);
    rig.choose(exposure, 2);
    go_to(&mut rig.menu, sharpen);
    draft::act(&mut rig.menu, 2);
    rig.tap(CONFIRM);
    assert!(draft::staged(&rig.menu, sharpen) && !draft::staged(&rig.menu, exposure), "{:?}", rig.menu.draft);
    assert_eq!(OverlaySettings.current(SettingId::Sharpening), Some(4), "only prepared");
    rig.tap(DISCARD);
    draft::act(&mut rig.menu, 2);
    rig.tap(RIGHT);
    rig.tap(CONFIRM);
    assert!(draft::staged(&rig.menu, sharpen) && draft::staged(&rig.menu, exposure));
    assert!(!rig.menu.draft.iter().any(|(row, _)| at_once(*row)));
}

/// The game's own fields of these rows are shown while nobody chose a value; the interval's says nothing of what runs.
#[test]
fn rows_that_show_the_games_own_value_go_back_to_no_choice() {
    let Some(mut rig) = alone("rows_that_show_the_games_own_value_go_back_to_no_choice") else { return };
    let (interval, taa) = (engine(SettingId::SyncInterval), engine(SettingId::Taa));
    for (key, own) in [("sync_interval", 2.0), ("taa", 1.0)] {
        crate::settings::state().as_mut().unwrap().opts.iter_mut().find(|o| o.def.key == key).unwrap().title = Some(own);
    }
    rig.menu.held.read();
    let shown = |rig: &Rig| (rig.menu.held.text(interval, rig.menu.held.value(interval)), rig.menu.held.text(taa, rig.menu.held.value(taa)));
    assert_eq!(shown(&rig), ("Default".to_owned(), "Low".to_owned()));
    rig.reset_everything();
    assert_eq!(rig.menu.draft, [(engine(SettingId::Language), 0)], "only the language, which this test chooses");
    rig.tap(DISCARD);

    draft::stage(&mut rig.menu, interval, 1);
    draft::stage(&mut rig.menu, taa, 3);
    rig.apply();
    assert_eq!((rig.saved("display", "sync_interval").as_deref(), rig.saved("graphics", "taa").as_deref()), (Some("1"), Some("2")));
    rig.tap(DISCARD);
    assert_eq!(rig.note(), "Changes undone: 2.");
    assert_eq!((rig.saved("display", "sync_interval"), rig.saved("graphics", "taa")), (None, None), "nobody chose them before");
    assert_eq!(shown(&rig), ("Default".to_owned(), "Low".to_owned()));
}

/// A sharpening of 0.35, which the engine does not take from the file: undone, the picture is as it was and so is the
/// file.
#[test]
fn a_value_the_engine_does_not_take_comes_back_with_what_ran() {
    let text = "[graphics]\nsharpening = 0.35\n";
    let Some(mut rig) = alone_with("a_value_the_engine_does_not_take_comes_back_with_what_ran", text) else { return };
    let sharpen = engine(SettingId::Sharpening);
    assert_eq!((rig.menu.held.value(sharpen), rig.saved("graphics", "sharpening").as_deref()), (Some(0), Some("0.35")));
    rig.choose(sharpen, 8);
    rig.tap(DISCARD);
    assert_eq!((rig.note(), OverlaySettings.current(SettingId::Sharpening)), ("Changes undone: 1.", Some(0)));
    assert_eq!(rig.saved("graphics", "sharpening").as_deref(), Some("0.35"));
}

#[test]
fn a_settings_file_that_is_not_written_is_said() {
    let Some(mut rig) = alone("a_settings_file_that_is_not_written_is_said") else { return };
    const NOT_SAVED: &str = "Could not save scuba.toml. Check access to the file and try again.";
    let (mode, sharpen, native) = (own("fps_mode").unwrap(), engine(SettingId::Sharpening), own("native_wheel").unwrap());
    let read_only = |rig: &Rig, on: bool| {
        let mut access = std::fs::metadata(&rig.file).unwrap().permissions();
        access.set_readonly(on);
        std::fs::set_permissions(&rig.file, access).unwrap();
    };
    read_only(&rig, true);
    for (row, v) in [(mode, 1), (sharpen, 3), (native, 0)] {
        rig.choose(row, v);
        assert_eq!(rig.note(), NOT_SAVED, "{row:?}");
    }
    // "Apply and close" stays open to say it.
    draft::stage(&mut rig.menu, sharpen, 5);
    rig.tap(TOGGLE);
    rig.tap(CONFIRM);
    assert_eq!((rig.menu.open, rig.note()), (true, NOT_SAVED));
    rig.tap(DISCARD);
    assert_eq!(rig.note(), NOT_SAVED, "nor is the way back");
    read_only(&rig, false);
    rig.choose(sharpen, 4);
    assert!(rig.note().contains("applied: 1"), "{}", rig.note());
    assert_eq!((rig.saved("scuba", "fps_mode").as_deref(), rig.saved("graphics", "sharpening").as_deref()), (Some("on"), Some("0.4")));
    // The file of another engine that runs.
    unified_config::refuse_writes(&rig.file);
    rig.choose(mode, 2);
    assert_eq!(rig.note(), NOT_SAVED);
}

#[test]
fn a_ray_tracing_preset_or_an_fps_mode_takes_out_what_a_graphics_preset_left() {
    let Some(mut rig) = alone("a_ray_tracing_preset_or_an_fps_mode_takes_out_what_a_graphics_preset_left") else { return };
    let (preset, tracing, fps) = (engine(SettingId::GraphicsPreset), own("ray_tracing").unwrap(), own("fps_mode").unwrap());
    let (bvh, reflections) = (engine(SettingId::RawBvhQuality), engine(SettingId::ReflectionQuality));
    let off = saved::of_word(tracing, "off").unwrap();
    let (series_x, high_end) = (2, 5);
    rig.choose(preset, high_end);
    assert_eq!((rig.saved("raw_block", "bvh_quality").as_deref(), rig.saved("graphics", "reflection_quality").as_deref()), (Some("ultra+"), Some("ultra")));
    draft::stage(&mut rig.menu, tracing, off);
    draft::stage(&mut rig.menu, fps, 1);
    rig.apply();
    for (section, key) in [("raw_block", "bvh_quality"), ("raw_block", "rt_lod_light_shadows"), ("raw_block", "mirror_quality"), ("graphics", "reflection_quality")] {
        assert_eq!(rig.saved(section, key), None, "{key}");
    }
    assert_eq!(rig.saved("raw_block", "texture_quality").as_deref(), Some("ultra"), "the rest of the preset stays");
    assert_eq!([bvh, reflections].map(|row| rig.menu.held.value(row)), [bvh, reflections].map(|row| rig.menu.held.default_of(row)), "and the rows say so");
    rig.tap(DISCARD);
    assert_eq!(rig.note(), "Changes undone: 2.");
    assert_eq!((rig.saved("raw_block", "bvh_quality").as_deref(), rig.saved("graphics", "reflection_quality").as_deref()), (Some("ultra+"), Some("ultra")), "with what they took out");
    assert_eq!((rig.saved("scuba", "ray_tracing"), rig.saved("scuba", "fps_mode")), (None, None));

    // A field chosen with it, or after it, is the player's.
    draft::stage(&mut rig.menu, bvh, 2);
    draft::stage(&mut rig.menu, tracing, off);
    rig.apply();
    assert_eq!(rig.saved("raw_block", "bvh_quality"), saved::word(bvh, 2).map(str::to_owned));

    // The other way round: a preset that sets those fields leaves nothing for the option to do.
    assert_eq!(crate::settings::own::get("ray_tracing"), "off");
    rig.choose(preset, series_x);
    assert_eq!(crate::settings::own::get("ray_tracing"), "off", "this one sets none of them");
    rig.choose(preset, high_end);
    assert_eq!((crate::settings::own::get("ray_tracing"), rig.saved("scuba", "ray_tracing")), ("full", None));
    assert_eq!(rig.menu.held.value(tracing), rig.menu.held.default_of(tracing));
}

/// A frame limit of 144 and a budget between the steps: what the launcher takes and no choice of the menu's is.
#[test]
fn a_number_that_is_none_of_the_choices_comes_back() {
    use optimize::Line;
    let text = "[display]\nframe_rate = 144\n\n[graphics]\ncard_budget = 7000\n";
    let Some(mut rig) = alone_with("a_number_that_is_none_of_the_choices_comes_back", text) else { return };
    let (limit, budget) = (engine(SettingId::Refresh), engine(SettingId::CardBudget));
    let of_file = |rig: &Rig| [rig.saved("display", "frame_rate"), rig.saved("graphics", "card_budget")].map(Option::unwrap_or_default);
    let shown = |rig: &Rig| [limit, budget].map(|row| rig.menu.held.text(row, rig.menu.held.value(row)));
    assert_eq!(shown(&rig), ["144 FPS", "7000 MB"]);
    rig.tune(Line::Profile);
    for _ in 0..3 {
        rig.tap(RIGHT);
    }
    rig.tune(Line::Keep);
    rig.tap(CONFIRM);
    let ran = stable::ran(&rig.menu, unified_config::canonical_snapshot(&rig.file).unwrap());
    crate::settings::copies::write(&crate::settings::copies::stable_path(&rig.file), &ran).unwrap();
    let others = |rig: &mut Rig| {
        draft::stage(&mut rig.menu, limit, saved::of_word(limit, "60").unwrap());
        draft::stage(&mut rig.menu, budget, saved::of_word(budget, "8192").unwrap());
        rig.apply();
        assert_eq!(of_file(rig), ["60", "8192"]);
    };
    others(&mut rig);
    // Not tried yet: a run with these keeps what it began with.
    let ran = stable::ran(&rig.menu, unified_config::canonical_snapshot(&rig.file).unwrap());
    assert_eq!(ran.get("graphics", "card_budget").and_then(|value| value.scalar_text()).as_deref(), Some("7000"));
    rig.tap(DISCARD);
    assert_eq!((rig.note(), of_file(&rig)), ("Changes undone: 2.", ["144".to_owned(), "7000".to_owned()]));
    assert_eq!(shown(&rig), ["144 FPS", "7000 MB"]);

    others(&mut rig);
    draft::act(&mut rig.menu, 3);
    assert_eq!(rig.note(), "Changes prepared: 2. Review them and apply.");
    assert!(tag_of(&rig.menu, limit).is_some());
    go_to(&mut rig.menu, limit);
    assert!(text_of(&mut rig.menu).contains("\n144\n"), "{}", text_of(&mut rig.menu));
    // Another choice for the same row takes its place.
    draft::stage(&mut rig.menu, limit, saved::of_word(limit, "120").unwrap());
    assert_eq!((draft::prepared(&rig.menu), rig.menu.beside.len()), (2, 1));
    draft::act(&mut rig.menu, 3);
    rig.apply();
    assert_eq!(of_file(&rig), ["144", "7000"]);
    draft::act(&mut rig.menu, 3);
    assert_eq!(rig.note(), "You already have your last stable settings.");

    others(&mut rig);
    rig.tune(Line::StageAll);
    rig.tap(CONFIRM);
    assert_eq!(rig.note(), "Changes prepared: 1. Review them and apply.", "the frame limit is not of a profile");
    rig.apply();
    assert_eq!(of_file(&rig), ["60", "7000"]);
}

/// The console and the memory mode, which a picture mode and a graphics preset write and no row shows.
#[test]
fn what_a_set_wrote_and_no_row_shows_goes_back_too() {
    let Some(mut rig) = alone("what_a_set_wrote_and_no_row_shows_goes_back_too") else { return };
    let (mode, preset) = (own("picture_mode").unwrap(), engine(SettingId::GraphicsPreset));
    let hidden = |rig: &Rig| (rig.saved("meta", "console"), rig.saved("graphics", "low_memory"));
    let ran = stable::ran(&rig.menu, unified_config::canonical_snapshot(&rig.file).unwrap());
    crate::settings::copies::write(&crate::settings::copies::stable_path(&rig.file), &ran).unwrap();

    rig.choose(mode, saved::of_word(mode, "series-s").unwrap());
    assert_eq!(hidden(&rig).0.as_deref(), Some("series-s"));
    rig.reset_everything();
    rig.tap(APPLY);
    assert_eq!(hidden(&rig), (None, None));

    let small = 4;
    rig.choose(preset, small);
    assert_eq!(hidden(&rig), (Some("series-s".to_owned()), Some("on".to_owned())));
    draft::act(&mut rig.menu, 3);
    rig.apply();
    assert_eq!(hidden(&rig), (None, None), "the last stable settings");

    rig.choose(preset, small);
    rig.reset_everything();
    rig.apply();
    assert_eq!(hidden(&rig), (None, None));
    rig.reset_everything();
    // In the PC's language by now.
    assert_eq!(rig.note(), t("menu.note.already_default"), "{:?}", rig.menu.draft);
}

#[test]
fn the_monitors_key_shows_on_its_row_while_the_menu_is_open() {
    let Some(mut rig) = alone("the_monitors_key_shows_on_its_row_while_the_menu_is_open") else { return };
    let row = own("monitor").unwrap();
    go_to(&mut rig.menu, row);
    assert_eq!(rig.menu.held.value(row), Some(0));
    assert!(crate::settings::own::set("monitor", "compact"));
    let rows = rig.menu.rows();
    rig.menu.held.glance(&rows);
    assert_eq!(rig.menu.held.value(row), Some(1));
    rig.choose(row, 0);
    assert_eq!(crate::settings::own::get("monitor"), "off");
}

#[test]
fn a_press_taken_as_a_new_key_does_not_switch_first_person() {
    let Some(_rig) = alone("a_press_taken_as_a_new_key_does_not_switch_first_person") else { return };
    let on = || OverlaySettings.current(SettingId::FirstPerson) == Some(value::ON);
    // The poll that gives the key to an action, and the others of the same press.
    crate::settings::first_person_key(true, true);
    crate::settings::first_person_key(true, false);
    assert!(!on());
    crate::settings::first_person_key(false, false);
    crate::settings::first_person_key(true, false);
    assert!(on(), "the next press is its own");
    crate::settings::first_person_key(true, false);
    assert!(on());
}

#[test]
fn a_fresh_file_is_read_as_the_engine_holds_it() {
    let Some(rig) = alone("a_fresh_file_is_read_as_the_engine_holds_it") else { return };
    // What nobody chose is shown as the engine has it; the file says nothing of it.
    let unsaid = |row: Row| rig.in_file(row).and_then(|v| saved::word(row, v)).is_some_and(|word| word.eq_ignore_ascii_case("default"));
    let differ: Vec<String> = rows::options()
        .filter(|&row| !at_once(row) && rig.menu.held.default_of(row).is_some() && rig.in_file(row) != rig.menu.held.value(row) && !unsaid(row))
        .map(|row| format!("{row:?}: {:?} in the file, {:?} held", rig.in_file(row), rig.menu.held.value(row)))
        .collect();
    assert!(differ.is_empty(), "{differ:?}");
}

/// A set written into the file for the next start is what the rows say is saved, and nothing of it is said to run.
#[test]
fn what_a_picture_mode_writes_is_shown_as_saved() {
    let Some(mut rig) = alone("what_a_picture_mode_writes_is_shown_as_saved") else { return };
    let (upscaler, size) = (engine(SettingId::Upscaler), engine(SettingId::Resolution));
    let mode = own("picture_mode").unwrap();
    rig.choose(mode, saved::of_word(mode, "native-1440p").unwrap());
    assert_eq!((rig.menu.held.value(upscaler), rig.menu.held.running(upscaler)), (Some(value::UPSCALER_OFF), Some(value::UPSCALER_DLSS)));
    assert_eq!(rig.menu.held.text(size, rig.menu.held.value(size)), "2560x1440");
    go_to(&mut rig.menu, upscaler);
    assert_eq!(tag_of(&rig.menu, upscaler), Some("Next start"));
    rig.menu.held.glance(&[upscaler]);
    assert_eq!(rig.menu.held.value(upscaler), Some(value::UPSCALER_OFF), "at each look");
    // One of them changed afterwards is the player's again.
    rig.choose(size, 0);
    assert_eq!((rig.menu.held.value(size), rig.saved("display", "resolution").as_deref()), (Some(0), Some("match_monitor")));
    assert_eq!(rig.menu.held.value(mode), Some(0), "and ends the mode");
}

fn this_pc() -> scuba_gpu::hardware::Hardware {
    scuba_gpu::hardware::Hardware {
        gpu: "NVIDIA GeForce RTX 3070".into(),
        nvidia: true,
        driver: Some("621.47".into()),
        vram: 8018 << 20,
        budget: Some(7250 << 20),
        threads: 12,
        resizable_bar: Some(true),
        ..Default::default()
    }
}

#[test]
fn the_recommendations_are_prepared_and_the_player_applies_them() {
    let Some(mut rig) = alone("the_recommendations_are_prepared_and_the_player_applies_them") else { return };
    use optimize::Line;
    rig.choose(engine(SettingId::Resolution), 10);
    rig.menu.page = Page::Optimize;
    assert_eq!(rig.menu.rows(), [Row::Tune(Line::Profile)], "nothing before this PC is known");
    optimize::pretend(this_pc());
    rig.tune(Line::Profile);
    let text = text_of(&mut rig.menu);
    for word in ["RTX 3070", "Balanced (8 GB)", "1920x1080", "Balanced", "Now and recommended", "Your settings are", "Custom"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    let textures = engine(SettingId::TextureDetail);
    let word = |rig: &Rig, row: Row| saved::word(row, rig.menu.held.value(row).unwrap()).unwrap();
    rig.tune(Line::StageAll);
    rig.tap(CONFIRM);
    assert_eq!((draft::chosen(&rig.menu, textures), OverlaySettings.current(SettingId::TextureDetail)), (Some(1), Some(0)), "only prepared");
    rig.apply();
    for (section, key, value) in [
        ("graphics", "upscaler", "dlss"),
        ("graphics", "upscaler_mode", "balanced"),
        ("graphics", "texture_detail", "1 level down"),
        ("graphics", "latency_mode", "reflex"),
        ("scuba", "ray_tracing", "off"),
        ("scuba", "draw_scale", "60%"),
        ("scuba", "fps_mode", "on"),
    ] {
        assert_eq!(word(&rig, saved::row_of(section, key).unwrap()), value, "{key}");
    }
    assert_eq!(rig.saved("display", "resolution").as_deref(), Some("1920x1080"), "the size is the player's");
    assert_eq!(optimize::current(&rig.menu), "balanced");
    rig.tune(Line::StageAll);
    rig.tap(CONFIRM);
    assert_eq!(rig.menu.note.as_deref(), Some("You already have every value of this profile."));

    // Another profile, one value of it: prepared, and as it was again.
    rig.tune(Line::Profile);
    rig.tap(LEFT);
    rig.tap(LEFT);
    assert!(text_of(&mut rig.menu).contains("Competitive"));
    let reflex = engine(SettingId::Reflex);
    rig.tune(optimize::line_of(&rig.menu, reflex).expect("its latency is offered"));
    rig.tap(CONFIRM);
    assert_eq!(draft::chosen(&rig.menu, reflex), Some(2));
    assert!(text_of(&mut rig.menu).contains("On + Boost"));
    rig.tap(CONFIRM);
    assert!(rig.menu.draft.is_empty(), "{:?}", rig.menu.draft);
    // Said at the option's own row too.
    go_to(&mut rig.menu, textures);
    assert!(text_of(&mut rig.menu).contains("Recommended (Balanced)\n1 level down"));
}

#[test]
fn a_profile_of_the_players_keeps_the_graphics_and_gives_them_back() {
    let Some(mut rig) = alone("a_profile_of_the_players_keeps_the_graphics_and_gives_them_back") else { return };
    use optimize::Line;
    let (sharpen, blur, crowd, size) = (engine(SettingId::Sharpening), engine(SettingId::MotionBlur), own("crowd_density").unwrap(), engine(SettingId::Resolution));
    let half = saved::of_word(crowd, "50%").unwrap();
    for (row, v) in [(sharpen, 4), (blur, 2), (crowd, half)] {
        rig.choose(row, v);
    }
    rig.tune(Line::Profile);
    for _ in 0..3 {
        rig.tap(RIGHT);
    }
    let text = text_of(&mut rig.menu);
    assert!(text.contains("My profile 1") && text.contains("This profile is empty") && rig.items() == 0, "{text}");
    rig.tune(Line::Keep);
    rig.tap(CONFIRM);
    assert_eq!(rig.menu.note.as_deref(), Some("Your settings are kept in My profile 1."));
    let kept = std::fs::read_to_string(rig.dir.join("profiles").join("personal-1.toml")).unwrap();
    assert!(kept.contains("sharpening") && kept.contains("crowd_density = \"50%\"") && kept.contains("[raw_block]"), "{kept}");
    for other in ["resolution", "window_mode", "hdr", "[controls]", "monitor", "language", "menu_key"] {
        assert!(!kept.lines().any(|line| line.starts_with(other)), "{other} is not of a profile: {kept}");
    }

    for (row, v) in [(sharpen, 0), (blur, 0), (size, 10)] {
        rig.choose(row, v);
    }
    // As the file has it, after another opening.
    optimize::look(&mut rig.menu);
    rig.tune(Line::StageAll);
    assert_eq!(rig.items(), 2, "sharpening and motion blur");
    rig.tap(CONFIRM);
    rig.apply();
    assert_eq!([sharpen, blur, crowd, size].map(|row| rig.menu.held.value(row)), [Some(4), Some(2), Some(half), Some(10)]);
    assert_eq!((rig.saved("graphics", "sharpening").as_deref(), rig.items()), (Some("0.4"), 0));
}

#[test]
fn the_stable_settings_are_those_that_ran_and_come_back_prepared() {
    let Some(mut rig) = alone("the_stable_settings_are_those_that_ran_and_come_back_prepared") else { return };
    let (size, sharpen, upscaler) = (engine(SettingId::Resolution), engine(SettingId::Sharpening), engine(SettingId::Upscaler));
    let mode = own("picture_mode").unwrap();
    assert!(!rig.menu.has_stable);
    draft::act(&mut rig.menu, 3);
    assert_eq!(rig.menu.note.as_deref(), Some("There are none yet: they are kept after 5 minutes of play."));

    rig.choose(sharpen, 3);
    rig.choose(size, 10);
    let doc = stable::ran(&rig.menu, unified_config::canonical_snapshot(&rig.file).unwrap());
    let said = |section: &str, key: &str| doc.get(section, key).and_then(|value| value.scalar_text());
    assert_eq!((said("graphics", "sharpening").as_deref(), said("display", "resolution").as_deref()), (Some("0.3"), Some("match_monitor")));
    assert_eq!(said("graphics", "upscaler").as_deref(), Some("dlss"));
    crate::settings::copies::write(&crate::settings::copies::stable_path(&rig.file), &doc).unwrap();

    rig.choose(sharpen, 0);
    rig.choose(mode, saved::of_word(mode, "series-s").unwrap());
    assert_eq!((rig.saved("meta", "console").as_deref(), rig.saved("graphics", "upscaler").as_deref()), (Some("series-s"), Some("off")));
    rig.tap(TOGGLE);
    rig.tap(TOGGLE);
    assert!(rig.menu.open && rig.menu.has_stable);
    draft::act(&mut rig.menu, 3);
    assert_eq!([sharpen, size, upscaler, mode].map(|row| draft::chosen(&rig.menu, row)), [Some(3), Some(0), Some(value::UPSCALER_DLSS), Some(0)]);
    assert_eq!(rig.saved("graphics", "upscaler").as_deref(), Some("off"), "only prepared");
    rig.apply();
    assert_eq!(rig.saved("meta", "console"), None, "the console it ran on");
    assert_eq!((rig.saved("graphics", "upscaler").as_deref(), rig.saved("graphics", "sharpening").as_deref()), (Some("dlss"), Some("0.3")));
    assert_eq!(rig.menu.held.value(size), Some(0));
    draft::act(&mut rig.menu, 3);
    assert_eq!(rig.menu.note.as_deref(), Some("You already have your last stable settings."), "{:?}", rig.menu.draft);
}

#[test]
fn a_run_is_named_started_and_cancelled_from_the_menu() {
    let Some(mut rig) = alone("a_run_is_named_started_and_cancelled_from_the_menu") else { return };
    rig.menu.page = Page::Bench;
    rig.menu.poll(&ENTER);
    assert!(bench::is_typing(&rig.menu));
    for keys in [&b"R"[..], b"U", b"T", b"A"] {
        assert!(rig.menu.poll(&Poll { anything: true, keys, ..NOTHING }));
        rig.menu.poll(&NOTHING);
    }
    rig.menu.poll(&ENTER);
    rig.menu.poll(&NOTHING);
    assert!(!bench::is_typing(&rig.menu) && text_of(&mut rig.menu).contains("Ruta"));

    rig.menu.set_cursor(1);
    rig.tap(CONFIRM);
    assert_eq!(rig.menu.note.as_deref(), Some("The game is not drawing frames now."));
    draft::stage(&mut rig.menu, engine(SettingId::Sharpening), 2);
    rig.tap(CONFIRM);
    assert_eq!(rig.menu.note.as_deref(), Some("Apply or discard the prepared changes first."));
    rig.tap(DISCARD);

    // The menu's key stops a run and does not open the menu.
    let folder = benchmark::folder().unwrap();
    assert_eq!(folder, rig.dir.join("benchmarks"), "beside the title's settings.ini, where the launcher looks");
    rig.tap(TOGGLE);
    assert!(!is_open());
    assert!(benchmark::start(folder, "Ruta".into(), bench::conditions(&rig.menu)));
    rig.menu.poll(&Poll { held: TOGGLE, anything: true, ..NOTHING });
    rig.menu.poll(&NOTHING);
    assert!(!rig.menu.open);
    let end = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        benchmark::take_last()
    });
    assert_eq!(end, Some(Err("bench.cancelled")));
    assert!(!benchmark::folder().unwrap().exists(), "nothing is written");
}

#[test]
fn results_say_what_ran_and_two_are_put_side_by_side() {
    let Some(mut rig) = alone("results_say_what_ran_and_two_are_put_side_by_side") else { return };
    rig.choose(engine(SettingId::Resolution), 10);
    rig.choose(engine(SettingId::TextureDetail), 1);
    let conditions = bench::conditions(&rig.menu);
    let of = |key: &str| conditions.iter().find(|(of, _)| of == key).map(|(_, value)| value.shown());
    assert_eq!(of("profile").as_deref(), Some("custom"));
    assert_eq!(of("fps_limit").as_deref(), Some("unlimited"));
    assert_eq!(of("setting.texture_detail").as_deref(), Some("1 level down"));
    assert_eq!(of("setting.resolution").as_deref(), Some("match_monitor"), "what waits for the next start did not run");
    assert!(of("setting.crowd_density").is_some() && of("setting.monitor").is_none() && of("setting.bvh_quality").is_none());
    for (key, _) in &conditions {
        assert!(!benchmark::name(key).contains('_'), "{key} has no name");
    }

    let two = [(25.0, "Beach"), (20.0, "Beach")].map(|(ms, scene)| benchmark::tests::simulated(ms, scene).0);
    let results: Vec<_> = two.into_iter().zip(["20261217-180409", "20261217-181009"]).map(|(bench, stem)| benchmark::Bench { stem: stem.into(), ..bench }).collect();
    rig.menu.page = Page::Bench;
    bench::pretend(&mut rig.menu, results, false);
    rig.menu.set_cursor(2);
    let text = text_of(&mut rig.menu);
    assert!(text.contains("Beach") && text.contains("1% low") && text.contains("Choose it to compare it (A)."), "{text}");
    rig.tap(CONFIRM);
    rig.tap(DOWN);
    rig.tap(CONFIRM);
    let text = text_of(&mut rig.menu);
    for word in ["A against B", "+25.0 %", "Not the same in both", "One run each proves little"] {
        assert!(text.contains(word), "{word}: {text}");
    }
}

/// An option nobody reads would be a row that does nothing: its name, or its variable's, is in the sources of the
/// engine outside the tables and this menu.
#[test]
fn every_option_of_the_scuba_section_has_a_reader() {
    fn sources(dir: &std::path::Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.path()) {
            let name = entry.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            if entry.is_dir() {
                if name != "menu" && name != "tests" {
                    sources(&entry, out);
                }
            } else if name.ends_with(".rs") && !matches!(name, "own.rs" | "tests.rs" | "contract.rs") {
                let text = std::fs::read_to_string(&entry).unwrap();
                out.push_str(text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default());
            }
        }
    }
    let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut text = String::new();
    for part in ["apps/scuba/src", "crates/scuba-hle/src", "crates/scuba-gpu/src"] {
        sources(&engine.join(part), &mut text);
    }
    let named = |word: &str| text.contains(&format!("\"{word}\""));
    // Read in a loop over their list, the picture mode where it is written.
    let listed = |key: &str| key.starts_with("pad_") || key == scuba_settings_core::own::PICTURE_MODE;
    let unread: Vec<&str> = OWN.iter().filter(|def| !named(def.key) && !def.env.is_some_and(named) && !listed(def.key)).map(|def| def.key).collect();
    assert!(unread.is_empty(), "{unread:?}");
    assert!(text.contains("PAD_KEYS"));
}

/// The pages as pictures, to look at: `SCUBA_TEST_MENU_PICTURES` says where, and `SCUBA_TEST_MENU_LANGUAGE` in
/// which language.
/// Puts a guide of the launcher's where the menu looks for it. In a process of its own alone.
fn guide_of(dir: &std::path::Path, text: &str) -> PathBuf {
    let file = dir.join("guide.txt");
    std::fs::write(&file, text).unwrap();
    // SAFETY: the test's own process, before anything else reads its variables.
    unsafe { std::env::set_var("SCUBA_MOD_GUIDE", &file) };
    dir.join("guide-seen.txt")
}

#[test]
fn a_new_mods_card_comes_once_and_has_the_input_until_it_is_closed() {
    let Some(mut rig) = alone("a_new_mods_card_comes_once_and_has_the_input_until_it_is_closed") else { return };
    let seen = guide_of(&rig.dir, guide::tests::TEXT);
    rig.menu.close_with(0);
    rig.menu.swallow = None;
    assert!(super::is_a_mods(0x75) && !super::is_a_mods(0x76), "F6 is DriveView's");
    let start = Instant::now();
    let at = |s: u64| start + Duration::from_secs(s);
    guide::step(&mut rig.menu, true, at(0));
    guide::step(&mut rig.menu, false, at(3));
    guide::step(&mut rig.menu, true, at(5));
    assert!(!rig.menu.guide.is_shown(), "a loading screen in between: not yet");
    guide::step(&mut rig.menu, true, at(10));
    assert!(rig.menu.guide.is_shown() && is_open() && !seen.exists());
    // What was meant for the game does not close it.
    guide::poll(&mut rig.menu, &NOTHING, CONFIRM);
    assert!(rig.menu.guide.is_shown());
    guide::settle(&mut rig.menu);
    assert!(rig.menu.poll(&ENTER), "the game gets nothing of it");
    rig.menu.poll(&NOTHING);
    assert!(rig.menu.guide.is_shown(), "the second of two");
    rig.tap(RIGHT);
    assert!(rig.menu.guide.is_shown(), "an arrow does not leave the last one");
    rig.tap(LEFT);
    rig.tap(CONFIRM);
    rig.tap(CONFIRM);
    assert!(!rig.menu.guide.is_shown() && !is_open() && !rig.menu.open);
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "vironman\ndriveview\n");
    guide::step(&mut rig.menu, true, at(60));
    assert!(!rig.menu.guide.is_shown(), "once");

    // All of them again from the menu, and back to it.
    rig.menu.open();
    go_to(&mut rig.menu, Row::Press(Press::ModGuide));
    rig.tap(CONFIRM);
    assert!(rig.menu.guide.is_shown());
    rig.tap(BACK);
    assert!(!rig.menu.guide.is_shown() && rig.menu.open && is_open());
    rig.menu.close_with(0);
    assert_eq!(std::fs::read_to_string(&seen).unwrap().lines().count(), 2);
}

#[test]
fn only_what_was_not_shown_is_new() {
    let Some(mut rig) = alone("only_what_was_not_shown_is_new") else { return };
    let seen = guide_of(&rig.dir, guide::tests::TEXT);
    std::fs::write(&seen, "vironman\n").unwrap();
    rig.menu.close_with(0);
    let start = Instant::now();
    guide::step(&mut rig.menu, true, start);
    guide::step(&mut rig.menu, true, start + Duration::from_secs(5));
    guide::settle(&mut rig.menu);
    rig.tap(CONFIRM);
    assert!(!rig.menu.guide.is_shown(), "one card alone");
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "vironman\ndriveview\n");
}

#[test]
fn without_mods_nothing_of_the_guide_is_there() {
    let Some(mut rig) = alone("without_mods_nothing_of_the_guide_is_there") else { return };
    rig.menu.page = Page::Game;
    assert!(!rig.menu.rows().contains(&Row::Press(Press::ModGuide)));
    guide::open_all(&mut rig.menu);
    guide::tick(&mut rig.menu);
    assert!(!rig.menu.guide.is_shown());
}

/// `SCUBA_TEST_MENU_PICTURES`: where the cards of the guide at `SCUBA_MOD_GUIDE` go.
#[test]
#[ignore = "draws to look at"]
fn guide_pictures() {
    let Some(dir) = std::env::var_os("SCUBA_TEST_MENU_PICTURES").map(PathBuf::from) else { return };
    scuba_core::i18n::initialize(Some(&std::env::var("SCUBA_TEST_MENU_LANGUAGE").unwrap_or_else(|_| "en".into())));
    crate::settings::own::start(&UnifiedDoc::new());
    std::fs::create_dir_all(&dir).unwrap();
    for (id, device, scene) in guide::tests::scenes() {
        std::fs::write(dir.join(format!("guide-{id}-{device:?}.png")), scuba_gpu::overlay::scuba::scene::snapshot(&scene, 1.0)).unwrap();
    }
}

#[test]
#[ignore = "writes pictures"]
fn pictures() {
    let Some(dir) = std::env::var_os("SCUBA_TEST_MENU_PICTURES").map(PathBuf::from) else { return };
    let file = std::env::temp_dir().join(format!("scuba-menu-pictures-{}.toml", std::process::id()));
    std::fs::write(&file, "[graphics]\nupscaler = \"dlss\"\n").unwrap();
    scuba_core::i18n::initialize(Some(&std::env::var("SCUBA_TEST_MENU_LANGUAGE").unwrap_or_else(|_| "en".into())));
    unified_config::set_active_path(Some(file.clone()));
    crate::settings::own::start(&UnifiedDoc::new());
    crate::settings::load(file.with_extension("ini"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut menu = Menu::at_start();
    menu.open();
    menu.held.output = (1920, 1080);
    menu.has_stable = true;
    optimize::pretend(this_pc());
    let results = [(25.0, "Vice City"), (20.0, "Vice City"), (22.0, "Playa")].map(|(ms, scene)| benchmark::tests::simulated(ms, scene).0);
    let named = results.into_iter().enumerate().map(|(i, bench)| benchmark::Bench { stem: format!("2026121{i}-180409"), ..bench }).collect();
    bench::pretend(&mut menu, named, true);
    let picture = |menu: &mut Menu, name: &str| {
        let png = scuba_gpu::overlay::scuba::scene::snapshot(&pages::scene(menu), 1.0);
        std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
    };
    for def in &PAGES {
        menu.page = def.page;
        menu.set_cursor(if def.page == Page::Quick { 0 } else { 2 });
        picture(&mut menu, &format!("{:?}", def.page));
    }
    menu.page = Page::Upscaling;
    menu.side = true;
    picture(&mut menu, "categories");
    menu.side = false;
    go_to(&mut menu, engine(SettingId::Resolution));
    menu.step_row(true);
    draft::leave(&mut menu, 0);
    picture(&mut menu, "question");
    menu.dialog = None;
    menu.device = Device::Pad;
    go_to(&mut menu, engine(SettingId::UpscaleQuality));
    menu.step_row(false);
    picture(&mut menu, "prepared");
    go_to(&mut menu, engine(SettingId::DlssNr));
    picture(&mut menu, "switch");
    go_to(&mut menu, engine(SettingId::FirstPersonFov));
    menu.step_row(true);
    picture(&mut menu, "many");
    menu.device = Device::Keyboard;
    menu.bar = Some(0);
    menu.note = Some(t("menu.note.not_saved").to_owned());
    picture(&mut menu, "actions");
    menu.bar = None;
    go_to(&mut menu, engine(SettingId::Sharpening));
    menu.step_row(true);
    picture(&mut menu, "level");
    menu.device = Device::Pad;
    go_to(&mut menu, own("right_stick_sensitivity").unwrap());
    menu.step_row(true);
    picture(&mut menu, "sticks");
    go_to(&mut menu, own("neural_rendering_scale").unwrap());
    menu.step_row(false);
    picture(&mut menu, "neural");
    menu.device = Device::Keyboard;
    menu.page = Page::Optimize;
    menu.set_cursor(0);
    picture(&mut menu, "this-pc");
    menu.page = Page::Bench;
    bench::unmark(&mut menu);
    picture(&mut menu, "result");
    go_to(&mut menu, Row::Bind(4));
    menu.confirm();
    picture(&mut menu, "new-key");
    let _ = std::fs::remove_file(file);
}
