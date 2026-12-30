# Lumen Task Manager

A native system monitor with the Windows 10 Task Manager layout: tabs, sortable resource columns, process heat shading, compact mode, performance navigation and live utilization graphs. It follows Lumen's shared light/dark surfaces and highlight palette.

Open **Task Manager** from Start, press **Ctrl+Shift+Esc**, or run `lumen-monitor`.

- **Processes:** live CPU, resident memory, disk throughput, status, filtering and End task.
- **Performance:** CPU, memory, physical disk activity and default-route network throughput, with 60-second graphs and utilization details.
- **Details:** process IDs, with owner and execution state shown for the selected process.
- **Services:** actual systemd service state and descriptions (read-only; F5 refreshes).
- **Fewer details:** compact process list; **Pause updates** freezes the displayed data.

Click a resource header to sort, use Ctrl+F to search, Up/Down to select, Delete for End task, Ctrl+Tab to switch tabs, and F5 to refresh. Command-line views: `--performance`, `--details`, `--services`.

A background worker reads procfs/sysfs once per second. CPU percentages use total machine capacity; memory uses resident pages; disk and network figures use counter deltas. Unavailable per-process I/O is shown as a dash. Graph points use real timestamps. No command lines, process environments, or network payloads are collected.

End task asks for confirmation, sends SIGTERM under the current user's permissions, and checks the selected process's start time. Linux pidfds prevent PID-reuse races. PID 1, Task Manager itself and the Lumen compositor are protected. No root daemon or elevated process access is needed. The tool does not implement Windows-specific app history or startup-impact tracking.

`cargo test -p lumen-monitor` verifies counter parsing, process identities, memory accounting and safe task termination using only a test-owned child. The optional `live_sampler_reads_real_processes_and_bounded_usage` test reads the host without changing it.
