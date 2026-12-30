# Videos

Native Rust Lumen video player using the same toolkit and palette as Calculator.
Open a video from Files, use the folder button or press Ctrl+O. Click to play or pause;
drag the timeline to preview and seek. Space toggles playback, Left/Right seek
five seconds, Up/Down adjust volume, M mutes, and F/F11 toggles fullscreen.
Playback controls hide after 0.9 seconds of inactivity while playing.

Video decoding uses a persistent in-process FFmpeg demuxer/decoder. Seeking
flushes and repositions the existing context instead of starting an FFmpeg
process or probing the file again. Decode/seek work and cancellation run on
background threads. Scrubbing keeps only one decode in flight and applies the
latest pointer position. Original presentation timestamps pace VFR content.
Every frame retains the source resolution; GPU scaling fits it to the window.
Resizing and fullscreen changes do not restart decoding or audio, and never
temporarily enlarge a reduced-resolution preview. The visible playing timeline
follows compositor frame callbacks independently of the video's frame rate;
paused and hidden controls do not continuously repaint.
Hidden controls are unmapped without waiting for callbacks from the invisible
surface, so moving the pointer can reveal them immediately.

Audio runs separately through FFmpeg and PipeWire. Video presentation does not
wait for audio subprocess startup; initial audio is advanced to the video clock.
The shared app framework reuses up to three released picture buffers. Video and
controls each have a desynchronized subsurface. The root is a single black pixel
scaled to the window; the Rust controls renderer draws a compact floating panel
at most 960 by 112 logical pixels (148 with optional statistics). Repainting the
controls never repaints, clears or uploads a full-window UI buffer. The panel
uses Lumen's shared sliders, symbols and colors. File metadata and the native
file chooser run off the UI thread; initial file probing does not delay mapping
the window.

Building requires a C compiler, pkg-config and development headers/libraries for
libavformat, libavcodec, libavutil and libswscale. Arch's `ffmpeg` and `pkgconf`
packages provide them. FFmpeg's executable and PipeWire's `pw-cat` are also used
for metadata and audio. No extra player process or separate media player app is
required.

Tests include repeated accurate seeks, cancellation/reuse, paused previews,
rapid scrubbing, playback/audio startup and cleanup. The optional decoder test
prints seek-to-frame timings; these depend on resolution, codec and distance
from the preceding keyframe and are not an all-file latency guarantee.
