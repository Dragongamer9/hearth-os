#!/bin/sh
# Builds Mantel's Liquid Glass shader (hosts/linux/desktop/shell/shaders/glass.frag) into the .qsb file Qt loads,
# for every graphics API Qt may use (Vulkan, OpenGL / GLES, Metal, D3D). Needs Qt's qsb (qt6-shadertools; PySide6's
# copy works too: QSB=/path/to/qsb). Run it after changing the shader; hosts/linux/test/test_glass_shader.py checks.
set -e
QSB=${QSB:-qsb}
cd "$(dirname "$0")/../hosts/linux/desktop/shell/shaders"
"$QSB" --glsl "100es,120,150" --hlsl 50 --msl 12 -o glass.frag.qsb glass.frag
