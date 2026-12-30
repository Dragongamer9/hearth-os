#!/usr/bin/python3
"""Builds the Brackhorn Discord server from .github/discord/server.json (discord.yml runs it).

Only adds what's missing (found by name): roles, categories, channels in them, and the first messages (posted once,
when the bot hasn't posted that message there yet). It renames what has a "was" in server.json, changes a topic only
while it's still the one written before ("topic_was"), and edits only the bot's own messages. It never deletes
anything, so running it again is safe. With "apply": false in server.json it only says what it would do (a trial).

The bot's token comes from the DISCORD_BOT_TOKEN secret, read only here, from the environment; it's never printed.
"""
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request

API = "https://discord.com/api/v10"
SEND = 1 << 11  # Send Messages
SEND_THREADS = 1 << 38  # Send Messages in Threads
TEXT, CATEGORY, NEWS = 0, 4, 5


def note(kind, msg):
    print(f"::{kind} title=Discord::{msg}")


def call(method, path, body=None, soft=False):
    """soft: what Discord refuses is said, and the rest goes on (None comes back as False)."""
    token = os.environ.get("DISCORD_BOT_TOKEN", "").strip()
    req = urllib.request.Request(API + path, method=method, data=None if body is None else json.dumps(body).encode())
    req.add_header("Authorization", "Bot " + token)
    req.add_header("User-Agent", "DiscordBot (https://hearthos.fun, 1) HearthSetup")
    if body is not None:
        req.add_header("Content-Type", "application/json")
    for _ in range(5):
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                time.sleep(0.4)  # stay well under Discord's limits
                t = r.read()
                return json.loads(t) if t else None
        except urllib.error.HTTPError as e:
            if e.code == 429:
                wait = float(json.loads(e.read() or b"{}").get("retry_after", 2))
                time.sleep(wait + 0.5)
                continue
            if soft:
                note("warning", f"{method} {path.split('?')[0]} was refused ({e.code}): {e.read()[:200].decode(errors='replace')}")
                return False
            raise SystemExit(f"::error title=Discord::{method} {path.split('?')[0]} answered {e.code}: {e.read()[:300].decode(errors='replace')}")
    raise SystemExit("::error title=Discord::Discord kept saying slow down")


def colour(hexs):
    return int(hexs.lstrip("#"), 16)


def main():
    if not os.environ.get("DISCORD_BOT_TOKEN", "").strip():
        note("error", "No DISCORD_BOT_TOKEN secret: add it in Settings › Secrets and variables › Actions")
        return 1
    plan = json.load(open(os.path.join(os.path.dirname(__file__), "..", "discord", "server.json")))
    apply = bool(plan.get("apply"))
    me = call("GET", "/users/@me")
    guilds = call("GET", "/users/@me/guilds")
    if not guilds:
        note("error", f"The bot {me['username']} isn't in any server yet: add it with the OAuth2 › URL Generator link")
        return 1
    if len(guilds) > 1:
        note("error", "The bot is in more than one server: " + ", ".join(g["name"] for g in guilds) + ". It only builds one; remove it from the others.")
        return 1
    g = guilds[0]
    gid = g["id"]
    note("notice", f"Server: {g['name']} · bot: {me['username']} · {'making the changes' if apply else 'only saying what it would do (apply is false)'}")
    full = call("GET", f"/guilds/{gid}")
    community = "COMMUNITY" in full.get("features", [])
    did = []

    roles = {r["name"]: r for r in call("GET", f"/guilds/{gid}/roles")}
    for r in plan["roles"]:
        if r["name"] in roles:
            continue
        did.append(f"role {r['name']}")
        if apply:
            roles[r["name"]] = call("POST", f"/guilds/{gid}/roles", {"name": r["name"], "color": colour(r["color"]), "hoist": r["hoist"], "mentionable": False})

    # the server's owner gets the Owner role, the bot the Bot role (only added, never taken away)
    for who, role in ((full["owner_id"], "Owner"), (me["id"], "Bot")):
        r = roles.get(role)
        member = call("GET", f"/guilds/{gid}/members/{who}") if r else None
        if r and member and r["id"] not in member.get("roles", []):
            did.append(f"the {role} role for {'the server owner' if role == 'Owner' else 'the bot'}")
            if apply:
                call("PUT", f"/guilds/{gid}/members/{who}/roles/{r['id']}")
        elif not r:
            did.append(f"the {role} role for {'the server owner' if role == 'Owner' else 'the bot'}")

    # the names from before become the new ones (the trial goes on as if they had)
    srv = plan.get("server") or {}
    folder = os.path.join(os.path.dirname(__file__), "..", "discord")
    if srv and srv["was"].lower() in full["name"].lower():
        did.append(f"the server's name and picture ({full['name']} to {srv['name']})")
        if apply:
            pic = "data:image/png;base64," + base64.b64encode(open(os.path.join(folder, srv["icon"]), "rb").read()).decode()
            if call("PATCH", f"/guilds/{gid}", {"name": srv["name"], "icon": pic}, soft=True) is False:
                did[-1] = "NOT the server's name and picture (the bot needs Manage Server)"
    note("notice", "The server's picture: " + ("there is one" if full.get("icon") else "none yet"))
    old_role = roles.get("Hearth BOT")
    if srv and old_role:
        did.append(f"role Hearth BOT to {srv['bot']}")
        if apply and call("PATCH", f"/guilds/{gid}/roles/{old_role['id']}", {"name": srv["bot"]}, soft=True) is False:
            did[-1] = "NOT the role Hearth BOT (only by hand: Server Settings › Roles)"
        elif apply:
            roles[srv["bot"]] = roles.pop("Hearth BOT")
    if srv and me["username"] != srv["bot"]:
        did.append(f"the bot's name ({me['username']} to {srv['bot']})")
        if apply:
            pic = "data:image/png;base64," + base64.b64encode(open(os.path.join(folder, srv["icon"]), "rb").read()).decode()
            if call("PATCH", "/users/@me", {"username": srv["bot"], "avatar": pic}, soft=True) is False:
                did[-1] = "NOT the bot's name"
    chans = call("GET", f"/guilds/{gid}/channels")
    for want, kinds in [(c, (CATEGORY,)) for c in plan["categories"]] + [(ch, (TEXT, NEWS)) for c in plan["categories"] for ch in c["channels"]]:
        for c in chans:
            if c["type"] not in kinds:
                continue
            body = {}
            if want.get("was") and c["name"].lower() == want["was"].lower() and not any(x["name"].lower() == want["name"].lower() for x in chans if x["type"] in kinds):
                body["name"] = want["name"]
            if want.get("topic_was") and c["name"] in (want["name"], want.get("was")) and (c.get("topic") or "") == want["topic_was"]:
                body["topic"] = want["topic"]
            if body:
                did.append(f"{c['name']}: " + ", ".join(f"{k} “{v}”" for k, v in body.items()))
                if not apply or call("PATCH", f"/channels/{c['id']}", body, soft=True) is not False:
                    c.update(body)
    left = [x["name"] + (f" ({x['topic']})" if x.get("topic") else "") for x in chans if "hearth" in (x["name"] + (x.get("topic") or "")).lower()]
    left += ["role " + n for n in roles if "hearth" in n.lower()]
    if left:
        note("notice", "Still says Hearth: " + " · ".join(left))
    cats = {c["name"].lower(): c for c in chans if c["type"] == CATEGORY}
    by_name = {c["name"]: c for c in chans if c["type"] in (TEXT, NEWS)}
    owner = roles.get("Owner")
    for pos, cat in enumerate(plan["categories"]):
        c = cats.get(cat["name"].lower())
        if not c:
            did.append(f"category {cat['name']}")
            if apply:
                c = call("POST", f"/guilds/{gid}/channels", {"name": cat["name"], "type": CATEGORY, "position": pos})
        for ch in cat["channels"]:
            if ch["name"] in by_name:
                continue
            news = ch["name"] == "announcements" and community
            did.append(f"#{ch['name']} in {cat['name']}" + (" (read only)" if ch.get("readonly") else ""))
            if not apply:
                continue
            body = {"name": ch["name"], "type": NEWS if news else TEXT, "topic": ch.get("topic", ""), "parent_id": c["id"]}
            if ch.get("readonly"):
                # everyone reads, only the Owner role (and admins, and the bot) write
                body["permission_overwrites"] = [{"id": gid, "type": 0, "allow": "0", "deny": str(SEND | SEND_THREADS)}]
                if owner:
                    body["permission_overwrites"].append({"id": owner["id"], "type": 0, "allow": str(SEND | SEND_THREADS), "deny": "0"})
            by_name[ch["name"]] = call("POST", f"/guilds/{gid}/channels", body)

    for m in plan["messages"]:
        ch = by_name.get(m["channel"])
        first = m["text"].splitlines()[0]
        if ch:
            old = [x for x in call("GET", f"/channels/{ch['id']}/messages?limit=50") if x["author"]["id"] == me["id"]]
            mine = next((x for x in old if x["content"].splitlines()[:1] in ([first], [m.get("was")])), None)
            if mine:
                if m.get("was") and mine["content"] != m["text"]:
                    did.append(f"the bot's own message in #{m['channel']}, with the new name")
                    if apply:
                        call("PATCH", f"/channels/{ch['id']}/messages/{mine['id']}", {"content": m["text"]}, soft=True)
                continue
        did.append(f"message “{first.lstrip('# ')}” in #{m['channel']}" + (" (pinned)" if m.get("pin") else ""))
        if apply and ch:
            posted = call("POST", f"/channels/{ch['id']}/messages", {"content": m["text"]})
            if m.get("pin"):
                call("PUT", f"/channels/{ch['id']}/pins/{posted['id']}")

    if not did:
        note("notice", "Everything in server.json is already there: nothing to do")
    for i in range(0, len(did), 10):
        note("notice", ("Done: " if apply else "Would do: ") + " · ".join(did[i:i + 10]))
    if not community:
        note("notice", "Community isn't on yet, so #announcements is a normal channel (turn on Server Settings › Enable Community first if you want people to follow it)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
