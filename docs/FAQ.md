![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Frequently asked questions

**Windows · NVIDIA Edition v1.2.0** · [Español](GUIA.md#preguntas-frecuentes)

[Upgrade](#how-do-i-upgrade-from-v110) · [First person](#how-do-i-get-back-to-third-person) · [Send logs](#how-do-i-send-a-session-report) · [First launch](#why-is-the-first-launch-taking-so-long) · [CPU cores](#should-i-limit-the-game-to-p-cores) · [FPS](#why-do-the-fps-counters-differ) · [Discord](#what-does-discord-show)

[Steam](#can-i-start-from-steam-or-the-desktop) · [Languages](#how-do-i-change-the-language) · [Saves](#will-i-lose-my-saves-when-i-upgrade) · [Shortcuts](#where-are-the-in-game-controls) · [8 GB cards](#which-performance-profile-should-i-pick-on-an-8-gb-card) · [Updates](#does-the-launcher-update-itself) · [Linux](#can-i-play-on-linux)

## How do I upgrade from v1.1.0?

1. Close the game and the old launcher. Keep the existing engine installed.
2. Run the [v1.2.0 Windows launcher](https://github.com/DKSus17/Suspect/releases/download/v1.2.0/VIctory-Suspect-Launcher.exe).
3. Open **Library → Versions → Check GitHub** and choose **Download engine** for v1.2.0.
4. Check that **In use** appears beside v1.2.0 under **Installed engines**. If you see a beta selected, switch to the stable engine before pressing **Play**.

Already have `VIctory-Suspect-v1.2.0.zip`? Choose **Add local ZIP** and select it without extracting it. [See the Versions screen](media/v1.2.0/versions.png).

## How do I get back to third person?

Close the menus and tap **F7** once during gameplay. SUSPECT has its own first-person toggle, so check it even if the F2 menu says first person is off. To cycle through the regular camera views, hold **Down Arrow** and tap **Space**. These are the default keyboard controls.

## How do I send a session report?

1. Exit the game after the session you want to share. The launcher saves logs automatically.
2. Open **Tools → Diagnostics → Report to share** and select **Create ZIP**. Leave out the memory dump.
3. The reports folder opens automatically. Review the ZIP before sharing it privately with support. Include the approximate time of the issue, what you were doing and whether it happens again.

The report can include several recent sessions. The launcher filters personal paths and names. Keep raw logs, memory dumps, saves and game files out of public posts. For a [public bug report](https://github.com/DKSus17/Suspect/issues/new?template=01-bug-report.yml), describe the steps and your hardware. A file named `crash.txt` can include normal exit records too.

## Why is the first launch taking so long?

The engine prepares shaders and graphics pipelines. Let preparation finish while the counter is moving. Compare performance on a repeat run with the same save and route. If progress stops, include the last visible step and how long it stayed there in your report.

## Should I limit the game to P-cores?

Start with the default CPU affinity and leave Hyper-Threading or SMT enabled if available. When SUSPECT detects suitable performance and efficiency cores, it can use P-cores for gameplay and rendering and E-cores for background work such as decompression. Restricting the whole process to P-cores removes that option. If you test a different setup, change one setting at a time and compare the same route.

## Why do the FPS counters differ?

**Real FPS** in the window title measures frames before Frame Generation. A displayed FPS counter can include generated frames. When reporting low FPS or stutters, include both readings if available, your resolution, DLSS or FSR mode, Frame Generation setting and where it happened. [Check performance and graphics issues](TROUBLESHOOTING.md).

## Can I start from Steam or the desktop?

Complete setup and play once from the launcher. For a desktop shortcut, use **Settings → Start without the launcher → Create shortcut**. For Steam, add `VIctory-Suspect-Launcher.exe` as a non-Steam game and put `--play` in **Properties → Launch Options**. Big Picture uses the same shortcut.

When shaders need preparation, the launcher opens to show progress and starts the game afterward. If the Steam overlay causes problems, disable it for that shortcut.

On Linux, the **Play** action of the launcher's applications menu entry starts the game without the launcher window. To add the game to Steam, close Steam, then press **Settings → Start without the launcher → Add to Steam**.

## How do I change the language?

Open Settings to select a language. The 13 choices are English, Spanish, French, Brazilian Portuguese, Russian, German, Romanian, Arabic, Italian, Turkish, Polish, Simplified Chinese and Japanese. Eleven translations received one review pass after machine translation. For wording corrections, include the screen, language and suggested text.

## Will I lose my saves when I upgrade?

Keep your data folder and make a backup before upgrading. Before using the story mode mod menu, choose **Saved Games → Make a copy**. Changes made in the menu can persist in your save.

## Where are the in-game controls?

- **F2** opens **SUSPECT Menu** in story mode. Enable or disable it in **Mods** before launch.
- **F9** cycles through compact, advanced, developer and hidden views.
- **F10** (or **View + Menu** on a controller) stages changes before applying them. **Optimize for my PC** suggests settings. **Benchmark** records a 60-second run.

## Which performance profile should I pick on an 8 GB card?

Start with the default profile and check memory use in **F9**. If the city stutters or textures arrive late, test one change at a time. Repeat the same route with the same save after the first launch has prepared the cache. [How to compare builds](ROADMAP.md).

## Does the launcher update itself?

Open **Library → Versions → Check GitHub**. Use the launcher update button when an update is available. Engine downloads are separate. [Switch engines](INSTALLATION.md#upgrade-or-switch-engines) to return to a previous installation.

## What does Discord show?

The integration can show that you are playing. With SUSPECT Menu loaded, it can also show the character, travel mode, approximate in-game district and wanted stars, if available. Its text follows the Windows language where supported.

For Rich Presence, open Discord Desktop, allow activity sharing and make sure Windows can find PowerShell 7 as `pwsh.exe` on `PATH`. The game works without Rich Presence.

Choose **Settings → Game → Show on Discord → Off** before playing to disable the SUSPECT integration. Discord also has its own activity detection and sharing controls. [See the privacy switch](media/v1.2.0/discord.png).

## Does the FSR provider change DLSS?

Changing the FSR provider leaves DLSS unchanged. **Official FSR** is the default. The optional **FSR 4 INT8** provider is an unsigned and uncertified modification from fsr4xyz. [Review the limitations and rollback instructions](COMPATIBILITY.md#fsr-providers).

## Can I play on Linux?

Yes, with the experimental Linux launcher. Releases are tested on Windows only and include no Linux executable, so you build the launcher from source. It runs the Windows engine through Proton with umu-launcher. Follow [Installation → Linux](INSTALLATION.md#linux). To update it, pull the repository and run the install script again, as the [Linux launcher guide](../launcher/linux/README.md#update) shows. If the game does not start, see [Troubleshooting](TROUBLESHOOTING.md#the-game-will-not-start-on-linux).

---

[All guides](README.md) · [Español](GUIA.md#preguntas-frecuentes) · [Troubleshooting](TROUBLESHOOTING.md)
