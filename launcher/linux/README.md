# VIctory Suspect Launcher for Linux

The launcher runs the Windows engine through Proton with umu-launcher. Linux support is experimental: releases are tested on Windows only.

## Install

1. Install the dependencies:

   ```sh
   # Arch (umu-launcher is in multilib)
   sudo pacman -S --needed base-devel git rust webkit2gtk-4.1 cabextract vulkan-tools xorg-xrandr umu-launcher

   # Fedora 44
   sudo dnf install gcc git pkgconf-pkg-config rust cargo webkit2gtk4.1-devel cabextract vulkan-tools xrandr

   # Debian 13, Ubuntu 24.04 or newer (their own Rust is older than the 1.98 the build needs)
   sudo apt install build-essential git pkg-config libwebkit2gtk-4.1-dev cabextract vulkan-tools x11-xserver-utils rustup
   rustup default stable
   ```

   On Fedora, Debian and Ubuntu, install umu-launcher from [its releases](https://github.com/Open-Wine-Components/umu-launcher/releases).

   The launcher reads the primary monitor's resolution and refresh rate with `xrandr`, and without it falls back to the first connected monitor's preferred resolution, with no refresh rate.

2. Build and install the launcher:

   ```sh
   git clone https://github.com/DKSus17/Suspect.git
   cd Suspect
   bash launcher/linux/install.sh
   ```

3. Start **VIctory Suspect Launcher** from the applications menu. The first start downloads Microsoft's shader compiler and prepares the shaders, which takes several minutes. The menu entry's **Play** action starts the game without the launcher window.

## Update

```sh
cd Suspect
git pull
bash launcher/linux/install.sh
```

Then restart the launcher.

## Remove

```sh
cd Suspect
bash launcher/linux/install.sh --remove
```

Then delete the `Suspect` folder. Saved games, engine versions and the Proton prefix stay in `~/.local/share/VIctorySuspect`. Deleting that folder removes them for good.

## Configuration

- Data folder: `~/.local/share/VIctorySuspect` (follows `XDG_DATA_HOME`). Set `VICTORY_SUSPECT_HOME` to use another one.
- Settings and logs: `launcher/config.json` and `logs/` in the data folder.
- Proton: the launcher looks in Steam's folders. Tested with GE-Proton11-19. To use a Proton from elsewhere, choose its folder on the Proton page (kept as `linux_proton` in `config.json`) or set `PROTONPATH`.

## Limitations

- No self-update or NVIDIA driver profile.
- Dynamic multi frame generation and the mod menu are untested under Proton.
