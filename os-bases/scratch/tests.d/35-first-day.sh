#!/usr/bin/env bash
# The least a first day needs, on a PC that starts from its own drive (qt/life.py, basics): programs open from the menu, files open
# in their program, and after a restart it's back at the login screen and lets you in.   35-first-day.sh OUT
exec bash "$(dirname "$0")/../qt/life.sh" "$1" basics
