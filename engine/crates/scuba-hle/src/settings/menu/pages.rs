//! What the panel shows for the menu as it stands: the header, the side bar, the rows of the category and what the
//! selected one does.

use scuba_gpu::metrics;
use scuba_gpu::overlay::scuba::scene::{Rgb, Scene};
use scuba_gpu::overlay::scuba::theme;
use scuba_gpu::vramzones::Zone;
use scuba_ingame_ui::settings::{Control as Kind, value};
use scuba_ingame_ui::{Settings, Truth, When};

use super::reasons::{self, Reason, standing, why_not};
use super::rows::{self, Notice, PAGES, Row, def_of, group_of};
use super::view::{self, Control, Help, RowView, Shown, Tag, View};
use super::words::{self, about, keys, label, say, t};
use super::{Device, Menu, bench, draft, held, optimize, when_words};
use crate::modules::gameinput::mouse::rebind;

/// More or less of one thing: a slider, which ends at its ends and the mouse drags.
pub(super) fn is_level(row: Row) -> bool {
    match row {
        Row::Engine(id) => id.spec().control == Kind::Slider || are_amounts(id.spec().options),
        Row::Own(i) => are_amounts(&words::own_words(&scuba_settings_core::own::OWN[i])),
        Row::Notice(notice) => notice == Notice::Volume,
        _ => false,
    }
}

/// Whether `choices` are amounts of one unit, with or without an "Off" below them. A word such as "Default" or "Auto"
/// has no place on a slider, and a few of them are quicker to pick side by side.
fn are_amounts(choices: &[&str]) -> bool {
    let amounts = if choices.first().is_some_and(|first| first.eq_ignore_ascii_case("off")) { &choices[1..] } else { choices };
    let unit = |text: &str| held::amount(text).map(|(_, unit)| unit);
    choices.len() >= 4 && unit(amounts[0]).is_some() && amounts.iter().all(|text| unit(text) == unit(amounts[0]))
}

/// Where the value of a level is among its `choices`, counted from the first one; between two of them for a number in
/// the file that is none of them. `None` for one that says no amount.
pub(super) fn level_at(menu: &Menu, row: Row, choices: &[u16]) -> Option<f32> {
    let loose = draft::loose_text(menu, row);
    let v = draft::chosen(menu, row).filter(|_| loose.is_none());
    if let Some(at) = v.and_then(|v| choices.iter().position(|c| *c == v)) {
        return Some(at as f32);
    }
    let amount = |text: &str| held::amount(text).map(|(amount, _)| amount);
    let now = amount(&loose.unwrap_or_else(|| menu.held.text(row, v)))?;
    let marks: Vec<(usize, f64)> = choices.iter().enumerate().filter_map(|(i, &c)| Some((i, amount(&menu.held.text(row, Some(c)))?))).collect();
    let (&(first, least), &(last, most)) = (marks.first()?, marks.last()?);
    if now <= least || now >= most {
        return Some(if now <= least { first } else { last } as f32);
    }
    marks.windows(2).find(|two| now < two[1].1).map(|two| two[0].0 as f32 + ((now - two[0].1) / (two[1].1 - two[0].1)) as f32)
}

fn is_switch(menu: &Menu, row: Row) -> bool {
    match row {
        Row::Engine(id) => id.spec().control == Kind::Toggle,
        Row::Own(i) => matches!(scuba_settings_core::own::OWN[i].kind, scuba_settings_core::registry::Kind::Bool),
        Row::Notice(_) => menu.held.choices(row).len() == 2,
        _ => false,
    }
}

/// The menu as it stands, drawn.
pub(super) fn scene(menu: &mut Menu) -> Scene {
    // An action that was pressed and has nothing more to do is not shown: the rows have the focus again.
    if menu.bar.is_some_and(|bar| !draft::actions(menu).get(bar).is_some_and(|action| action.usable)) {
        menu.bar = None;
    }
    let list = menu.rows();
    // The list scrolls to the cursor, however it moved; a list that became shorter keeps it inside.
    let at = menu.cursor().min(list.len().saturating_sub(1));
    menu.set_cursor(at);
    let groups: Vec<Option<&'static str>> = if menu.page == rows::Page::Quick {
        (0..list.len()).map(|i| rows::QUICK_GROUPS.iter().find(|(at, _)| *at == i).map(|&(_, key)| t(key))).collect()
    } else {
        list.iter().map(|&row| group(row)).collect()
    };
    let starts: Vec<bool> = groups.iter().map(Option::is_some).collect();
    let top = &mut menu.top[menu.page as usize];
    let (first, count) = view::window(&starts, *top, at);
    *top = first;
    let shown: Vec<Row> = list.iter().skip(first).take(count).copied().collect();
    let prepared = reasons::as_prepared(menu);
    let truth = reasons::truth(menu);
    let all = Standing { settings: prepared, truth };

    let mut view = frame(menu, list.len(), first);
    view.rows = shown
        .iter()
        .enumerate()
        .map(|(slot, &row)| RowView {
            // The first one shown is under the name of its group too, however far up that one starts.
            group: if slot == 0 { groups.iter().take(first + 1).rev().find_map(|group| *group) } else { groups[first + slot] },
            ..row_view(menu, row, first + slot == at && menu.bar.is_none(), &all)
        })
        .collect();
    if let Some(&row) = list.get(at) {
        view.help = help(menu, row, &all);
    }
    let rail_slot = view.rows.iter().position(|row| row.rail.is_some());
    let pills = rail_slot.and_then(|slot| view.rows[slot].rail.as_ref()).map(view::pills).unwrap_or_default();
    let bits = |of: &dyn Fn(usize) -> bool| (0..shown.len()).filter(|&slot| of(slot)).fold(0, |bits, slot| bits | 1 << slot);
    menu.shown = Shown {
        categories: view.categories.len(),
        rows: view.rows.len(),
        buttons: draft::buttons(menu),
        heads: bits(&|slot| view.rows[slot].group.is_some()),
        levels: bits(&|slot| is_level(shown[slot])),
        arrows: bits(&|slot| view.rows[slot].arrows),
        long: bits(&|slot| view::is_long(&view.rows[slot])),
        rail_slot: rail_slot.and_then(|slot| u8::try_from(slot).ok()),
        pills,
        actions: view.actions.len(),
    };
    view::draw(&view, menu.shown)
}

/// The name of the group that starts at `row`, those of the lists the player makes among them.
fn group(row: Row) -> Option<&'static str> {
    match row {
        Row::Medal(0) => Some(t("menu.group.achievements")),
        Row::Tune(optimize::Line::Item(0)) => Some(t("adapt.changes")),
        Row::Bench(bench::Line::Result(0)) => Some(t("bench.results")),
        _ => group_of(row).map(t),
    }
}

/// The engine's values with what is prepared, and what it makes of them on this PC.
struct Standing {
    settings: Settings,
    truth: Option<Truth>,
}

/// The side bar, header, actions and hints: what every category shows.
fn frame(menu: &Menu, total: usize, first: usize) -> View {
    let def = def_of(menu.page);
    let waiting = rows::options().filter(|&row| menu.held.pending(row)).count();
    View {
        live: live(),
        chain: chain(menu),
        pending: (waiting > 0).then(|| format!("{}: {waiting}", t("menu.restart_needed"))),
        categories: PAGES.iter().map(|def| (def.icon, t(def.name), def.page == menu.page, menu.draft.iter().any(|&(row, _)| rows::page_of(row) == Some(def.page)))).collect(),
        apply_key: match menu.device {
            Device::Pad => face(view::SQUARE, "X"),
            Device::Keyboard => t("menu.key.space"),
            Device::Mouse => "",
        },
        title: t(def.name),
        about_title: t(def.about),
        total,
        selected: menu.bar.is_none().then(|| menu.cursor()),
        first,
        actions: draft::actions(menu),
        action: menu.bar,
        in_side: menu.side,
        note: menu.note.clone(),
        hints: hints(menu),
        dialog: draft::dialog_view(menu),
        ..View::default()
    }
}

/// The last second as it was measured, and the card's memory now. The rate is of the frames that reach the screen; with
/// frame generation the game's own are beside it.
fn live() -> Vec<(&'static str, String, Rgb)> {
    let shown = metrics::generation().filter(|_| scuba_gpu::dlssfg::generating().is_some());
    let mut out = match (metrics::last_second(), shown.and_then(|g| Some((g, g.shown_fps?)))) {
        (_, Some((g, fps))) => {
            let times = g.multiplier.map_or_else(String::new, |times| format!("  \u{00D7}{times:.1}"));
            vec![("FPS", format!("{fps:.0}"), theme::WHITE), (t("perf.rendered"), format!("{:.0}{times}", g.real_fps), theme::GREEN)]
        }
        (Some(second), None) => vec![("FPS", format!("{:.0}", second.fps), theme::WHITE), ("ms", format!("{:.1}", second.ms), theme::WHITE)],
        (None, None) => vec![("FPS", t("perf.no_data").to_owned(), theme::DIM)],
    };
    let vram = metrics::vram();
    let colour = match metrics::zone_of(vram).0 {
        Zone::Critical => theme::RED,
        Zone::Recycle | Zone::Reduce => theme::AMBER,
        _ => theme::WHITE,
    };
    let gb = |bytes: u64| bytes as f64 / f64::from(1 << 30);
    if let Some((used, budget)) = vram {
        out.push(("VRAM", format!("{:.1} / {:.1} GB", gb(used), gb(budget)), colour));
    }
    out
}

/// How the picture is made this run: the size the scene is drawn at, what upscales it and the size of the output.
fn chain(menu: &Menu) -> Vec<(String, Rgb)> {
    use scuba_gpu::dlss;
    let upscaler = match dlss::effective_upscaler() {
        dlss::DLSS => Some("DLSS"),
        dlss::DLSS_RR => Some("DLSS RR"),
        dlss::FSR => Some("FSR"),
        dlss::XESS => Some("XeSS"),
        dlss::DITTO => Some("DittoSR"),
        _ => None,
    };
    // Only an upscaler of ours tells its sizes.
    let sizes = dlss::dispatched_sizes().filter(|_| upscaler.is_some());
    let (w, h) = sizes.map_or(menu.held.output, |[_, _, w, h]| (w, h));
    let mut out: Vec<(String, Rgb)> = sizes.into_iter().map(|[w, h, ..]| (format!("{w}x{h}"), theme::TEXT)).collect();
    out.extend(upscaler.map(|name| (name.to_owned(), theme::GREEN)));
    if w > 0 {
        out.push((format!("{w}x{h}"), theme::WHITE));
    }
    out
}

/// The keys that work now, of the device the player last used.
fn hints(menu: &Menu) -> Vec<(&'static str, &'static str)> {
    let pad = menu.device == Device::Pad;
    let by = |pad_key: &'static str, key: &'static str| if pad { pad_key } else { key };
    let confirm = by(face(view::CROSS, "A"), "Enter");
    let back = by(face(view::CIRCLE, "B"), "Esc");
    let arrows = "\u{2190} \u{2192}";
    let menu_key = super::super::own::get("menu_key");
    if menu.rebind.is_some() {
        return vec![(t("menu.key.any"), t("menu.hint.bind")), ("Esc", t("menu.hint.cancel")), (t("menu.key.delete"), t("menu.hint.clear"))];
    }
    if bench::is_typing(menu) {
        return vec![("A-Z  0-9", t("menu.hint.type")), ("Enter", t("menu.hint.set")), ("Esc", t("menu.hint.cancel"))];
    }
    if menu.dialog.is_some() {
        return vec![(arrows, t("menu.hint.choose")), (confirm, t("menu.hint.set")), (back, t("menu.hint.cancel"))];
    }
    if menu.device == Device::Mouse {
        return vec![
            (t("menu.key.click"), t("menu.hint.change")),
            (t("menu.key.wheel"), t("menu.hint.move")),
            (t("menu.key.right_click"), t("menu.hint.back")),
            (menu_key, t("menu.hint.close")),
        ];
    }
    if menu.side {
        return vec![("\u{2191} \u{2193}", t("menu.hint.tab")), (confirm, t("menu.hint.open")), (back, t("menu.hint.close"))];
    }
    let mut hints = vec![
        (by(face("L1 R1", "LB RB"), "Tab"), t("menu.hint.tab")),
        (arrows, t("menu.hint.change")),
    ];
    // What applies is on its button.
    let discard = by(face(view::TRIANGLE, "Y"), t("menu.key.backspace"));
    if draft::prepared(menu) > 0 {
        hints.push((discard, t("menu.hint.discard")));
    } else if draft::can_undo(menu) {
        hints.push((discard, t("menu.hint.undo")));
    }
    hints.extend([(back, t("menu.hint.categories")), (by(face("Create + Options", "View + Menu"), menu_key), t("menu.hint.close"))]);
    hints
}

/// The buttons that confirm and go back, and the two that open the menu.
pub(super) fn confirm_face() -> &'static str {
    face(view::CROSS, "A")
}
pub(super) fn back_face() -> &'static str {
    face(view::CIRCLE, "B")
}
pub(super) fn chord_name() -> &'static str {
    face("Create + Options", "View + Menu")
}

/// The name of a pad's button: a PlayStation's while one is connected.
fn face(playstation: &'static str, other: &'static str) -> &'static str {
    if self::playstation() { playstation } else { other }
}

pub(super) fn playstation() -> bool {
    crate::modules::gameinput::playstation_pad() || (cfg!(test) && std::env::var_os("SCUBA_TEST_MENU_PLAYSTATION").is_some())
}

/// The choices of the selected row side by side; none for a level and a switch, which show where they go themselves.
fn rail(menu: &Menu, row: Row, control: Control) -> Option<view::Rail> {
    if menu.held.lock(row).is_some() || !matches!(control, Control::Words | Control::Share(_)) {
        return None;
    }
    let choices = menu.held.choices(row);
    if choices.len() < 2 {
        return None;
    }
    let place = |v: Option<u16>| v.and_then(|v| choices.iter().position(|c| *c == v));
    // A value that is none of the choices is said in the row, and none of them is lit.
    let at = if draft::loose_text(menu, row).is_some() { None } else { place(draft::chosen(menu, row)) };
    Some(view::Rail { items: choices.iter().map(|&v| menu.held.text(row, Some(v))).collect(), at, now: place(menu.held.value(row)) })
}

fn control(menu: &Menu, row: Row, v: Option<u16>) -> Control {
    if is_level(row) {
        let choices = menu.held.choices(row);
        return Control::Level(level_at(menu, row, &choices).unwrap_or(0.0) / choices.len().saturating_sub(1).max(1) as f32);
    }
    if is_switch(menu, row) {
        return Control::Switch(v == Some(value::ON));
    }
    match row {
        Row::Press(_) => Control::Button,
        Row::Medal(i) => menu.held.medal(i).filter(|medal| !medal.unlocked()).map_or(Control::Words, |medal| Control::Share(f32::from(medal.percent) / 100.0)),
        _ => Control::Words,
    }
}

fn row_view(menu: &Menu, row: Row, selected: bool, all: &Standing) -> RowView {
    match row {
        Row::Medal(i) => return medal_view(menu, i),
        Row::Tune(line) => return optimize::row_view(menu, line),
        Row::Bench(line) => return bench::row_view(menu, line),
        _ => {}
    }
    let v = draft::chosen(menu, row);
    let listening = selected && menu.rebind.is_some();
    let value = match row {
        Row::Press(_) => t("menu.value.press_enter").to_owned(),
        _ if listening => t("menu.value.press_key").to_owned(),
        _ => draft::loose_text(menu, row).unwrap_or_else(|| menu.held.text(row, v)),
    };
    let staged = draft::staged(menu, row);
    let locked = menu.held.lock(row).is_some();
    let why = why_not(menu, row, &all.settings, all.truth.as_ref());
    let control = control(menu, row, v);
    RowView {
        label: label(row).to_owned(),
        value,
        // What a row stands for is said once it is selected; before, one without effect is only quiet.
        tag: tag(menu, row, locked, staged, why.as_ref()).filter(|_| selected || !why.as_ref().is_some_and(|why| why.marked && !why.cannot) || staged || locked),
        arrows: false,
        rail: if selected { rail(menu, row, control) } else { None },
        was: staged.then(|| menu.held.text(row, menu.held.value(row))),
        control,
        editing: listening,
        staged,
        quiet: locked || why.is_some_and(|why| why.marked),
        group: None,
    }
}

/// What stands out of a row: fixed, prepared, without effect, or waiting for the next start.
fn tag(menu: &Menu, row: Row, locked: bool, staged: bool, why: Option<&Reason>) -> Option<Tag> {
    if locked {
        return Some((t("menu.badge.locked"), theme::DIM));
    }
    if staged {
        let start = draft::chosen(menu, row).is_some_and(|v| menu.held.timing(row, v) == When::Start);
        return start.then(|| (t("menu.badge.restart"), theme::AMBER));
    }
    match why {
        Some(Reason { cannot: true, marked: true, .. }) => return Some((t("menu.badge.unavailable"), theme::AMBER)),
        Some(Reason { marked: true, .. }) => return Some((t("menu.badge.no_effect"), theme::DIM)),
        _ => {}
    }
    menu.held.pending(row).then(|| (t("menu.badge.pending"), theme::AMBER))
}

fn effect(when: When) -> (String, Rgb) {
    let colour = match when {
        When::Now => theme::GREEN,
        When::Reset => theme::BRIGHT,
        When::Start => theme::AMBER,
    };
    (when_words(when).to_owned(), colour)
}

/// What the selected row does, where it stands and when a change applies.
fn help(menu: &Menu, row: Row, all: &Standing) -> Help {
    match row {
        Row::Medal(i) => return medal_help(menu, i),
        Row::Bind(i) => return bind_help(menu, row, i, all),
        Row::Press(_) => return Help { name: label(row).to_owned(), about: about(row), ..Help::default() },
        Row::Tune(line) => return optimize::help(menu, line),
        Row::Bench(line) => return bench::help(menu, line),
        _ => {}
    }
    let held = &menu.held;
    let mut facts = Vec::new();
    let mut fact = |key: &'static str, value: String, colour| facts.push((t(key).to_owned(), value, colour));
    if held.pending(row) {
        fact("menu.fact.active", held.text(row, held.running(row)), theme::WHITE);
        fact("menu.fact.saved", held.text(row, held.value(row)), theme::AMBER);
    }
    if let Some((words, colour)) = reasons::running_now(menu, row) {
        fact("menu.fact.running", words, colour);
    }
    if let Some(v) = held.default_of(row).filter(|&v| Some(v) != draft::chosen(menu, row)) {
        fact("menu.fact.default", held.text(row, Some(v)), theme::TEXT);
    }
    if let Some(advice) = optimize::advice_for(menu, row) {
        fact("menu.fact.advice", advice, theme::GREEN);
    }
    let lock = held.lock(row);
    let to = draft::chosen(menu, row).unwrap_or(0);
    let reason = lock.map(|lock| (reasons::of_lock(lock), theme::DIM)).or_else(|| {
        let why = why_not(menu, row, &all.settings, all.truth.as_ref())?;
        Some((why.text, if why.cannot { theme::AMBER } else { theme::TEXT }))
    });
    let status = match row {
        Row::Engine(id) => standing(id),
        Row::Notice(_) if !held.achievements.external_mod.as_str().is_empty() => {
            say("menu.status.achievements_mod", &[&held.achievements.external_mod.as_str()])
        }
        _ => String::new(),
    };
    // A bare "No." says less than the value above it.
    let status = Some((status, theme::DIM)).filter(|(text, _)| text.split_whitespace().count() > 1);
    Help {
        name: label(row).to_owned(),
        about: about(row),
        // Under the rows there is no room for a reason and the engine's own words too: these go on the card.
        card: reason.is_some() && status.is_some(),
        facts,
        // Only what is out of the usual: a change that waits for the next start.
        effect: Some(held.timing(row, to)).filter(|when| lock.is_none() && *when == When::Start).map(effect),
        status,
        reason,
        ..Help::default()
    }
}

fn bind_help(menu: &Menu, row: Row, i: usize, all: &Standing) -> Help {
    let action = rebind::binds().get(i).copied().unwrap_or_default();
    let effect = if menu.rebind.is_some() {
        (t("menu.effect.listening").to_owned(), theme::AMBER)
    } else {
        (say("menu.effect.bind", &[&keys(&rebind::default_keys(action))]), theme::GREEN)
    };
    let reason = why_not(menu, row, &all.settings, all.truth.as_ref()).map(|why| (why.text, theme::TEXT));
    Help {
        name: label(row).to_owned(),
        about: about(row),
        effect: Some(effect),
        status: Some((t("menu.effect.controls").to_owned(), theme::DIM)),
        reason,
        ..Help::default()
    }
}

// ---- The achievements ----------------------------------------------------------------

fn medal_view(menu: &Menu, i: usize) -> RowView {
    let Some(medal) = menu.held.medal(i) else { return RowView::default() };
    let masked = medal.masked(menu.held.achievements.settings.hide_secrets);
    let value = match medal.unlocked() {
        true if medal.unlocked_date.as_str().is_empty() => t("menu.choice.unlocked_one").to_owned(),
        true => medal.unlocked_date.as_str().to_owned(),
        false if medal.max_value > 1 && !masked => format!("{} / {}", medal.current_value(), medal.max_value),
        false => t("menu.choice.locked_one").to_owned(),
    };
    RowView {
        label: if masked { t("notice.secret").to_owned() } else { medal.title.as_str().to_owned() },
        value,
        control: control(menu, Row::Medal(i), None),
        quiet: !medal.unlocked(),
        ..RowView::default()
    }
}

fn medal_help(menu: &Menu, i: usize) -> Help {
    let all = &menu.held.achievements;
    let Some(medal) = menu.held.medal(i) else { return Help::default() };
    let masked = medal.masked(all.settings.hide_secrets);
    let tier = words::t(match medal.tier {
        scuba_ingame_ui::AchievementTier::Bronze => "notice.tier.bronze",
        scuba_ingame_ui::AchievementTier::Silver => "notice.tier.silver",
        scuba_ingame_ui::AchievementTier::Gold => "notice.tier.gold",
        scuba_ingame_ui::AchievementTier::Mythic => "notice.tier.mythic",
    });
    let mut facts = vec![
        (t("notice.fact.score").to_owned(), format!("{} G", medal.gamerscore), theme::WHITE),
        (t("notice.fact.tier").to_owned(), tier.to_owned(), theme::TEXT),
        (t("notice.fact.progress").to_owned(), format!("{}%", medal.percent.min(100)), theme::GREEN),
        (t("notice.fact.unlocked").to_owned(), format!("{} / {}", all.unlocked_base, all.total_base), theme::TEXT),
        (t("notice.fact.total").to_owned(), format!("{} / {} G", all.earned_gamerscore, all.total_gamerscore), theme::TEXT),
    ];
    if medal.imported {
        facts.push((t("notice.fact.imported").to_owned(), t("menu.choice.on").to_owned(), theme::DIM));
    }
    Help {
        name: if masked { t("notice.secret").to_owned() } else { medal.title.as_str().to_owned() },
        about: if masked { t("notice.secret.about").to_owned() } else { medal.description.as_str().to_owned() },
        card: true,
        facts,
        ..Help::default()
    }
}

#[cfg(test)]
pub(super) fn text_of(menu: &mut Menu) -> String {
    scene(menu).texts()
}

#[cfg(test)]
pub(super) fn tag_of(menu: &Menu, row: Row) -> Option<&'static str> {
    let all = Standing { settings: reasons::as_prepared(menu), truth: reasons::truth(menu) };
    let why = why_not(menu, row, &all.settings, all.truth.as_ref());
    tag(menu, row, menu.held.lock(row).is_some(), draft::staged(menu, row), why.as_ref()).map(|tag| tag.0)
}

#[cfg(test)]
pub(super) fn go_to(menu: &mut Menu, row: Row) {
    let page = rows::page_of(row).unwrap_or_else(|| panic!("{row:?} is on no page"));
    menu.page = page;
    let at = menu.rows().iter().position(|of| *of == row);
    menu.set_cursor(at.unwrap_or_else(|| panic!("{row:?} is not on {page:?}")));
}
