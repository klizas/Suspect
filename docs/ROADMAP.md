![VIctory Suspect · Testing roadmap](media/roadmap.svg)

[Home](../README.md)  ·  [Guides](README.md)  ·  [Releases](https://github.com/DKSus17/Suspect/releases)

# Validation priorities

The [v1.0.1 results](../TEST_RESULTS.md) cover one session on each of two PCs. These are open test questions with no scheduled release dates.

| Area | Current evidence | What to record next |
| --- | --- | --- |
| **Texture streaming** | `Single sessions` | Repeat the same route at least three times per build. Keep the save, settings and stutter threshold fixed. |
| **Frame generation at 3× or higher** | `Untested by the team` | GPU, driver, active multiplier, rendered FPS, displayed FPS and visible artifacts. |
| **Linux compatibility** | `Experimental launcher, no results yet` | Distribution, NVIDIA driver, Proton build, launcher commit and the **Descriptor heap** setting. Steps from installation to gameplay, and the kernel's [`Xid` lines](TROUBLESHOOTING.md#the-graphics-device-was-lost-on-linux) after a lost graphics device. |
| **Long sessions** | `More runs needed` | Duration, memory use over time, audio, controller behavior and any reproducible stalls. |

## Share a result

1. Check active settings with **F10** and record the engine version.
2. Read **F9** for rendered and displayed FPS. Leave unavailable values as a dash.
3. [Share your benchmark](https://github.com/DKSus17/Suspect/issues/new?template=04-benchmark.yml) or [report a slowdown](https://github.com/DKSus17/Suspect/issues/new?template=03-performance.yml).

[Report another issue](https://github.com/DKSus17/Suspect/issues/new?template=01-bug-report.yml) · [Suggest an improvement](https://github.com/DKSus17/Suspect/issues/new?template=02-feature-request.yml)
