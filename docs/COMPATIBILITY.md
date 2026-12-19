![VIctory Suspect · Player guide](media/play.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# GPU compatibility · v1.0.1

Find your GPU series below, then use **F10** to check which settings are active.

| NVIDIA GPU | Upscaling | Frame generation | DLSS 5 at release |
| --- | --- | --- | --- |
| GTX 16 series | FSR | No documented mode | Unavailable |
| RTX 20 series | DLSS | FSR 2× | Unavailable through driver |
| RTX 30 series | DLSS | FSR 2× | Unavailable through driver |
| RTX 40 series | DLSS | DLSS 2× | Unavailable through driver |
| RTX 50 series | DLSS | DLSS 2× and up to 6× | Available through the driver |

These are the modes exposed by the release. **We have not tested Multi Frame Generation at 3× or higher.** The [measurement report](../TEST_RESULTS.md) covers one v1.0.1 session each on an RTX 3070 and RTX 5080.

## Check what is active

1. Import the [NVIDIA files](INSTALLATION.md#windows) for DLSS and Reflex. Check **NVIDIA Settings** for missing requirements, including hardware-accelerated GPU scheduling for DLSS frame generation.
2. Open **F10**. Ray Reconstruction and DLSS 5 have separate controls. The engine requests DLSS 5 on every RTX generation, but the driver determines availability.
3. Use **F9** to compare rendered frames, generated frames and displayed FPS. A dash means a value could not be measured.

Only one frame generator runs at a time. The optional MFG Unlocker is unofficial and supplied separately. The launcher shows the selected file’s path, SHA-256 and signature status.

## Displays

The launcher supports 21:9 and 32:9 displays. Review output resolution and ultrawide settings under **Graphics** before comparing frame rates.

## Linux

The [Linux launcher](../launcher/linux/README.md) runs the same Windows engine through Proton and needs the same NVIDIA GPU as on Windows. Linux support is experimental: releases are tested on Windows only. The Linux launcher has no NVIDIA driver profile. Its guide lists [what is untested under Proton](../launcher/linux/README.md#limitations).

---

[← All guides](README.md) &nbsp; · &nbsp; [Launcher gallery →](GALLERY.md)
