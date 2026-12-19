![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Troubleshooting

[Startup](#the-launcher-will-not-open) · [Downloads](#the-engine-download-failed) · [Play](#play-is-unavailable-or-the-wrong-version-starts) · [Image quality](#dlss-is-unavailable-or-the-picture-looks-blurry) · [FPS](#the-fps-counters-disagree) · [Mods](#a-problem-started-after-enabling-mods) · [Linux start](#the-game-will-not-start-on-linux) · [Linux lost device](#the-graphics-device-was-lost-on-linux) · [Linux logs](#where-are-the-logs-on-linux) · [Get help](#still-stuck)

## The launcher will not open

- If Windows reports a missing `vcruntime140.dll` or `msvcp140.dll`, install the [Microsoft Visual C++ x64 redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe).
- If the window never appears on Windows 10, check the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
- The executables are unsigned. Check the [release checksum](INSTALLATION.md#choose-your-download). Keep security software enabled.

## The engine download failed

Download the engine ZIP for your launcher version from [Releases](https://github.com/DKSus17/Suspect/releases). In **Versions → Add local ZIP**, choose the unopened archive. For v1.0.1 the filename is `VIctory-Suspect-v1.0.1.zip`. A source ZIP does not contain an installable engine.

## Play is unavailable or the wrong version starts

Check **Settings → Game folder** for the folder containing `game_scarlett_master.exe`. Review missing files under **Before you play**. Under **Versions**, confirm the desired engine has the **In use** label.

## DLSS is unavailable or the picture looks blurry

Check **F10 → NVIDIA and upscaling → Upscaler**. GTX 16 series cards use FSR. On RTX, close the game and check the [NVIDIA files](INSTALLATION.md#windows) if the selected upscaler is missing. **Working now** shows the active settings.

If F9 shows **Not running** next to **Upscaler** or **Neural Rendering (DLSS 5)**, the amber line under it gives the reason. Include that line in your report. Neural Rendering pauses while video memory runs low and resumes after 300 stable frames.

If only the road briefly loses detail while driving fast, CPU-limited systems can still show this behavior. A short pause of about one second when the world loads is also a known issue. Report persistent flickering with the location and graphics settings.

## The FPS counters disagree

F9 distinguishes engine-rendered frames from generated frames. Record both numbers, the cap, resolution, upscaler and scene. For comparisons, repeat the same route with the same save and settings. A dash means the counter could not measure that value.

## A problem started after enabling mods

Make a backup under **Saved Games → Make a copy**. Disable the in-game menu under **Mods** and repeat the same steps. If the problem persists, include the engine version and active mods in your report.

## The game will not start on Linux

The [Linux launcher](../launcher/linux/README.md) lists what Proton needs under **Before you play** on the **Play** page. **Play** stays unavailable while a line there blocks it. The list updates when you open the **Play** page again.

- If it says **umu-run is not installed**, install umu-launcher as the [Linux launcher guide](../launcher/linux/README.md#install) describes. The launcher looks for `umu-run` in your `PATH`.
- If it says **No Proton found**, put GE-Proton 11-16 or newer in Steam's `compatibilitytools.d` folder, or install Proton Experimental in Steam. The launcher finds these two by itself. For another Proton build, open the **Proton** page, press **Choose…** and pick the folder that contains the `proton` program. **Automatic** returns to the automatic choice.
- If the Proton line says **is older than GE-Proton 11-16: the game may not start**, the launcher found only older GE-Proton builds and no Proton Experimental. Install a newer GE-Proton or Proton Experimental.
- If it says **cabextract is not installed**, install `cabextract`. The first start needs it once, to unpack Microsoft's shader compiler.
- If a start ends with **Microsoft’s shader compiler could not be set up**, make sure that `cabextract` is installed and press **Play** again.
- If the download of Microsoft's shader compiler ends with **No connection to the update server**, the launcher could not reach Microsoft's download server. Check your connection and press **Play** again.
- If a start ends with **Wine cannot use this folder**, the path it names has a colon, a backslash or a line break. Rename or move that folder, then choose it again: the game folder under **Settings → Game folder**, the shader cache under **Storage → Shader and data cache → Change location**.

A game folder on another drive, for example under `/mnt` or `/run/media`, needs no extra setting. The launcher lets Proton reach it, also through a symbolic link.

## The graphics device was lost on Linux

If a session ends with **Graphics device lost**, try the **Descriptor heap** switch on the **Proton** page. It sets `PROTON_VKD3D_DESCRIPTOR_HEAP=1` and is off by default. While it is off, the **Play** page and the session under **Diagnostics** suggest it after a lost device: **The device was lost. Turning on “Descriptor heap” on the Proton page may help.** Turn it on and play again. The next start prepares the shaders again.

After a lost device, the NVIDIA driver can write `Xid` lines to the kernel log. To read them, run this in a terminal:

```sh
journalctl -k -b | grep 'NVRM: Xid'
```

`-b` reads the log since the PC last started. If you restarted the PC after the crash, use `-b -1`. Some systems let only root and members of groups such as `systemd-journal`, `adm` or `wheel` read the kernel log. There, put `sudo` before `journalctl`.

The number after `Xid (PCI:…):` is the error. We have seen these with this game:

- `109` with `CTX SWITCH TIMEOUT`: the card took too long to switch between tasks.
- `13` with `Graphics Exception`: the graphics engine reported an error.
- `31` with `MMU Fault`: the card used a memory address that was not valid for it.

Each of these means that the driver reset the game's work on the card (its GPU context). The lines do not name a setting to change, but they belong in your bug report. Each line starts with the time and your PC's name. Remove the name before you share them.

## Where are the logs on Linux?

The logs are in `~/.local/share/VIctorySuspect/logs`, unless [`XDG_DATA_HOME` or `VICTORY_SUSPECT_HOME`](../launcher/linux/README.md#configuration) moves the launcher's data folder. **Settings → Folders → Logs** opens the folder.

- A file ending in `-runtime.log` is the engine's log of one run. A file ending in `-prepare.log` is the log of one shader preparation.
- Beside each one, a file ending in `.proton.log` holds what umu-launcher, Proton and Wine printed. The launcher takes the engine's own lines out of it, because the engine's log already has them.
- **Diagnostics → Report to share → Create ZIP** puts the newest three runs and the newest preparation in a ZIP, with their Proton logs. It removes your user name, PC name and folders.

## Still stuck?

[Open a bug report](https://github.com/DKSus17/Suspect/issues/new?template=01-bug-report.yml) with the shortest steps that reproduce the problem. Remove usernames and personal paths from screenshots and logs. Keep game files, saves and memory dumps out of Issues.
