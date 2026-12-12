// The two calls the pages can make (capabilities/): Trivet's own page calls `call`; the three chats' pages (remote,
// claude.ai, chatgpt.com, grok.com) can only call `spot_report`, which tells Trivet what Trivet's own script in that
// page saw (the message box, an answer, a press on the controller). Nothing else is open to them.
fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&["call", "spot_report"])),
    )
    .expect("Trivet's build settings");
}
