//! The owner, Dec 5: "the Hearth PC remote play keeps asking me for a moonlight pin". His Nvidia PC is "Nvidia PC" to
//! Hearth Link and "chris-hearth" to Tailscale, so it was listed twice; picked under its Tailscale name, the PIN was
//! shown to type instead of going over Hearth Link. This checks the Tailscale entry finds its Hearth Link PC.
//! (Its own test binary: it points the app at CI's stand-in for Hearth Link.)

use prp::link;

#[test]
fn your_own_pc_under_its_tailscale_name_gets_the_pin_over_hearth_link() {
    let dir = std::env::temp_dir().join(format!("prp-pin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("fixture.json");
    std::fs::write(&f, serde_json::json!({"link": {
        "status": {"me": {"name": "chris-hearth-laptop"}, "peers": [
            {"id": "dad1", "name": "Dad's PC", "online": true, "relation": "family", "kind": "pc"},
            {"id": "ally1", "name": "ROG Ally", "online": true, "relation": "mine", "kind": "handheld"},
            {"id": "pc1", "name": "Nvidia PC", "online": true, "relation": "mine", "kind": "pc"}]},
        "remote:ally1": {"on": false, "running": false, "host": "chris-ally", "ip": "100.64.0.9"},
        "remote:pc1": {"on": true, "running": true, "host": "chris-hearth", "name": "chris-hearth", "ip": "100.72.99.97"},
        "remote:dad1": {"on": true, "running": true, "host": "dads-pc", "ip": "100.64.0.4"}}}).to_string()).unwrap();
    std::env::set_var("HEARTH_PRP_FIXTURE", &f);
    assert_eq!(link::hearth_link_id_for("chris-hearth.tail0e2082.ts.net").as_deref(), Some("pc1"), "by what its remote play calls it");
    assert_eq!(link::hearth_link_id_for("chris-hearth.tail0e2082.ts.net.").as_deref(), Some("pc1"), "with Tailscale's trailing dot");
    assert_eq!(link::hearth_link_id_for("nvidia-pc.tail0e2082.ts.net").as_deref(), Some("pc1"), "by its Hearth Link name");
    assert_eq!(link::hearth_link_id_for("dads-pc.tail0e2082.ts.net"), None, "a family member's PC isn't yours: its PIN is still shown to type there");
    assert_eq!(link::hearth_link_id_for("someone-else.tail0e2082.ts.net"), None, "a PC Hearth Link doesn't know");
    // Only a family member's PC may ever show a PIN; your own never do.
    assert_eq!(link::relation_of("dad1").as_deref(), Some("family"));
    assert_eq!(link::relation_of("pc1").as_deref(), Some("mine"));
    assert_eq!(link::relation_of("ts:chris-hearth.tail0e2082.ts.net"), None, "a Tailscale-only entry is one of yours (never family)");
}
