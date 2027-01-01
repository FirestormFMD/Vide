# Performance and debugging

Vide redraws only when something changes. An idle window should sleep. These notes help you keep that behaviour.

## Targets

The plan aims for these numbers on a mid-range laptop with integrated graphics:

| Metric | Target |
| --- | --- |
| Idle CPU | Under 0.5% |
| Frame time with 2,000 visible widgets | Under 8 ms |
| Cold start to first frame | Under 300 ms |
| Memory for a simple window | Under 100 MB |

Hardware measurement on each platform is part of the post-milestone-8 verification pass.

## What already helps

- Signals and handles dirty only the widgets that changed.
- Image decoding and OBJ loading run on worker threads.
- A still `ModelView` keeps its last 3D picture and skips the GPU pass until the camera or size changes.
- The pipeline cache stores compiled Vulkan pipelines between runs. Disable it with `App::pipeline_cache(false)` only while debugging.

## Device loss

If the GPU resets, Vide rebuilds the renderer from the retained widget tree and CPU-side textures, then redraws. After three failed recoveries the app returns `Error::DeviceLost`.

## Common mistakes

- Running a timer that updates a signal every frame while the window should be idle.
- Decoding images yourself on the UI thread.
- Leaving a video playing in a hidden window. Pause it so the player can stop waking the event loop.

## See also

- [Timers and background work](background.md)
- [Testing your app](testing.md)
