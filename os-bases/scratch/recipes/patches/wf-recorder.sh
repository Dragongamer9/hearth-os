# FFmpeg 7.1 took frame_rate out of what programs may read directly; the sink says it (the same number).
sed -i 's/filter_output->frame_rate/av_buffersink_get_frame_rate(this->videoFilterSinkCtx)/' src/frame-writer.cpp
grep -q 'av_buffersink_get_frame_rate(this->videoFilterSinkCtx)' src/frame-writer.cpp
