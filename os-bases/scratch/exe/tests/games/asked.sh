#!/bin/bash
# asked.sh RUNNER FOLDER   what modern games, their engines and what they bring along ask Windows for that isn't here yet, the most asked first.
# They're only looked at (--can), never run, and nothing of them is kept.
r=$1; cd "$2"; here=$(cd "$(dirname "$0")" && pwd); mkdir -p asked; cd asked; G=https://github.com; : > all.txt
# (not Windows' own, or finished ones of somebody else's that come with the system)
theirs='sdl2|openal32|lib.*|msvcp.*|qt5.*|concrt140|lua51|glew32|mpg123|amd_.*|ffmpeg|dxgi|d3d[0-9]*|d3dcompiler_47|love|zlib1|xe.*|steam_api64'
# NAME ADDRESS FILES...   (each name is counted once, however many of its .dlls ask for the same)
look() { n=$1; u=$2; shift 2; for f in "$@"; do t=$n-$(basename "$f" | tr ' ' '_'); [ -s "$t" ] || python3 "$here/piece.py" "$u" "$f" "$t" - 2>&1 | tail -1; [ ! -s "$t" ] || "$r" --can "$t" 2>&1 | grep -v '^everything' | grep -viE "^($theirs) " | sed "s#^#$n $t #" >> all.txt; done; }
K=SuperTuxKart-1.4-win/stk-code/build-x86_64/bin; L=love-11.5-win64
look gzdoom $G/ZDoom/gzdoom/releases/download/g4.12.2/gzdoom-4-12-2-windows.zip gzdoom.exe &
look taisei $G/taisei-project/taisei/releases/download/v1.4.2/Taisei-1.4.2-windows-x86_64.zip taisei.exe ANGLE/libEGL.dll ANGLE/libGLESv2.dll &
look unity $G/Interkarma/daggerfall-unity/releases/download/v1.1.1/dfu_windows_64bit-v1.1.1.zip UnityPlayer.dll MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll MonoBleedingEdge/EmbedRuntime/MonoPosixHelper.dll UnityCrashHandler64.exe &
look jumpy $G/fishfolk/jumpy/releases/download/v0.12.2/jumpy-v0.12.2-x86_64-pc-windows-msvc.zip jumpy-v0.12.2/jumpy.exe &
look godot $G/godotengine/godot/releases/download/4.6-stable/Godot_v4.6-stable_export_templates.tpz templates/windows_release_x86_64.exe &
look supertuxkart $G/supertuxkart/stk-code/releases/download/1.4/SuperTuxKart-1.4-win.zip $K/supertuxkart.exe $K/SDL2.dll $K/OpenAL32.dll $K/libcurl.dll &
look endless-sky $G/endless-sky/endless-sky/releases/download/v0.10.10/EndlessSky-win64-v0.10.10.zip "Endless Sky.exe" glew32.dll OpenAL32.dll SDL2.dll &
look love $G/love2d/love/releases/download/11.5/love-11.5-win64.zip $L/love.dll $L/love.exe $L/lua51.dll $L/SDL2.dll $L/OpenAL32.dll $L/msvcp120.dll $L/msvcr120.dll &
wait
look electron $G/electron/electron/releases/download/v33.2.0/electron-v33.2.0-win32-x64.zip electron.exe ffmpeg.dll d3dcompiler_47.dll libGLESv2.dll libEGL.dll &
look fsr $G/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v1.1.2/FidelityFX-SDK-v1.1.2.zip bin/FFX_API_FSR_DX12.exe bin/FFX_CAS_DX12.exe PrebuiltSignedDLL/amd_fidelityfx_dx12.dll bin/D3D12/D3D12Core.dll &
look xess $G/intel/xess/releases/download/v2.0.1/XeSS_SDK_2.0.1.zip bin/libxess.dll bin/libxess_dx11.dll bin/libxess_fg.dll bin/libxell.dll bin/basic_sample_super_resolution_dx11.exe bin/basic_sample_super_resolution_dx12.exe &
look openal $G/kcat/openal-soft/releases/download/1.24.1/openal-soft-1.24.1-bin.zip openal-soft-1.24.1-bin/bin/Win64/soft_oal.dll openal-soft-1.24.1-bin/alsoft-config/Qt5Core.dll openal-soft-1.24.1-bin/alsoft-config/Qt5Gui.dll openal-soft-1.24.1-bin/alsoft-config/platforms/qwindows.dll &
look dotnet $G/PowerShell/PowerShell/releases/download/v7.4.6/PowerShell-7.4.6-win-x64.zip coreclr.dll clrjit.dll hostfxr.dll hostpolicy.dll System.IO.Compression.Native.dll pwsh.exe &
look dxc $G/microsoft/DirectXShaderCompiler/releases/download/v1.8.2407/dxc_2024_07_31.zip bin/x64/dxcompiler.dll bin/x64/dxil.dll &
look sdl3 $G/libsdl-org/SDL/releases/download/release-3.2.10/SDL3-3.2.10-win32-x64.zip SDL3.dll &
curl -fsSL -m 60 -o ags-amd_ags_x64.dll https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/master/ags_lib/lib/amd_ags_x64.dll; wait; "$r" --can ags-amd_ags_x64.dll 2>&1 | grep -v '^everything' | sed 's#^#ags ags-amd_ags_x64.dll #' >> all.txt
echo "Looked at: $(ls -- *-* | tr '\n' ' ')"
echo "Need something: $(cut -d' ' -f2 all.txt | sort | uniq -c | sort -rn | awk '{printf "%s %s, ", $2, $1}')"
awk '{k = $3 " " $4; if (!s[k " " $1]++) {n[k]++; w[k] = w[k] " " $1}} END {for (k in n) print n[k], k, "(" substr(w[k], 2) ")"}' all.txt | sort -k1,1nr -k2,3 | awk '{printf "%s%s", (NR > 1 ? " | " : ""), $0} END {print ""}' | fold -w 3000

