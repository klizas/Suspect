![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Frequently asked questions

[Steam](#can-i-start-from-steam-or-the-desktop) · [Languages](#how-do-i-change-the-language) · [Saves](#will-i-lose-my-saves-when-i-upgrade) · [Shortcuts](#where-are-the-in-game-controls) · [8 GB cards](#which-performance-profile-should-i-pick-on-an-8-gb-card) · [Updates](#does-the-launcher-update-itself) · [Linux](#can-i-play-on-linux)

## Can I start from Steam or the desktop?

Complete setup and play once from the launcher. For a desktop shortcut, use **Settings → Start without the launcher → Create shortcut**. For Steam, add `VIctory-Suspect-Launcher.exe` as a non-Steam game and put `--play` in **Properties → Launch Options**. Big Picture uses the same shortcut.

When shaders need preparation, the launcher opens to show progress and starts the game afterward. If the Steam overlay causes problems, disable it for that shortcut.

On Linux, the **Play** action of the launcher's applications menu entry starts the game without the launcher window. To add the game to Steam, close Steam, then press **Settings → Start without the launcher → Add to Steam**.

## How do I change the language?

Use the sidebar selector below Discord. The 13 choices are English, Spanish, French, Brazilian Portuguese, Russian, German, Romanian, Arabic, Italian, Turkish, Polish, Simplified Chinese and Japanese. Eleven translations received one review pass after machine translation. For wording corrections, include the screen, language and suggested text.

## Will I lose my saves when I upgrade?

Replacing the v1.0 or v1.0.1 launcher preserves saves, settings and NVIDIA files. Before using the story mode mod menu, choose **Saved Games → Make a copy**. Changes made in the menu can persist in your save.

## Where are the in-game controls?

- **F2** opens **Bogdy Menu** in story mode. On a controller, use **RB + D-pad left**. The menu is on by default in v1.1.0. You can disable it under **Mods**.
- **F9** cycles through compact, advanced, developer and hidden views.
- **F10** (or **View + Menu** on a controller) stages changes before applying them. **Optimize for my PC** suggests settings. **Benchmark** records a 60-second run.

## Which performance profile should I pick on an 8 GB card?

Start with **v1.0.1 as it comes** under **Performance**. It is the default, and our RTX 3070 test PC uses it. If textures load late or the city stutters, try **v1.0.1 + 8 GB optimisations**. It is made for 8 GB cards, and switching to it prepares no shaders again. We have not measured the profiles against each other yet. To compare two on your PC, use **Benchmarks** with the same save and route.

## Does the launcher update itself?

The v1.1.0 launcher downloads its assigned engine. Check [Releases](https://github.com/DKSus17/Suspect/releases) for a new launcher. [Switch engines](INSTALLATION.md#upgrade-or-switch-engines) if you need to return to an earlier build.

## Can I play on Linux?

Yes, with the experimental Linux launcher. Releases are tested on Windows only and include no Linux executable, so you build the launcher from source. It runs the Windows engine through Proton with umu-launcher. Follow [Installation → Linux](INSTALLATION.md#linux). To update it, pull the repository and run the install script again, as the [Linux launcher guide](../launcher/linux/README.md#update) shows. If the game does not start, see [Troubleshooting](TROUBLESHOOTING.md#the-game-will-not-start-on-linux).

---

[← All guides](README.md) &nbsp; · &nbsp; [Troubleshooting →](TROUBLESHOOTING.md)
