# Handoff: LumaEast 3.25.0 (branch `dev-3.15`)

Personal fork of ecklf/lg-luma. App ID `com.east.luma`, title "LumaEast", installs beside the
stock Luma. `main` holds the working stage 1 (3.14.0) and the Homebrew feed in `repo/`. This branch
holds all new features; it has **not** been built as an IPK or tested on the TV yet.

## Rules from the owner

- Rendering stays as in the original (4K when the TV gives a 4K drawable).
- Never set it as startup/Home launcher automatically; Home Chooser must always be able to switch
  back to the stock Luma.
- Glasshouse runs on the TV (dashboard port 8080, MQTT bridge): don't touch it, its ports or folders.
- Keep answers short. Personal data (tokens, passwords, IPs) never goes into the repo.

## Setup

Device and network details are not stored in this repository. Home Assistant and NAS details are
entered on the TV through System › Phone setup.

## Done on this branch (desktop-tested)

1. Greetings: Settings › Widgets › Greeting › Style: Classic / Rude. Rude lines and rules ported
   from funnymataleao/luma-webos-launcher 2.2.160 (`src/greetings.rs`, `src/greeting-phrases.md`).
   Weather request now also asks for wind and the temperature 3 hours ago.
2. Appearance: new last sidebar section. Off + 8 colours + 8 gradients (`src/appearance.rs`),
   applied to focus rings, focused buttons and the greeting highlight (toggles). Renderer has a new
   `Draw::DiagonalShape`.
3. Backgrounds: Rotation button cycles Off → At start → At start + every 15 min (random picks).
   Source button (below the gallery): TV / NAS / TV + NAS. Phone upload page: several pictures at
   once (auto-centred) and 4K output; 4K uploads keep `@2x` variants. Storage used / free and last
   load time + source shown below the gallery. Long-press OK menu (use / delete) was already there.
4. NAS over WebDAV (`src/webdav.rs`): PROPFIND listing, random download, prepared into `nas-cache/`
   (keeps 2). Videos from the NAS are **not** implemented.
5. Home Assistant widget (`src/home_assistant.rs`): 1×1 widget, entity picker in Configure, live
   state via WebSocket `subscribe_entities` (tungstenite added to Cargo.toml).
6. System › Phone setup (`src/connections.rs`, `assets/phone-setup/`): QR page for HA URL/token and
   NAS URL/user/password. Secrets are write-only.
7. System › Delete all data, with confirmation.
8. Updater checks `https://raw.githubusercontent.com/eastevan81/lg-luma/main/repo/repo.json` at
   start, every 6 h and with the button.
9. Strings in English and German; other languages show English for the new strings.

Tests: `cargo test --workspace` 522 passed (incl. mock NAS and mock HA worker tests). Smoke tests
weather/translations/startup/markets/brands pass. `tests/smoke.mjs` was updated for the 3-state
rotation button but not re-run yet.

## Status (2026-12-06)

CI (GitHub Actions, run by hand on `dev-3.15`) passed: lint, unit tests, all six smoke
suites and the verified ARM IPK. That IPK and feed were copied into `repo/` and `main` was
fast-forwarded, so the in-app updater and Homebrew feed now offer 3.16.0. 3.15.1 fixed the
Phone setup and Delete all data dialogs (3.15.0 drew neither). 3.15.2 adds: WebDAV subfolder
scan, Settings › Backgrounds › NAS pictures (folder browser, tick folders or pictures, all
pictures view, cached thumbnails), and on the phone page show/hide for secrets plus a Test
button and a ✓/✗ check after Save. The owner confirmed on the TV that NAS pictures show in the
browser and that Rude works once a weather location is set (headline styles need one).
3.15.3 adds greeting styles Nice, Naughty and Random, and on the Backgrounds page Next picture,
Picture fit (Fill, Fit, Stretch; NAS pictures) and Dimming (0 to 100 % of the gradient; between
the ends the plain and shaded pictures are both drawn).

3.16.0 (published to the feed, CI passed, **not TV-tested**):

- Home dock: favorites only (no filler app), centred, 35 px above the bottom, no drawer row peek.
  Switched-on inputs (plugged in and sending a picture) follow as tiles after a divider; with
  inputs the favorites keep the whole tiles that fit and scroll. Input setting Not on Home keeps
  an input in the drawer only. No input pills top-left on Home. Widget grid starts at y 64.
- Appearance: Widget shadow (Off, Soft shadow, Outline, Glow, Glass card), Shadow strength
  (Soft and Glow) and Resolution 1080p / 4K (asks webOS for a 3840×2160 surface on restart;
  the TV may still give 1080p).
- Backgrounds: HDR PNGs with cICP PQ / BT.2020 are tone mapped (`src/hdr.rs`); Lanczos when
  shrinking, Catmull-Rom when enlarging; shuffle bag for TV (`shown_backgrounds`) and NAS
  (`shuffle.txt` in the NAS cache); Type: Pictures / Videos (beta) / Both.
- Videos (experimental, `src/video.rs`): NAS mp4/mkv/mov/webm/m4v are played through
  `luna://com.webos.media` load/play with the NAS login in the URL, and the window clears to
  transparent while one plays. Unverified: the media service permission for a native app, the
  window ID, and looping (a video is not restarted when it ends).
- Naughty lines rewritten (99, flirty, not sexual). Six new input icons: AV receiver, speaker,
  soundbar, headphones, set-top box, projector.

3.16.1 (published to the feed, CI run 16 passed, **not TV-tested**):

- Installed title is now LumaEast (app ID unchanged).
- Home clip reaches the top of the screen, so the greeting and its glow are not cut off. Glow and
  Glass card draw one shape per group of nearby widget content, fitted to the text's real width.
- No input pills in the header on any page. Connected inputs (also Not on Home) are the first
  tiles of the app drawer grid and are navigable there.
- Clock menu: Next background (third entry).
- Settings: thin scroll bar on the right of long pages, fades out 2 s after the last scroll.
- Appearance: colour and gradient swatches have a glass rim. New row Ready NAS pictures
  (Off, 5, 10, 20; default 10): prepared pictures in `nas-cache/pool/` with a `source.txt`
  (hashed folder and login, fit, NAS path); a pick takes one at once and the worker refills one
  at a time between commands, using the shuffle bag.
- NAS line counts pictures, videos and other files (hidden and system files are not counted).
- Fit pictures get black bars instead of a blurred fill.
- Videos: media calls run on their own thread with 15 s timeouts; the picture stays until the
  video plays, then fades out over 1.5 s. A picture with the same name is the start frame
  (prepared into `nas-cache/posters/`, up to 20 kept). Status line: Starting / Playing / Failed
  with the reason. Each step is logged without the URL.

3.17.0 (published to the feed, CI run 18 passed, **not TV-tested**):

- Videos: the status line shows the TV's real error (errorText / errorCode, NAS login removed).
  If Luma's own media call is refused, load/play/unload go through `luna-send -n 1 -a
  com.east.luma` as root (note: the video address with the NAS login is then briefly on that
  process's command line on the TV). AGENTS.md prefers requests from the native process; this
  is a fallback only, as agreed with the owner.
- Background colour (Settings › Appearance): 14 gradient styles (`assets/wallpapers/*.svg`,
  `GRADIENT_STYLES`); the built-in gallery tile and the fallback for a missing picture use the
  chosen style. Uploaded pictures are read before the first frame, so a restart shows the last
  picture instead of the fallback while the worker scans.
- Slideshow (Settings › Appearance rows 50 to 54): after no input for Off/1/2/5/10/15 min
  (default 5), full-screen unshaded pictures every 10 s/20 s/30 s/1 min/5 min (default 20 s),
  Crossfade, Zoom and pan, Slide or Random, corner clock (shifts each minute) and optional name.
  Uses the background source, shuffle bag and ready NAS pictures, pictures only. Any input ends
  it and is not passed on (a key's release too). The picture fit follows Backgrounds › Picture
  fit (no separate Fit/Fill setting).
- Screen saver (`src/screensaver.rs`): on the first slideshow, Luma registers with
  `com.webos.service.tvpower/power/registerScreenSaverRequest` and answers
  `responseScreenSaverRequest` with `ack: false` only while the slideshow runs (true otherwise).
  Falls back to a root `luna-send -a` subscription if refused. Unverified on the TV.

3.17.1 (published to the feed, CI run 20 passed, **not TV-tested**):

- Backgrounds page rebuilt as full-width rows like the other menus, top to bottom: Source,
  Select pictures (was NAS pictures; opens the folder browser), Refresh NAS, Picture fit, Upload,
  Rotation, Next background picture, Gradient, Default colour. The whole page scrolls inside the
  settings clip (`backgrounds_viewport` = `app_settings_viewport`); no fixed top-right buttons.
- Default colour: moved from Appearance to the last row; left and right step through the 14
  gradient styles (dots are the style thumbnails), OK steps on and wraps.
- The info lines (storage, last background, NAS state, kept count, errors) sit on a glass panel.
- Gallery below: uploads (`Target::Background`), then the NAS picture on screen and the kept ones
  (`Target::Cached`, from the worker's `Event::Kept`). Choosing a kept one sends
  `Command::Pick { prefer }`, which takes that picture from the pool. The built-in tile is gone;
  `midnight` stays the default and fallback background.
- Refresh NAS sends a fresh Check. Any full (not partial) scan removes kept pictures whose file is
  gone and forgets chosen folders or pictures that no longer exist; after Refresh a new picture is
  picked, which also restarts the refill.
- Removed: Dimming (`wallpaper_dim`), Type (`background_type`) and all video playback
  (`src/video.rs`, `Event::Video`, start frames, the transparent clear). Old preference keys are
  ignored; `nas-cache/posters` and `shuffle-videos.txt` are deleted at start.

3.17.2 (published to the feed, CI run 23 passed, **not TV-tested**):

- New System switch "Open Luma when the input has no picture" (`POWER_ON_ROW` 20, `Effect::PowerOn`,
  `platform::power_on`). It runs `tv/power-on.sh enable|disable|status` through Homebrew exec. The
  script links itself as `/var/lib/webosbrew/init.d/72-luma-power-on` and runs a watcher
  (systemd-run unit `luma-power-on`, log `/tmp/luma-power-on.log`). At boot and on each power-on
  after off/Suspend it checks for 10 s: if an HDMI input is in front and EIM `getAllInputStatus`
  reports `hdmiSignalExist: false`, it launches Luma. Home Chooser, ARC and CEC are untouched.
- Found on the owner's TV: a cold boot returns to the last physical input (an HDMI input whose
  device was off); Home Chooser deliberately launches nothing then. The stale upstream
  `71-luma-wake` hook (it launched `com.denisefremov.luma`) was removed from the TV by hand.

3.18.0 (in the working tree, not committed, not built as an IPK; 515 tests pass, plus the 2
Windows-only failures):

- Removed Crypto, Stocks and the Home Assistant widget. System and Appearance use grouped pages
  (`Group`, `Subpage::Group`); the sidebar wraps; the header clock is hidden in Settings.
- Favourites bar: last app list cached in `preferences.apps.json`; placeholders match the saved count.
- Power-on check: no 10 s wait after a full boot. Screen saver hold via the root luna route,
  logged to `/tmp/luma-screensaver.log` (check it on the TV).
- Default colour page, slideshow motion/tilt/fill and five random transitions, Appearance › Style
  (Glass, Tonal, Tiles, Minimal, High contrast), 5-day forecast and Notes widgets, girlfriend
  greeting (`src/greeting-phrases-love.md`), phone link on port 8737 (`src/phone_link.rs`,
  `src/web_settings.rs`, `assets/phone-link/`).
- `tests/smoke.mjs` is not yet updated for the new System/Appearance layout.

## Still to do

0. Build 3.18.0 (needs WSL + the webOS SDK, or a CI run with the owner's yes), install it over
   SSH with the owner's OK, then check the screen saver log and the phone link.
1. Test 3.17.2 on the TV: update through Luma, switch on the power-on check, power off and on
   with the AV receiver off and on (read `/tmp/luma-power-on.log` over SSH).
2. Test 3.17.1 on the TV: the new Backgrounds page, Refresh NAS after deleting a folder, choosing a
   kept picture, the default colour dots; also the 3.17.0 slideshow and screen saver hold.
3. Ask the owner before any further push, CI run or publish.

## Building without nix (what worked in a sandbox without static.rust-lang.org)

```sh
pnpm install --frozen-lockfile
pnpm sdk                                  # downloads the webOS NDK from GitHub
# woff2_decompress missing? a fontTools shim works:
#   python3 -c "from fontTools.ttLib import woff2; woff2.decompress(src, dst)"
pnpm assets
# armv7 rust-std unavailable via rustup? Build std from source:
#   put rust-lang/rust `library/` (matching rustc version tag, plus the backtrace submodule)
#   at $(rustc --print sysroot)/lib/rustlib/src/rust/library
export WEBOS_NDK=$PWD/.build/toolchain/arm-webos-linux-gnueabi_sdk-buildroot
export RUSTC_BOOTSTRAP=1 CARGO_UNSTABLE_BUILD_STD=std,panic_unwind
pnpm build
node tools/package.mjs && node tools/repository.mjs && node tools/publish-repo.mjs
```

With a normal setup (`rustup target add armv7-unknown-linux-gnueabi`, or `nix develop`) the two
`build-std` variables are not needed.

Desktop preview/tests need SDL2 (`apt install libsdl2-dev`) and Xvfb.
