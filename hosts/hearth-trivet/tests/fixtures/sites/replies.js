window.FAKE_REPLIES = {
  claude: [
    ['Trivet job', "Here's the plan. I'll lead and review.\nSTEP: Feed — Claude — read band, station, volume and presets in StereoFeed.kt\nSTEP: Card — ChatGPT — StereoCard.kt, Futuristic look, presets 1–6\nSTEP: Tests — Grok — FM, AM, Bluetooth, radio off\nSTEP: Review — Claude — check it against the mockup\nHAND TO: ChatGPT — build StereoCard.kt in the Futuristic look, presets 1–6"],
    ['review', "Looks right: the card hides when the radio's off and the tests cover FM, AM and Bluetooth.\nJOB DONE: Looks right. Ready for Dragon."],
  ],
  chatgpt: [
    ['from Claude', "Here's the card and the feed change. It hides itself when the radio is off.\nFile: hosts/android/truck/src/main/java/dev/hearthos/truck/ui/StereoCard.kt\n```kotlin\n@Composable fun StereoCard(s: StereoState, onPreset: (Int) -> Unit) {\n  FutureCard(title = \"Stock stereo\") {\n    Text(s.band.label, style = Future.label)  // FM, AM, BT\n  }\n}\n```\nHAND TO: Grok — write the tests for StereoFeed and StereoCard"],
  ],
  grok: [
    ['from ChatGPT', "On it. Writing StereoCardTests.kt:\nFile: hosts/android/truck/src/test/java/dev/hearthos/truck/StereoCardTests.kt\n```kotlin\n@Test fun fmShowsStationAndFrequency() {\n  assertEquals(\"FM 92.3\", feed(fm923).title)\n}\n@Test fun amShowsKilohertz() {\n  assertEquals(\"AM 1070\", feed(am1070).title)\n}\n@Test fun hiddenWhenTheRadioIsOff() {\n  assertNull(feed(off).card)\n}\n```\n31 tests in all; they pass here."],
  ],
};
