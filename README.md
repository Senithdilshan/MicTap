<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" height="96" alt="MicTap icon" />

# MicTap

**A tiny, open-source mic mute toggle & push-to-talk tool - on any hotkey.**

Built for gamers who want to flip their mic on and off instantly, or hold a key to talk, without alt-tabbing out of the game.

[![License: MIT](https://img.shields.io/badge/License-MIT-3ba55d?style=for-the-badge)](LICENSE)
![Windows](https://img.shields.io/badge/Windows-0078D6?style=for-the-badge&logo=windows11&logoColor=white)
![macOS](https://img.shields.io/badge/macOS-000000?style=for-the-badge&logo=apple&logoColor=white)

</div>

---

## Download

<p align="center">
  <a href="https://github.com/Senithdilshan/MicTap/releases/latest"><img src="https://img.shields.io/badge/Download-Windows-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Download for Windows" height="42"></a>
  &nbsp;
  <a href="https://github.com/Senithdilshan/MicTap/releases/latest"><img src="https://img.shields.io/badge/Download-macOS-000000?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS" height="42"></a>
</p>

Grab the installer for your OS from the **[latest release](https://github.com/Senithdilshan/MicTap/releases/latest)**:

| Platform                                                                                                 | File to download             | Notes                                                     |
| -------------------------------------------------------------------------------------------------------- | ---------------------------- | --------------------------------------------------------- |
| ![Windows](https://img.shields.io/badge/Windows_10%2F11-0078D6?logo=windows11&logoColor=white)           | `MicTap_x.x.x_x64-setup.exe` | Run the installer, then MicTap lives in your system tray. |
| ![macOS](https://img.shields.io/badge/macOS-000000?logo=apple&logoColor=white) Intel &amp; Apple Silicon | `MicTap_x.x.x_universal.dmg` | Open the `.dmg`, drag MicTap to Applications.             |

<details>
<summary>First-launch security warnings (the app is unsigned)</summary>

MicTap isn't code-signed (that costs money), so the OS will warn you the first time:

- **Windows:** SmartScreen may say "Windows protected your PC." Click **More info → Run anyway**.
- **macOS:** Right-click the app → **Open** → **Open**, or go to **System Settings → Privacy & Security** and click **Open Anyway**.

</details>

---

## Features

- 🎙️ **Toggle mute** with a global hotkey — works even while you're in a fullscreen game.
- 🎧 **Push-to-talk** — hold a key to be heard, release to go silent.
- 🤫 **Push-to-mute** ("cough button") — the reverse: mic stays live, hold a key to mute.
- ⌨️ **Any hotkey** — bind an F-key, a letter, or a combo like `Ctrl + Shift + M`. Flip on **Mouse buttons as hotkeys** and you can bind a **mouse button** too (middle, side buttons Mouse 4 / Mouse 5, right).
- 🎚️ **Input level** — set how loud your mic is picked up, without digging through Windows sound settings.
- 🎛️ **Pick your mic** — choose exactly which input device MicTap mutes, or just follow the system default.
- 🖥️ **System-wide** — mutes the actual mic device, so every app and game is affected.
- 🧊 **Lightweight** — a native tray app (~a few MB), not an Electron whale. Idles quietly in the tray.
- 🪟🍎 **Cross-platform** — one app for Windows and macOS.
- 🆓 **Open source (MIT)** — free forever, no accounts, no telemetry.

---

## How it works

MicTap runs in your **system tray** (next to the clock). The tray icon shows your mic state at a glance:

- 🟢 **Green mic** — you're **live**.
- 🔴 **Red mic with a slash** — you're **muted**.

**Left-click** the tray icon to open **Settings**, where you can record your hotkeys. **Right-click** for a quick menu (toggle mute / settings / quit).

Closing the settings window just hides it back to the tray — MicTap keeps running and your hotkeys stay active.

### Setting hotkeys

1. Left-click the tray icon to open **Settings**.
2. Click the **Toggle mute** keycap, then press the key(s) you want (e.g. `F1`).
3. Optionally set a **Push-to-talk** binding and choose the hold behaviour.
4. That's it — changes save instantly. Press `Esc` to cancel, `Backspace` to clear.

**To bind a mouse button**, first switch on **Mouse buttons as hotkeys** at the bottom of the window, then record the binding as above and click the button you want. That switch is off by default because it's what starts the low-level input hook — see [Anti-cheat](#anti-cheat--competitive-games).

> 💡 **Tip:** Mouse side buttons (**Mouse 4 / Mouse 5**) make great push-to-talk keys. For keyboard toggles, prefer an **F-key** — a global hotkey is captured system-wide, so binding a plain letter like `V` means that letter fires the mic everywhere while MicTap runs. (The left mouse button can't be bound — it's reserved for clicking.)

### Input level

The **Input level** fader is the same 0-100% mic level Windows exposes in Sound settings, just reachable from the tray. If people say you're too quiet, push it up. MicTap restores your chosen level on launch.

It is a level control, **not** a software amplifier and **not** noise removal — see [Notes & limitations](#notes--limitations).

---

## Building from source

You'll need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) (Node is only used for the Tauri CLI).

```bash
# 1. Install the Tauri CLI (and regenerate icons if you change the logo)
npm install
npm run icons        # optional: regenerates icons into src-tauri/icons

# 2. Run in development
npm run dev

# 3. Build a release installer for your current OS
npm run build
```

The built installer lands in `src-tauri/target/release/bundle/`.

### Tech stack

- **[Tauri v2](https://tauri.app)** (Rust) — tray, windowing, and a tiny webview settings UI using the OS's built-in webview (no bundled Chromium).
- **[`global-shortcut`](https://github.com/tauri-apps/plugins-workspace)** — system-wide keyboard hotkeys with press/release events for push-to-talk.
- **[`rdev`](https://github.com/Narsil/rdev)** — low-level global hook for mouse-button hotkeys (which the keyboard-only shortcut plugin can't provide).
- **Native audio:** Windows Core Audio (WASAPI `IAudioEndpointVolume`); macOS input volume via `osascript`.
- Frontend is plain HTML/CSS/JS — no framework, no build step.

---

## Versioning & releases

MicTap follows [semantic versioning](https://semver.org): `MAJOR.MINOR.PATCH`. Bump **PATCH** for fixes, **MINOR** for new features, **MAJOR** for breaking changes. While pre-1.0 the app is still stabilising.

The version is stored in **one place**, `src-tauri/Cargo.toml` (Tauri and the installers read it from there). To cut a release, bump it, tag to match, and push:

```bash
node tools/bump-version.mjs 0.2.0   # updates Cargo.toml + package.json in sync
git commit -am "Release v0.2.0"
git tag v0.2.0                       # the tag must match the version
git push && git push origin v0.2.0
```

Pushing the tag runs the [Release workflow](.github/workflows/release.yml), which:

1. **Checks the tag matches the app version** and fails the build if they differ (so you can never ship `v0.2.0` with files named `0.1.0`).
2. Builds the Windows and macOS installers on GitHub's runners.
3. Attaches them to a **draft** GitHub Release for you to review and publish.

To test a build without releasing, use **Actions → Release → Run workflow** — a manual run builds the installers but doesn't create a release.

---

## Notes & limitations

- **macOS mute** works by setting the system **input volume to 0** (and restoring it on unmute). This silences the mic system-wide; it isn't the OS "mute" flag, but the result is the same — no one hears you.
- **Windows** mutes the mic you pick in settings. On **System default** it mutes _both_ default roles — the plain default (used by recorders and games) and the default communications device (used by voice apps) — so nothing slips through. If something still records while MicTap says muted, pick your actual device from the **Microphone** dropdown.
- **Mouse buttons** are captured with a low-level input hook, enabled by the **Mouse buttons as hotkeys** switch. On **macOS** this needs Accessibility permission — grant MicTap under **System Settings → Privacy & Security → Accessibility** the first time. Keyboard hotkeys don't need it.
- **No noise removal.** Stripping background noise means processing the live audio stream, which needs a virtual audio driver (how RTX Voice and Krisp work). That's a kernel-level component MicTap deliberately won't ship — it would blow up the install size and is exactly the kind of thing anti-cheat dislikes. Windows' own **Audio enhancements** (Sound settings → your mic → Enhance audio) and the noise suppression built into Discord/OBS handle this better anyway.
- **Input level maxes out at 100%.** There's no software boost above it, for the same reason — real gain requires processing the stream.

### Anti-cheat / competitive games

MicTap never touches games — no injection, no reading game memory, no kernel driver. It only reads your hotkey and mutes the **system mic**, which gives zero gameplay advantage.

- **Keyboard hotkeys are the safe default.** They use the standard `RegisterHotKey` Windows API — the same category as Discord's push-to-talk. With **Mouse buttons as hotkeys** off (the default), **MicTap installs no low-level input hook at all**.
- **Mouse-button hotkeys** need a low-level input hook to see mouse buttons system-wide, so switching them on starts one. It's passive — it never feeds input to a game — but if you play titles with aggressive kernel anti-cheat (e.g. Vanguard) and want the most conservative footprint, leave that switch off.
- The hook can't be uninstalled once started, so if you switch it on and then off again, **restart MicTap** to get back to a fully hook-free process. The settings window tells you when that applies.
- No third-party tool can be *guaranteed* against a kernel anti-cheat, but a mic-mute utility that doesn't touch the game is not what ban systems target.

---

## Contributing

Issues and PRs are welcome. This is a small, focused tool — the goal is to stay lightweight and do one thing well.

## License

[MIT](LICENSE) © 2026 Senith Dilshan
