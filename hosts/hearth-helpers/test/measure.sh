#!/bin/sh
# What to measure: one line a program (add yours).
cd "$(dirname "$0")" || exit 1
python3 measure.py hearth-kbd-lights status
python3 measure.py hearth-screen-power check
python3 measure.py --stays hearth-posture watch
python3 measure.py --stays hearth-pad
python3 measure.py hearth-powerset status
python3 measure.py hearth-gputune status
python3 measure.py hearth-ptt keys
python3 measure.py --stays hearth-buttons
python3 measure.py --stays hearth-stats --watch 2
python3 measure.py hearth-hhd status
python3 measure.py hearth-power status
python3 measure.py hearth-controller status
python3 measure.py --stays hearth-controller watch
python3 measure.py hearth-access status
python3 measure.py hearth-screens info
XDG_RUNTIME_DIR=$(mktemp -d) python3 measure.py --stays hearth-input serve
