# Trivet (approved Dec 11, 2026)

The owner, Dec 11: a new app "like the AI command center but different", three spots (Claude, ChatGPT, Grok), each that
AI's real web chat signed in with his own account; "can we do them parallel? instead of up and down" (side by side is
the main layout, stacked the alternative); 7:28 pm "make it for me". A Hearth Store app (not built in, red flag 15):
hosts/hearth-trivet (docs/TRIVET.md), its own section in both Settings apps (cats/trivet.rs, SetTrivet.qml). Ships as
the Store app hearth-trivet (first version 1.18.1, main and test), plus Settings and Mantel Store updates for the
Settings sections. Sources: hearth-workspace hearth/mockups/2026-12-11-ai-team. CI pictures: trivet.yml (the
ci/trivet-shots branch: desk-, desk150- and hand- pictures of every board) and hearth-apps-rust.yml (shots.d/trivet.sh:
Settings › Hearth › Trivet at 100 % and 150 %).

Mockups: trivet/desk-1-main.png, trivet/desk-2-team.png, trivet/desk-3-job.png, trivet/desk-4-signin.png, trivet/desk-5-settings.png, trivet/desk-6-side.png, trivet/desk-7-sideteam.png, trivet/desk150-1-main.png, trivet/desk150-6-side.png, trivet/hand-1-main.png, trivet/hand-2-team.png, trivet/hand-3-job.png, trivet/hand-4-signin.png, trivet/hand-5-settings.png, trivet/hand-6-side.png, trivet/hand-7-sideteam.png
Release: next

## Every board: the window
- [x] Title bar: the Trivet mark and name, tabs Spots / Team room / Jobs (with the ready count) / Settings, minimize, maximize, close — hosts/hearth-trivet/ui/app.js: "${t('jobs', 'jobs', 'Jobs', S && S.ready)}${t('settings', 'gear', 'Settings')}"
- [x] A window with no frame of its own: dragged by its title bar, resized at its edges, double-click maximizes — hosts/hearth-trivet/ui/app.js: "call('win', { op: 'resize', dir: e.dataset.edge })"
- [x] Hearth's look (the person's look and accent, light or dark), Text size, Reduce motion, the shared timings (140 / 180 / 260 ms, OutCubic) — hosts/hearth-trivet/src/main.rs: "if rm { \"0ms\" } else { \"140ms\" }"
- [x] Fits the screen at any scale (red flag 16) — hosts/hearth-trivet/src/main.rs: "fn fit_to_screen(w: &tauri::Window)"
- [x] Controller hints along the bottom in Game Mode and when the controller is used (LB/RB Next spot, A Select, Y Type to the team, X Team room, ☰ Settings, B Back) — hosts/hearth-trivet/ui/app.js: "[['LB/RB', 'Next spot'], ['A', 'Select'], ['Y', 'Type to the team'], ['X', 'Team room'], ['☰', 'Settings'], ['B', 'Back']]"
- [x] The controller works while a chat has the focus too (Trivet's buttons are passed on) — hosts/hearth-trivet/ui/spot.js: "if (down && !held[k]) report({ kind: 'pad', b });"

## Boards 1 and 6: the spots (stacked, and side by side: the main layout)
- [x] Three spots, Claude, ChatGPT, Grok (top to bottom, or left to right side by side), each that AI's real chat page on its own web profile — hosts/hearth-trivet/src/main.rs: ".data_directory(prof)"
- [x] Drag dividers between them; sizes remembered as you drag (Settings › Spot sizes) — hosts/hearth-trivet/ui/app.js: "const s = Object.assign({}, S.settings.sizes); s[side ? 'side' : 'stacked'] = last.map"
- [x] Each spot's header: mark, name, site, Signed in (live), its part (Lead: plans and reviews / Writes the code / Writes the tests; Lead / Code / Tests side by side), the busy / waiting / idle light and what it's doing — hosts/hearth-trivet/src/main.rs: "let role_long = [\"Lead: plans and reviews\", \"Writes the code\", \"Writes the tests\"]"
- [x] "Waiting to review" (the lead while the others work), "Done · handed to Grok", "Writing the tests" — hosts/hearth-trivet/src/main.rs: "(\"wait\", \"Waiting to review\".into(), \"Waiting\".into())"
- [x] Reload, Expand (the whole space; back to all three), Pop out (its own window, remembered where), and ⋯ (new chat, go to the site, Show me the box, type in it myself, move, sign out) — hosts/hearth-trivet/ui/app.js: "{ k: 'newchat', t: 'Start a new chat', icon: 'plus' }"
- [x] Side by side: Reload / Expand / Pop out / more as icons only — hosts/hearth-trivet/ui/mockup.css: ".row3 .ibtn .lb { display: none; }"
- [x] Orange tags in each chat: "Typed by Trivet · 9:02 pm" beside what Trivet typed — hosts/hearth-trivet/src/main.rs: "let tag = format!(\"Typed by Trivet · {}\", trivet::clock(t.at));"
- [x] The dashed line round the answer being read, "Trivet is reading the answer · 61 lines so far" — hosts/hearth-trivet/ui/spot.js: "mark(el, 'Trivet is reading the answer · ' + lines + ' lines so far', 'eye', 'answer', job.id, true);"
- [x] "Read by Trivet · handed to ChatGPT" on the answer it handed on — hosts/hearth-trivet/src/main.rs: "format!(\"Read by Trivet · handed to {}\", name(&o.to))"
- [x] "Saved to feature/truck-stereo-card by Trivet" on an answer whose code was saved — hosts/hearth-trivet/src/main.rs: "let tag = format!(\"Saved to {} by Trivet\", b.branch);"
- [x] Tags drawn on Trivet's own layer over the page, inside the chat's own thread (the site's own page is never changed) — hosts/hearth-trivet/ui/spot.js: "function clipOf(el)"
- [x] The job bar: the job, its steps (Plan › Card › Tests › Review, done ticked, the one now lit), who's on it and for how long, Team room, Pause, Stop — hosts/hearth-trivet/src/main.rs: "\"text\": format!(\"{} is {}\", name(who), low.trim_start_matches(\"working: \"))"
- [x] Handheld: shorter words (Waiting, Done, Tests; "Grok: tests"), no steps in the bar — hosts/hearth-trivet/src/main.rs: "\"short\": format!(\"{}: {}\", name(who)"
- [x] Short screens: the busy spot gets the most room (stacked), the chats lose their own top bar — hosts/hearth-trivet/ui/spot.js: "const short = innerHeight < 520;"
- [x] No job yet: the bar says so, with Team room and Start a job — hosts/hearth-trivet/ui/app.js: "No job yet. Tell the team what to do in the Team room."

## Boards 2 and 7: the team room, and stepping in
- [x] Team room beside the spots (no job bar), Job page, close — hosts/hearth-trivet/ui/app.js: "(setup || V.team ? '' : jbar())"
- [x] The job, "Started 9:02 pm by you · step 3 of 4 · auto hand-off on" — hosts/hearth-trivet/ui/app.js: "· step ${Math.min(j.steps.length, j.stepNow + 1)} of ${j.steps.length} · auto hand-off"
- [x] Who's on the job: each AI, its part (lead: plans, reviews / writes the code / writes the tests) and Waiting / You're in its chat / Busy — hosts/hearth-trivet/src/main.rs: "let crew_status = if sp.stepped { \"You're in its chat\".to_string() }"
- [x] The feed: You to Claude, each answer summed up with Show in chat and Full answer (See the change when code was saved), the hand-offs "Claude → ChatGPT: …", code saved, what's being read now — hosts/hearth-trivet/ui/app.js: "<b>${NAME[e.from]} → ${NAME[e.to]}:</b>"
- [x] Next: "Grok → Claude: review, when Grok finishes" with Hold (Send it when it waits for you) — hosts/hearth-trivet/ui/app.js: "${n.held ? 'Let it go' : 'Hold'}</button></div>`);"
- [x] How it works (types into each chat's own box, reads the answer off the page, code saved to the job's branch and built in CI, click in to step in), closable — hosts/hearth-trivet/ui/app.js: "Trivet <b>types into each chat's own message box</b>, like you would, and <b>reads the answer back off the page</b>."
- [x] To: Claude / ChatGPT / Grok / All three, the box, Send — hosts/hearth-trivet/ui/app.js: "`<button class=\"chip ${V.to.length === 3 ? 'on' : ''}\" data-act=\"to\" data-id=\"all\">All three</button>`"
- [x] Hand to…, Send to all three, Pause, Stop — hosts/hearth-trivet/ui/app.js: "${HAND() ? 'All three' : 'Send to all three'}"
- [x] Stepping in: typing in a chat makes Trivet wait for that spot ("You're typing in ChatGPT. Trivet waits for this spot until you give it back." with Give it back to Trivet), its spot lit, "You have it" — hosts/hearth-trivet/ui/app.js: "<b>You're typing in ${esc(sp.name)}.</b> Trivet waits for this spot until you give it back."
- [x] Typing by the owner is noticed in the chat's own page (and only his: Trivet's own typing isn't stepping in) — hosts/hearth-trivet/ui/spot.js: "if (!e.isTrusted || typingNow || pointing) return;"
- [x] Handheld: X closes the team room, Start pauses all — hosts/hearth-trivet/ui/app.js: "['X', 'Close team room'], ['Start', 'Pause all']"

## Board 3: a job's page
- [x] All jobs, "Job 14 · …", "Started 9:02 pm · finished 9:31 pm · 3 AIs · 4 hand-offs · nothing released", Ready for you — hosts/hearth-trivet/ui/app.js: "nothing released'}`"
- [x] The plan, by the lead, each step ticked with who and when — hosts/hearth-trivet/ui/app.js: "<h3>The plan<span class=\"pill\">by ${esc(nm(lead))}</span></h3>"
- [x] Who did what: time, who, what, a line under it, Show in chat — hosts/hearth-trivet/ui/app.js: "Show in chat</a></div>`).join('');"
- [x] "The whole conversation stays in each AI's own chat, on your account." with Open Claude's / ChatGPT's / Grok's chat — hosts/hearth-trivet/ui/app.js: "The whole conversation stays in each AI's own chat, on your account."
- [x] Branch and files: the branch, from, the repo, commits as the checkout's name, each file with lines added and taken out, CI green, the run, Open on GitHub — hosts/hearth-trivet/src/git.rs: "pub fn changes(b: &Branch) -> Vec<Value>"
- [x] From CI: the branch's CI picture (gh, its own sign-in), Needs testing on a device — hosts/hearth-trivet/src/git.rs: "pub fn ci_picture(b: &Branch, run_id: i64) -> Option<PathBuf>"
- [x] House rules check: committed only as the owner, no attribution lines, built and tested in CI only, nothing merged or released, no version number picked, every bug fix has a test (checked on the branch) — hosts/hearth-trivet/src/git.rs: "\"No version number picked\""
- [x] Approve: merges into the branch it came from, never main, releases nothing — hosts/hearth-trivet/src/git.rs: "Trivet never merges into {}: that's for you to do"
- [x] Send back: what should change, to whom, Send back — hosts/hearth-trivet/ui/app.js: "What should change? (sent with Send back)"
- [x] Handheld: A Approve, X Send back, Y Type what to change, LB/RB Plan · Files, B All jobs — hosts/hearth-trivet/ui/app.js: "[['A', 'Approve'], ['X', 'Send back'], ['Y', 'Type what to change'], ['LB/RB', 'Plan · Files'], ['B', 'All jobs']]"

## Board 4: first run, signing in
- [x] Set up your team: "Sign in to each AI on its own page. Trivet uses your plans, not API keys.", a bar for each, "1 of 3 signed in" — hosts/hearth-trivet/ui/app.js: "Sign in to each AI on its own page. Trivet uses your plans, not API keys."
- [x] A signed-in spot: Ready — hosts/hearth-trivet/src/main.rs: "(\"idle\", \"Ready\".into(), \"Ready\".into())"
- [x] A spot signing in: the site's own sign-in page in the spot, Signing in…, On its sign-in page, lit; "This is chatgpt.com's own page. Trivet never sees your password. If Google says this browser isn't allowed, use your email instead." with Cancel — hosts/hearth-trivet/ui/app.js: "If Google says this browser isn't allowed, use your email instead."
- [x] Not signed in: "Sign in to Grok" card (Opens grok.com's own sign-in right here…; your plan, no API bills), Sign in to Grok, Skip for now; Not set up — hosts/hearth-trivet/ui/app.js: "Use your X or xAI account; your grok.com plan is what Trivet uses."
- [x] Signed in or out is the page's own live state (red flag 18) — hosts/hearth-trivet/ui/spot.js: "const s = { kind: 'status', signedIn: signedIn(), box: !!one(R.box), busy: busy(), title: document.title };"
- [x] Your three spots: each with Sign out / Cancel / Sign in; "Top to bottom is the order they show in. Change it in Settings › Hearth › Trivet." — hosts/hearth-trivet/ui/app.js: "is the order they show in. Change it in Settings › Hearth › Trivet."
- [x] Good to know: sign-ins stay on this PC (Trivet's own browser storage), each AI's limits still apply, only one AI is fine — hosts/hearth-trivet/ui/app.js: "<b>Your sign-ins stay on this PC</b>, in Trivet's own browser storage, and are remembered after a restart."
- [x] Each AI's limits: when one says its plan's limit is reached, Trivet says so and offers Hand to… — hosts/hearth-trivet/src/main.rs: "has hit its plan's limit"
- [x] "Start the team needs two AIs signed in. Claude is ready now.", Start with Claude only, Start the team (disabled, says why) — hosts/hearth-trivet/ui/app.js: "Sign in to at least two AIs to work as a team"
- [x] Handheld: A Select, X Sign in, Y Keyboard, LB/RB Next spot, B Back — hosts/hearth-trivet/ui/app.js: "[['A', 'Select'], ['X', 'Sign in'], ['Y', 'Keyboard'], ['LB/RB', 'Next spot'], ['B', 'Back']]"

## Board 5: Settings › Hearth › Trivet (Trivet's own Settings tab, and both Settings apps)
- [x] Hearth › Trivet, its own section under Hearth in Hearth Settings, found by search (red flag 24) (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] The same in the Rust Settings app (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] The side list in Trivet's Settings tab: Find a setting, Windows 11's sections and Hearth's (each opens Hearth Settings there), Trivet — hosts/hearth-trivet/ui/app.js: "data-act=\"settingsapp\" data-page=\"${page}\" title=\"Opens Hearth Settings › ${esc(t)}\""
- [x] Spots, top to bottom: Top spot (leads), Middle spot (code first), Bottom spot (tests and checks), each a choice of AI — hosts/hearth-trivet/ui/app.js: "sr('Middle spot', 'Gets the code jobs first', pick(1), 'code order')"
- [x] Accounts: who's signed in (live), Sign in or out… — hosts/hearth-trivet/ui/app.js: "'claude.ai, chatgpt.com and grok.com signed in'"
- [x] Working together: Hand off by itself, Ask me before hand-offs to (Nobody…), Most hand-offs per job (12), When I type in a chat — hosts/hearth-trivet/ui/app.js: "sr('Most hand-offs per job', 'Then it stops and asks you'"
- [x] Spots and chats: Layout (Side by side / Stacked), Spot sizes (Make them even), Popped-out spots (Remember where), Each job gets a new chat, Clear sign-ins and chats on this PC (Clear…, asked first) — hosts/hearth-trivet/ui/app.js: "Clear sign-ins and chats on this PC?"
- [x] House rules, sent with every job, from hearth-os CLAUDE.md: each with its handle (drag to reorder) and ×, Add a rule, Read CLAUDE.md again, when they were updated — hosts/hearth-trivet/src/rules.rs: "pub fn from_claude_md(text: &str) -> Vec<String>"
- [x] When a site changes: stops that hand-off, keeps the job paused, tells you plainly; nothing typed is lost — hosts/hearth-trivet/src/jobs.rs: "pub fn could_not_type(&mut self, out: &Outgoing, kind: &str, what: &str, now: i64)"
- [x] The chatgpt.com-changed card: Get the new page reader (a Store update of Trivet), Show me the box (point at it once), Copy the message; an example (its buttons disabled with why) until a site really changes — hosts/hearth-trivet/ui/app.js: "Nothing to point at: no site has changed"
- [x] Show me the box: the owner points at the box once; Trivet keeps it and tries again — hosts/hearth-trivet/ui/spot.js: "Click ' + (C.name || 'this AI') + \"'s message box (where you'd type). Esc: never mind\""
- [x] Each site's page reader: works · checked 2 min ago, Check all three now — hosts/hearth-trivet/src/main.rs: "(Some(true), \"works\".to_string())"
- [x] Page readers that can be updated (src/readers.json, a Store update of Trivet) — hosts/hearth-trivet/src/readers.json: "\"serial\": 1"
- [x] Handheld: A Select, LB/RB Section, Y Search, B Back; the first four rules and "+ 2 more" — hosts/hearth-trivet/ui/app.js: "[['A', 'Select'], ['LB/RB', 'Section'], ['Y', 'Search'], ['B', 'Back']]"

## What makes it work (the job, the hand-offs, the code)
- [x] A job: the owner's words to the lead with the house rules and the four lines Trivet reads (STEP, HAND TO, JOB DONE, File:) — hosts/hearth-trivet/src/protocol.rs: "Trivet job {job}, from {owner}: {text}"
- [x] Hand-offs at a person's pace: a visible pause with Hold, one message at a time per chat, at least 8 seconds apart, never to a chat that's answering or that the owner stepped into, most hand-offs per job — hosts/hearth-trivet/src/main.rs: "const MIN_GAP_MS: i64 = 8000;"
- [x] Types into each site's own box and presses its own Send; reads the answer once it has stopped — hosts/hearth-trivet/ui/spot.js: "if (!busy() && job.stable >= 3500 && text.trim()) {"
- [x] Code saved as the checkout's own git name on the job's own branch (a worktree: the owner's checkout untouched), no added lines, sent with the checkout's own sign-in (Trivet never handles tokens) — hosts/hearth-trivet/src/git.rs: "env(\"GIT_TERMINAL_PROMPT\", \"0\")"
- [x] Only paths inside the checkout are written, never .git — hosts/hearth-trivet/src/git.rs: "pub fn safe_path(p: &str) -> Option<String>"
- [x] Settings remembered and never changed by themselves (written only on a change, merged, atomic, .bak) — hosts/hearth-trivet/src/settings.rs: "Defaults are never saved."
- [x] Nothing missing makes it fail: no git, no gh, no checkout, a signed-out site, no network: it says so — hosts/hearth-trivet/src/git.rs: "Can't tell: GitHub's gh command isn't on this PC"
- [x] A Store app: Get it from the Hearth Store, main and test versions (quick-update.yml), never built in — .github/workflows/quick-update.yml: "elif [ \"$APP\" = hearth-trivet ]; then"
- [x] Needs testing on a device: signing in to each real site and the first real job (CI used stand-ins for the three chats) — hosts/hearth-trivet/tests/fixtures/sites/README.md: "Stand-ins for the three chats (CI only)"
