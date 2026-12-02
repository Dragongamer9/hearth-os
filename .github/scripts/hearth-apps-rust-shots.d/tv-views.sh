# The controller views (boards docs/mockups/controller-views, checklist docs/mockups/checklists/controller-views.md)
# of the apps that have no pictures script of their own: each at 1920x1080, then at a handheld's 1920x1080 at 150 %
# (1280 x 720 for the app: the ROG Ally, the Legion Go S). Sourced by hearth-apps-rust-test.sh inside its headless
# screen; run() pictures each one.
swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1; sleep 0.5
tvshot() { # NAME APP_ID BINARY ARGS…: at 1920x1080, then at 150 %
  local n=$1 id=$2
  shift 2
  SHOT_WAIT=3 run "tv-views-$n" "$id" 0 "$@" --controller
  swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
  SHOT_WAIT=3 run "tv-views-$n-handheld" "$id" 0 "$@" --controller
  swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
}
# 20 Reliability history (its helper reads this machine's journal)
tvshot 20-reliability hearth-reliability "$BIN/hearth-reliability-history"
# 21 System Restore (its helper reads this machine's restore points)
tvshot 21-system-restore hearth-restore "$BIN/hearth-system-restore"
# 25 Task Manager (this machine's processes): Processes, Performance, Startup apps
tvshot 25-task-manager hearth-tasks "$BIN/hearth-task-manager" --page processes
SHOT_WAIT=3 run tv-views-25-task-manager-performance hearth-tasks 0 "$BIN/hearth-task-manager" --page performance --controller
SHOT_WAIT=3 run tv-views-25-task-manager-startup hearth-tasks 0 "$BIN/hearth-task-manager" --page startup --controller
