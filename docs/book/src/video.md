# Video

The `video` widget plays a local file. `video_player` adds play, pause, seek, volume, mute, loop and a playback-rate button. Decoding and audio stay behind a backend trait so the engine can change without rewriting apps.

## Smallest example

```rust,ignore
{{#include ../../../examples/video.rs}}
```

![The video example with transport controls](images/video.png)

Run `cargo run --example video`. The example plays `examples/assets/clip.webm`.

## Controls

`VideoPlayerHandle` is the shared player:

- `play`, `pause`, `seek`
- `set_volume`, `set_muted`, `set_rate`, `set_looping`
- `position`, `duration`, `state`

`video_player` wires those to buttons and sliders. Dropping the last handle releases the decoder.

To keep a handle of your own, pass it to `video_with` or `video_player_with`. `VideoPlayerHandle::with_backend` accepts a custom `VideoBackend`, which is useful for another decoder or for fixed frames in tests.

## Realistic example

The [gallery](../../../examples/gallery.rs) puts a player on its Video tab.

## Platform differences and limitations

- Playback uses `alhazen-core`, which prefers each OS decoder when one is available and otherwise uses its built-in codecs.
- H.264 and HEVC need `ffmpeg` on the `PATH` when the platform decoder cannot open the file. VP9, AV1 and many WebM files play without FFmpeg.
- Linux audio needs the system ALSA or PulseAudio libraries at build time.
- Full 1080p sync testing on real Windows, macOS and Linux machines happens after milestone 8.

## Common mistakes

- Opening a missing path. The player reports `Failed` and the surface stays empty.
- Creating a new player for the picture and another for the controls. `video_player` shares one handle.
- Expecting network streams. This release plays local files.

## See also

- API reference: `video`, `video_player`, `VideoPlayerHandle`, `VideoBackend`
- [Images](images.md)
- [Decision 0010](../../decisions/0010-video-backend.md)
