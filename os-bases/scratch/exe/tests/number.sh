#!/bin/bash
# number.sh COMPILER FOLDER   number.exe, with a library that asks for XInput's functions by number only
set -e; g=$1; d=$2; here=$(dirname "$0"); old=""; [ "${g%%-*}" = x86_64 ] || old=1
{ echo "LIBRARY xinput1_3.dll"; echo EXPORTS; n=2; for f in GetState:8 SetState:8 GetCapabilities:12 Enable:4 GetDSoundAudioDeviceGuids:12 GetBatteryInformation:12 GetKeystroke:12; do echo "XInput${f%:*}${old:+@${f#*:}} @$n NONAME"; n=$((n + 1)); done; } > $d/number.def
$g-dlltool -d $d/number.def -l $d/libnumber.a
$g-gcc -O2 -o $d/number.exe $here/number.c $d/libnumber.a
# (it's only a test of numbers if no name is asked for)
! $g-objdump -p $d/number.exe | grep -q "XInputGetState$"
