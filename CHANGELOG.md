# Changelog

Notable changes in each version. The launcher and the engine have their own version numbers, because an update to one often leaves the other as it is.

## 2.1.26 - 2027-01-02

### Added
- **Doctor Doom** on the Mods page (by FaZeModded): a suit with a moving cape, lightning, flight, portals and Doombots, for Jason. One switch downloads it from its author and sets it up, with the character editor it needs.
- **Modmee Character Editor** on the Mods page (by Modmee): change the body, face, hair and clothes of Jason and Lucia. It opens with F12 or RB + D-pad up, because F5 is a key of Scuba's own.
- **Mods with Scuba Hyperdrive**: the switches on the Mods page now work with it too. While it is on, each mod says whether it is reported to work there, has not been tried yet, or does not work, and why. Those that do not work wait for regular Scuba. VISE takes the place of ViceHook there and is downloaded by itself when a mod needs it. After a game, the page says which mods loaded. Mods keep their settings apart from regular Scuba's. Kerosene, ViceMenu and the mods that need them can be tried there, and Dynamic Weather & Seasons uses a build made for Hyperdrive by scarlettdoppler.

## 2.1.25 - 2027-01-02

### Changed
- **The switch for Scuba Hyperdrive is now beside the PLAY button**, with a note that it is an experimental option and a link to what is different. It asks before the download; after that it turns on and off at once. The switch in Settings stays.

## 2.1.24 - 2027-01-02

### Added
- **Scuba Hyperdrive** (experimental), in Settings: a version of Scuba made for the highest FPS. It runs on a different engine. Turning it on first tells you what will be different, then downloads everything it needs (about 670 MB) and sets it up. DLSS 5 and the WorldSmith trainer (worldsmith by worldsmithh) are included, each with its own switch. You need a controller. Scuba's own graphics settings, F10 menu, Discord status and mod switches do not apply while it is on.
- **Saved games carry over by themselves** between regular Scuba and Hyperdrive, in both directions, before each start. If you played on in both, you see the mission and time of each save and choose which to go on with. The other one stays in Saved games, and every change is backed up first.

## 2.1.23 - 2027-01-02

Includes engine 2.0.16.

### Added
- **Remove completely**, for each mod that was set up: turns it off and deletes its download, its settings, and the logs, data and folders it made, in every installed engine version. It asks first, and says what cannot be undone, what else turns off and what stays. Your own files, other mods, Custom Radio's music, copies of your saved games, your boats and your RIP Advisor account stay. Turning a mod off still keeps its settings. This takes the place of "Remove its file".
- **Bigger Wallet** says what to do in the game before you turn it off or remove it, because the game otherwise cuts your cash to $20,000.

### Fixed
- **Apps of mods on the phone in the game**, such as Wallet and GRUDGE: the engine replaces one of the game's locks with a faster one, and VISE then leaves out its phone apps, notices and pictures. With VISE on, the engine now keeps the game's own lock. Without VISE nothing changes.
- **phone-kit** now says that it adds no app by itself, and which mods do. Wallet and enRAGE VI say that the phone can have a second page of apps, below the last row.

The shader cache is kept.

## 2.1.22 - 2027-01-02

Includes engine 2.0.15.

### Added
- **Switches for mods**, in **Mods**: 109 mods and loaders in eight sections, each with a short description, and a search. All are off until you turn one on.
  - 51 are set up with one click. The launcher downloads the version in its list from the author's own page, checks its SHA-256, puts the files where they belong and turns on what the mod needs, such as VISE or ViceHook. Turning it off takes them out again and keeps its settings.
  - 44 have no download that a program may use. They have a link to their page, or to the modlist where no page of their own was found, and steps to follow. The file you choose is then set up in the same way.
  - The rest are built into Scuba already, or need their own installer. The page says which.
- **Which mods failed**: after each game the launcher reads what the engine, ViceHook and VISE logged. The home page and **Mods** name each mod that did not work, with the reason and the line of the log. After a crash, **Mods** names the ones turned on since the last game that ended well.
- **Mods that conflict**: turning on a mod that cannot be on together with another, such as a second trainer, turns the other one off and says so. Two mods that only share a key or change the same thing get a warning sign with the reason.
- **VIronMan**, an Iron Man suit by ApolloVulpez, is in the list too.
- **Start here**: until a mod is on, the page shows a beginner how it goes and a few good first mods. It lists the one-click mods first, and a mod that failed says what to do and can be set up again.
- **How to use each mod**: a few seconds into your first game with a new mod, a card shows what it does, how to start with it, and its keys and controller buttons. It comes once for each mod. **Game > Mod controls** in the F10 menu shows all of them again, and the launcher has the same under **How to use it**.
- The logs of VISE and the list of mods that are on are in the report for an issue.

### Changed
- **Keys**: mods that would take a key of Scuba's, the game's or another mod's start with another one. For example, VIronMan flies with G instead of F8, Glass Car Screen opens with Y instead of F2, and Kerosene's shortcuts besides F4 are off. Keys you change yourself stay. F6 is DriveView's while that mod is on; F10 frees the mouse then.
- Ctrl+Shift+F12 no longer saves a bug report, and Scuba's F8 no longer answers with Ctrl: mods use both.
- A file of your own in the mods folder is never written over, and a start without mods leaves VISE out too.

The shader cache is kept.

## 2.1.21 - 2027-01-02

Includes engine 2.0.14.

### Added
- **Discord status**, in **Settings**, with a preview of how your profile looks. Choose between:
  - **Official GTA VI**: the name, icon and time played of Discord's own entry for the game, as for any other game. This is what is shown until you choose something else.
  - **Joke**: one of eight, each with its own picture.
  - **Your own**: the title, two lines, a large and a small picture, and whether the time is shown. Drop a picture in, or paste a link to one.
- Discord only shows pictures that are on the internet. One you drop in is uploaded to catbox.moe, where anyone with the link can see it and Scuba cannot delete it. The launcher says so, and asks before the first one.
- **Discord Rich Presence** can be switched off and on in the F10 menu too, under **Game**.

### Fixed
- Discord never showed the game: the engine had no Discord application to show, and the helper needed PowerShell 7. The engine now speaks to the Discord app by itself.

The shader cache is kept.

## 2.1.20 - 2027-01-01

Includes engine 2.0.13.

### Added
- **Odin mode**, in **Settings**: Odin the bernadoodle, with Scuba's dive mask, takes the place of the Aussie. In the launcher that is the start animation, the sidebar, the window's and taskbar's icon, and the icon of desktop shortcuts to the launcher, at once. A shortcut with an icon you chose yourself keeps it. In the game it is the F10 menu, the performance monitor, the screen that prepares the shaders and the window's icon, from the next start. It is off until you turn it on. The program files keep the Aussie.

### Changed
- In the F10 menu, percentages and other amounts are sliders in place of a row of buttons. Drag them, or use left and right on the keyboard or a controller. On the **Controller** page: trigger strength, haptics gain, speaker gain and the sensitivity of both sticks. Elsewhere: the DLSS 5 amounts, Frame Warp reach, draw and view distance, crowd and traffic density, motion blur, mouse sensitivity, and the monitor's size and background. The values to choose from are the same.
- Named choices, and amounts that also have a **Default** or **Auto**, stay side by side.

### Fixed
- The launcher opened in the Lagoon colors, whichever theme was chosen, until something in it was changed. The chosen theme is now there from the start.

The shader cache is kept.

## 2.1.19 - 2027-01-01

Includes engine 2.0.12, unchanged. Only the launcher's window looks different.

### Added
- Six color themes for the launcher, in **Settings**: Lagoon (the look so far), Deep sea, Kelp, Anemone, Sunset and Ink. A theme applies at once and is kept. Play is red in all of them, and the menu in the game is not changed.

### Changed
- The glass in the launcher is redrawn. The sidebar, dialogs, the music box and the "Apply" bar frost what is behind them and bend it at a clear rim, with a fine bright edge that follows the pointer. Before, only the sidebar bent anything.
- Panels, buttons, switches, lists and the Play button lost their shine and heavy edges. Switches and side-by-side choices turn to glass while they are held.
- What is scrolled up fades out before it reaches the window's buttons.
- Windows' settings for less motion, less transparency and more contrast are followed in the new parts too.

## 2.1.18 - 2027-01-01

Includes engine 2.0.12.

### Fixed
- Without HDR, the slider of the game's own brightness screen did nothing: the engine put its Gamma option back to 15 each time, so the logo there could stay invisible in every position. With **Gamma** at 15 the game's slider now decides. Any other value of the option still replaces it. HDR is unchanged.

The shader cache is kept.

## 2.1.17 - 2026-12-31

Includes engine 2.0.11.

### Added
- Near-square screens, such as the inner screen of a Galaxy Z Fold7 that the PC is streamed to (2184x1968, or 1968x2184 when turned). With the resolution on **Same as the monitor**, the game now takes the size and shape of the screen when it starts, without black bars. After folding or turning it, start the game again.

Screens of 16:9, 16:10 and ultrawide shape open as before, and the shader cache is kept.

## 2.1.16 - 2026-12-31

Includes engine 2.0.10.

### Fixed
- Headlights could make curved rings of light on concrete roads and bridges at night. The bumps of that concrete are now read at the detail the picture has, so they look a little softer. Only the shader of that ground is built again; the rest of the shader cache is kept.
- Waves at the shore and in pools ran too fast above 30 FPS. They now keep their speed at any frame rate.

### Added
- A switch for each of the two, on by default: **No headlight rings on roads** and **Small waves at real speed**, in the game menu under Image and in the launcher under Graphics. Both work while you play.

## 2.1.15 - 2026-12-29

Includes engine 2.0.9.

### Fixed
- Shadows from headlights, street lamps and other nearby lights could show grainy black and white specks on and around characters. Nine samples were added up without being averaged, so the result overflowed. Only the two shaders that do this are built again; the rest of the shader cache is kept.

## 2.1.14 - 2026-12-29

The engine is still 2.0.8.

### Added
- Three sets of settings worked out for your card and screen: Smooth, Balanced and Best picture. They are on the first page until you have played, and on the Graphics page after that. Nothing changes until you press Apply or Play.
- RTX 20 and 30: a button on the DLSS page downloads the unofficial MFG Unlocker 1.7.3 from its maker's releases. A file that is not exactly the one checked is refused.

### Fixed
- RTX 40: the launcher said that frame generation above 2x needs the MFG Unlocker. It is built into the engine.

## 2.1.13 - 2026-12-25

The engine is still 2.0.8.

### Fixed
- With DLSS 5 on, lamps and lit signs could come out dull and grey, mostly at night. The DLSS 5 color fix now gives them their brightness and color back. `keep_lights=0` in `scuba-dlss5.ini`, in the mods folder, leaves them as they were.

### Changed
- F2 switches DLSS 5 off and on in the game. It was F7, which also changes to first person. A key you chose yourself stays.

## 2.1.12 - 2026-12-23

Includes engine 2.0.8.

### Added
- Apply. In the game menu and in the launcher a choice waits, with the value in force beside it, until it is applied: Square or X on a controller, Space in the game menu, Ctrl+Enter in the launcher. Triangle or Y discards, and undoes the last ones applied.
- The selected option in the game menu shows its choices side by side, in the order left and right go through them. A switch shows Off and On.
- The game menu names the buttons of a PlayStation controller while one is connected.

### Changed
- The FPS counter begins with the frames that reach the screen. With frame generation the rendered ones come after it, and the compact counter leaves out the processor and the RAM, which are in the advanced one.
- Fewer words in the menus: what a change needs is said only when it is a restart.
- On the launcher's DLSS page the options come first.

## 2.1.11 - 2026-12-23

Includes engine 2.0.7.

### Removed
- The built-in mod menu, with its radio and emotes add-ons. It is also taken out of the engine versions already installed. Mods in the mods folder are not touched.

### Changed
- Names in the menus, documentation and source are the project's own. Credits and licenses are in the notices.

## 2.1.10 - 2026-12-23

Includes engine 2.0.6.

### Fixed
- Flickering grain in some interiors with Ray Reconstruction on. It was left out of single frames where the game draws more than one view.

## 2.1.9 - 2026-12-23

Includes engine 2.0.5.

### Fixed
- Changing the DLSS mode during play could fill the video memory of a 16 GB card, and the game then ran at about 1 FPS until a restart. The old picture memory is now let go before the new is made. If the frames still crawl after a change, the change is made again once by itself.
- Raw reflections stay on after more of these changes, also up to a larger mode when it fits.
- Hair could flash grey or in another color at around 30 FPS.

## 2.1.8 - 2026-12-23

Includes engine 2.0.4.

### Added
- "Use the game's HDR menu", on by default. The brightness, black level and peak set in the game's own menu decide the HDR picture. The engine's tone mapping, HDR brightness and Game HDR options rest meanwhile and keep their values; switch it off to use them again.
- "Steady water and glass", off by default. Keeps the reflections in water and glass from dropping out for single frames with raw reflections on.
- "Road detail in order", off by default. Loads street and building detail in the order the game asked for it, so it shows up sooner at speed. May cost a few FPS.
- `engine/tools/session.py` prints the numbers of a play session, and `docs/OPTIMIZING.md` describes how changes are measured.

### Fixed
- Raw reflections could turn off when the upscaler mode was changed during play, and stay off until the next change.
- With HDR on, the picture could start dim until an HDR setting was changed.

## 2.1.7 - 2026-12-23

The engine is still 2.0.3.

### Changed
- With DLSS 5 on and its model missing, the launcher looks for the model on the PC by itself.

### Fixed
- After an engine update, the launcher said that the DLSS 5 model was missing until the game was started once.
- The warning about the model is shown only when DLSS 5 is on.

## 2.1.6 - 2026-12-23

Includes engine 2.0.3.

### Added
- Ray tracing quality has a new choice, "Crisp, smooth light". It has the reflections of Crisp and the indirect light of the game, which is less grainy in dark places. Crisp is unchanged.

## 2.1.5 - 2026-12-23

Scuba Private is now called **Scuba**. Includes engine 2.0.2.

### Added
- Smooth frame pacing, off by default. It evens out short and long frames when the game cannot reach the frame rate limit, and can be switched during play in the F10 menu under Performance. It rests while frame generation is on.

### Changed
- The new name in the launcher, the in-game menu, the performance monitor and Discord.
- The program to download is now `Scuba-Launcher.exe`. Existing installations update as before and keep their folders, saves, settings, mods, backups and shortcuts.

## 2.1.4 - 2026-12-23

Withdrawn. Its engine was published without a version number, so it could not be installed. Everything in it is part of 2.1.5.

## 2.1.3 - 2026-12-23

### Added
- Go back to an earlier version of the launcher, together with the engine it was used with. The last three are kept.
- The DLSS, frame generation and Reflex files are downloaded from NVIDIA's release page and checked.
- The DLSS 5 model is found in other launchers on the same PC.

### Changed
- A version you went back from is not offered again. The next one is.

## 2.1.2 - 2026-12-23

First public release. Includes engine 2.0.1.

### Added
- Signed updates from GitHub, installed in one click.

### Changed
- The in-game settings menu is drawn as a solid panel, so it costs less while it is open.

## 2.1.1 - 2026-12-23

### Added
- Settings can be brought over from an earlier installation without changing saves.

## 2.1.0 - 2026-12-23

### Added
- Saved games from every compatible launcher on the PC, with mission name and time.
- Copying a save from another launcher.
- Buttons that open the saves, mods and screenshots folders.

## 2.0.0 - 2026-12-22

### Added
- New design for the launcher, the settings menu and the performance monitor.
- Separate folders for each installation, so versions can be used side by side.

## 1.1.0 - 2026-12-22

### Added
- DLSS 5 and frame generation can be switched while playing.
- A new settings menu, made for controllers.

### Fixed
- Commands of some mods that did not run.

## 1.0.0 - 2026-12-22

- First version, with the DLSS 5 color fix.
