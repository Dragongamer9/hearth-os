# Stand-ins for the three chats (CI only)

trivet.yml serves this folder on http://127.0.0.1:8765 and points Trivet at it (HEARTH_TRIVET_SITES), so the real
page readers (src/readers.json), typing, reading answers, hand-offs and the tags are exercised without anyone's
account. Each page has the parts the readers look for on the real site (the same selectors), drawn roughly like the
mockups' chats. `fake.js` answers like a team would (a plan with HAND TO, a card with a File: line, tests, JOB DONE).
`login.html` is a signed-out page. `?pace=slow` makes an answer come slowly (for the "reading" pictures).
