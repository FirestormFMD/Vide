# 0010. Video backend

Status: Accepted, 2026-12-31

## Context

Milestone 7 asked for a prototype of platform media frameworks, a cross-platform GStreamer backend, and newer Rust media engines. The default must play local files with audio on Windows, macOS and Linux, and must stay compatible with Apache-2.0.

## Decisions

- **`alhazen-core` is the default backend.** It is Apache-2.0, uses OS decoders when they are available, and falls back to built-in codecs. Playback sits behind `VideoBackend`, so another engine can replace it.
- **GStreamer and FFmpeg stay optional.** Both are LGPL unless dynamically linked and documented. They are not the default.
- **H.264 may use the `ffmpeg` CLI.** When neither the OS decoder nor a built-in codec can open the file, alhazen can call `ffmpeg` if it is installed.
- **HTTP and HLS stay disabled.** Vide opens local files. Leaving those features off keeps the TLS stack out of every binary, which is what filled the Linux CI disk while linking the examples.
- **Frames reach the renderer as YUV or RGBA textures.** The quad shader converts YUV to RGB.

## Consequences

- One implementation covers all three platforms.
- Distributors who need H.264 without a platform decoder must document the FFmpeg dependency.
- Platform playback, seek and resource release are verified on real hardware after milestone 8.
