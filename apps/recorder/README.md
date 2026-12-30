# Recorder

Native desktop recorder for Lumen. Open **Recorder** from Start, choose a frame
rate, video quality and audio source, then press **Start recording**. A
three-second countdown gives you time to move or minimize the window. The
recorder captures the display under the pointer when the countdown finishes,
at its original pixel resolution, including the cursor.

Videos are saved as VP9 WebM files in your XDG Videos folder's `Recordings`
subfolder (normally `~/Videos/Recordings`). **Play recording** opens the saved
video; **Open recordings** opens its folder.

- 30, 60 or 120 fps; 60 fps by default. Actual captured motion depends on the
  display refresh rate, rendering load and CPU encoding throughput.
- High quality (CRF 22) or Ultra quality (CRF 18). Both use real-time VP9 with
  row multithreading. Smaller CRF values preserve more detail at larger sizes.
- Optional desktop audio or microphone audio, encoded as 192 kbps Opus. No
  audio is recorded by default. Desktop audio requires `pactl`; audio capture
  uses the running PipeWire PulseAudio-compatible service.
- A red indicator stays visible on the captured display. It is excluded from
  the video. Press **Ctrl+Shift+R** anywhere in Lumen to stop, or use the app's
  **Stop recording** button. Closing the app also stops and finalizes the file.
- Locking, authentication, disconnecting the captured display or changing its
  resolution/scale automatically finishes the recording.

Capture reuses an offscreen render target and damage tracker. Raw frames go
through a queue bounded to two frames; FFmpeg encoding and disk writes run on
a separate worker thread. Saturation skips readback instead of blocking input.
Timestamps duplicate the preceding frame across gaps so dropped capture frames
do not speed up playback. The app reports skipped frames; choose a lower frame
rate if this happens frequently. Odd display sizes are padded by one pixel for
VP9's browser-compatible YUV 4:2:0 output. Capture is SDR.

Stop closes the encoder's input and waits for WebM finalization. Files are never
overwritten. Encoder errors appear in the app; diagnostic logs are stored under
`$XDG_STATE_HOME/lumen` (normally `~/.local/state/lumen`). This capture service
requires the updated Lumen compositor; log out and back in after installation.

Encoder options follow [FFmpeg's libvpx documentation](https://ffmpeg.org/ffmpeg-codecs.html#libvpx).
