![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Graphics and display compatibility · v1.2.0

This edition targets Windows x64 PCs with an NVIDIA GPU. Use **F10** in the game to check the active settings. Features depend on the card, driver, runtime files and selected mode.

| Feature | What to check |
| --- | --- |
| DLSS | On a compatible GeForce RTX card, import the [NVIDIA files](INSTALLATION.md#windows) after installing the engine. Check **Tools → NVIDIA Settings** for missing files. |
| FSR | Choose FSR as the upscaler if you want to use an FSR provider. Start with **Official FSR**. |
| Frame generation | Check the available options on your card. Use **F9** to compare rendered and displayed FPS. Leave generation off when comparing real FPS. |
| HDR | Check the selected display and Windows HDR state before adjusting HDR in **F10**. Use SDR on a non-HDR display. |

## FSR providers

**Graphics → FSR provider** controls the FSR runtime. **Official FSR** is the default. Changing this setting leaves DLSS unchanged.

**FSR 4 INT8** is an optional, unsigned and uncertified modification from fsr4xyz. Its inclusion does not establish NVIDIA support or a performance benefit. Results on other GPUs and drivers remain unverified. Restart the game after changing the provider. To undo the change, choose **Official FSR** and restart.

On an RTX card, choose **FSR** as the upscaler in **F10** after restarting if you want to test INT8. The provider selector alone leaves the current upscaler in place. Frame generation is a separate setting.

## Sharpening

The engine applies the optional NIS filter after upscaling. RCAS is the default for DLSS. To try NIS with DLSS or FSR, go to **F10 → Picture → DLSS sharpener**, select **NIS** and set **Upscaler sharpening** above zero. In v1.2.0 the menu may still say “DLSS only” when FSR is active. You can still select NIS. Start at 0.1 and compare fine edges while moving the camera. Set the strength to zero to disable sharpening.

## Check what is active

1. Review the upscaler in **F10**. If an option is unavailable, check the missing requirements in **Tools → NVIDIA Settings**.
2. Check **Real FPS** in the window title. **F9** provides more detail, including displayed FPS. A dash means the counter could not measure that value.
3. For comparisons, use the same save, route, resolution, upscaler, frame cap, output display and graphics settings. Let the first launch finish preparing shaders before timing a run.

## Displays

On a multi-monitor PC, check that the game window is on the intended display. A bright or washed-out image can result from an HDR mismatch. Check HDR in Windows for that display and restart the game before changing brightness controls. [Read the v1.2.0 checks](../TEST_RESULTS.md#v120).

## Linux

The [Linux launcher](../launcher/linux/README.md) runs the same Windows engine through Proton and needs the same NVIDIA GPU as on Windows. Linux support is experimental: releases are tested on Windows only. The Linux launcher has no NVIDIA driver profile. Its guide lists [what is untested under Proton](../launcher/linux/README.md#limitations).

---

[Installation](INSTALLATION.md) · [Español](GUIA.md) · [Launcher gallery](GALLERY.md)
