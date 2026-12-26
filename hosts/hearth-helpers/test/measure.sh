#!/bin/sh
# What to measure: one line a program (add yours).
cd "$(dirname "$0")" || exit 1
python3 measure.py hearth-kbd-lights status
python3 measure.py hearth-screen-power check
python3 measure.py --stays hearth-posture watch
python3 measure.py hearth-home-server quick
python3 measure.py hearth-home-server status
python3 measure.py hearth-server-mode dash
python3 measure.py hearth-server-mode countdown
python3 measure.py --stays hearth-server-mode agent
python3 measure.py hearth-server-apps quick
