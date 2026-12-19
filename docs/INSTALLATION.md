![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Installation and upgrades

[Español](GUIA.md) / [Downloads](#choose-your-download) · [Windows](#windows) · [Linux](#linux) · [Upgrades](#upgrade-or-switch-engines)

## Choose your download

| File in [v1.2.0 Assets](https://github.com/DKSus17/Suspect/releases/tag/v1.2.0) | When to use it |
| --- | --- |
| [VIctory-Suspect-Launcher.exe](https://github.com/DKSus17/Suspect/releases/download/v1.2.0/VIctory-Suspect-Launcher.exe) | Start here for a Windows installation. |
| [VIctory-Suspect-v1.2.0.zip](https://github.com/DKSus17/Suspect/releases/download/v1.2.0/VIctory-Suspect-v1.2.0.zip) | Install the engine locally if automatic download is unavailable. |
| [SHA256SUMS.txt](https://github.com/DKSus17/Suspect/releases/download/v1.2.0/SHA256SUMS.txt) | Compare file checksums with the release list. |
| Archives ending in `-source.zip` or `-licenses.zip` | Read or build the source and review licenses. These archives cannot be installed as engines. |

> [!IMPORTANT]
> The executables are unsigned. Windows may show a warning. To check a download in PowerShell, run the command below in the download folder and compare the entire hash with the matching filename in the checksum list. Stop if they differ.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\VIctory-Suspect-Launcher.exe
```

## Windows

Use Windows x64, an NVIDIA graphics card and your own game files for version 1.0.2.1. The engine ZIP excludes game data and the NVIDIA DLSS libraries. Leave room for generated shaders and pipeline caches. Their size varies by setup.

1. Open `VIctory-Suspect-Launcher.exe`. Choose **Settings → Game folder** and select the directory containing `game_scarlett_master.exe`.
2. Open **Library → Versions → Check GitHub**. When the v1.2.0 engine appears, choose **Download engine**. For a local install, choose **Add local ZIP** and select `VIctory-Suspect-v1.2.0.zip` without extracting it. Look for **In use** under **Installed engines**.
3. For DLSS on a compatible RTX card, open **Tools → NVIDIA Settings → NVIDIA’s files**. Download the [NVIDIA Streamline SDK 2.14.16 ZIP](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16), select **Choose ZIP** and check for missing files.
4. Check **Graphics**. **Official FSR** is the default FSR provider. [Read about the optional INT8 modification](COMPATIBILITY.md#fsr-providers) before changing providers. Restart the game to apply changes.
5. Check **Mods → Mod menu in the game** for the optional story mode menu. To disable Rich Presence before playing, choose **Settings → Game → Show on Discord → Off**. [What does Discord show?](FAQ.md#what-does-discord-show)
6. Click **PLAY**. Shader and pipeline preparation can take several minutes on first launch. If the counter advances, let it finish. The game starts automatically. Press **F10** to check the active graphics settings.

[Versions screen](media/v1.2.0/versions.png) · [NVIDIA settings](media/v1.2.0/nvidia.png) · [Discord privacy](media/v1.2.0/discord.png)

## Linux

Linux support is experimental: releases are tested on Windows only. The release has no Linux executable. On Linux, you build the launcher from this repository, and it runs the Windows engine through Proton with umu-launcher. You need the same processor, memory, NVIDIA GPU and game files as on Windows.

1. Install the dependencies and the launcher as the [Linux launcher guide](../launcher/linux/README.md) describes. The install script needs no administrator rights and adds **VIctory Suspect Launcher** to the applications menu.
2. Start the launcher, then do steps 1 to 6 of [Windows](#windows), starting at **Settings → Game folder**. On the first start, the launcher also downloads Microsoft's shader compiler.

The Linux launcher has no self-update or NVIDIA driver profile. To update it, pull the repository and run the install script again.

For a setup problem, check [Troubleshooting](TROUBLESHOOTING.md#the-game-will-not-start-on-linux) first. If that does not help, [report your configuration](https://github.com/DKSus17/Suspect/issues/new?template=01-bug-report.yml) with the distribution, GPU driver, compatibility layer and version, and the step that failed.

## Upgrade or switch engines

**Coming from v1.1.0?** Close the old launcher and run the [new Windows launcher](https://github.com/DKSus17/Suspect/releases/download/v1.2.0/VIctory-Suspect-Launcher.exe) first. Leave your existing engine installed. When the new launcher finds five matching libraries, it verifies each file and reuses them. Otherwise it downloads the shared package automatically. The manual ZIP already contains both components and the F2 menu.

If replacing the launcher manually, close it before replacing the EXE. An engine update and a launcher update are separate actions in **Library → Versions**. Select **Check GitHub** to see available updates. Use the launcher update button for the launcher itself. Use **Download engine** for the engine.

Under **Installed engines**, click **Use** beside the desired version. Check **In use** and verify the version in the game window. Keep your earlier engine installed until you have tested the new one. Make a backup before using story mode mods.

[Launch directly from Steam](FAQ.md#can-i-start-from-steam-or-the-desktop) · [Troubleshooting](TROUBLESHOOTING.md) · [Español](GUIA.md)

---

[← All guides](README.md) &nbsp; · &nbsp; [GPU compatibility →](COMPATIBILITY.md)
