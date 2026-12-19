![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Installation and upgrades

[Downloads](#choose-your-download) · [Windows](#windows) · [Linux](#linux) · [Upgrades](#upgrade-or-switch-engines)

## Choose your download

| File in [v1.1.0 Assets](https://github.com/DKSus17/Suspect/releases/tag/v1.1.0) | When to use it |
| --- | --- |
| [VIctory-Suspect-Launcher.exe](https://github.com/DKSus17/Suspect/releases/download/v1.1.0/VIctory-Suspect-Launcher.exe) | Start here for a Windows installation. |
| [VIctory-Suspect-v1.1.0.zip](https://github.com/DKSus17/Suspect/releases/download/v1.1.0/VIctory-Suspect-v1.1.0.zip) | Install the engine locally if automatic download is unavailable. |
| [SHA256SUMS.txt](https://github.com/DKSus17/Suspect/releases/download/v1.1.0/SHA256SUMS.txt) | Compare file checksums with the release list. |
| Archives ending in `-source.zip` or `-licenses.zip` | Read or build the source and review licenses. These archives cannot be installed as engines. |

> [!IMPORTANT]
> The executables are unsigned. Windows may show a warning. To check a download in PowerShell, run the command below in the download folder and compare the entire hash with the matching filename in the checksum list. Stop if they differ.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\VIctory-Suspect-Launcher.exe
```

## Windows

Use 64-bit Windows 10 or 11, an AVX2-capable processor, 16 GB of RAM, an [NVIDIA GTX 16 series or RTX GPU](COMPATIBILITY.md) and about 10 GB of free space on `C:`. You need your own game files for version 1.0.2.1.

1. Put the launcher in its own folder and open it. Under **Settings → Game folder**, choose the directory containing `game_scarlett_master.exe`.
2. Open **Versions → Download engine**. This uses the download address built into the launcher. To install from GitHub instead, select **Add local ZIP** and pick the engine ZIP without extracting it. Look for **In use**.
3. For DLSS and Reflex on RTX, get `streamline-sdk-v2.14.16.zip` from the [NVIDIA release](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16). Select **NVIDIA Settings → NVIDIA’s files → Choose ZIP** and choose that archive.
4. Open **Graphics**, select **Starting point** for your card and click **Apply**.
5. Press **Play**. Allow shader preparation to finish. The first launch can take several minutes. [Test conditions](../TEST_RESULTS.md)
6. Press **F10** in the game to check the active upscaler and settings.

## Linux

Linux support is experimental: releases are tested on Windows only. The release has no Linux executable. On Linux, you build the launcher from this repository, and it runs the Windows engine through Proton with umu-launcher. You need the same processor, memory, NVIDIA GPU and game files as on Windows.

1. Install the dependencies and the launcher as the [Linux launcher guide](../launcher/linux/README.md) describes. The install script needs no administrator rights and adds **VIctory Suspect Launcher** to the applications menu.
2. Start the launcher, then do steps 1 to 6 of [Windows](#windows), starting at **Settings → Game folder**. On the first start, the launcher also downloads Microsoft's shader compiler.

The Linux launcher has no self-update or NVIDIA driver profile. To update it, pull the repository and run the install script again.

For a setup problem, check [Troubleshooting](TROUBLESHOOTING.md#the-game-will-not-start-on-linux) first. If that does not help, [report your configuration](https://github.com/DKSus17/Suspect/issues/new?template=01-bug-report.yml) with the distribution, GPU driver, compatibility layer and version, and the step that failed.

## Upgrade or switch engines

Close v1.0, replace the launcher executable and open **Versions → Download engine**. Settings, saves and NVIDIA files carry over. Installed engines can coexist. Select **Use** beside a previous build to switch back.

The launcher does not check GitHub for newer releases. Check [Releases](https://github.com/DKSus17/Suspect/releases) for updates.

[Launch directly from Steam](FAQ.md#can-i-start-from-steam-or-the-desktop) · [Troubleshooting](TROUBLESHOOTING.md)

---

[← All guides](README.md) &nbsp; · &nbsp; [GPU compatibility →](COMPATIBILITY.md)
