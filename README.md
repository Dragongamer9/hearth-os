# Hearth Truck bridge

Jobs for Hearth Truck's bridge (Settings › Bridge). While Bridge is on, the app checks `jobs.json` every few
seconds, does each new job once and sends the results to hearth-logs. Only the owner's account can change this
branch. Jobs: `app`, `adb`, `screen`, `picture`, `tap`, `hold`, `swipe`, `press`, `type`, `key`, `open`, `service`,
`say` (a chat answer), `wait`, `file` (`path`: sends a whole file, gzip-packed and in pieces; from Hearth Truck test 73); each has a unique `id`.
