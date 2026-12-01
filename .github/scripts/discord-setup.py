#!/usr/bin/python3
"""Builds the Hearth Organization Discord server from .github/discord/server.json (discord.yml runs it).

Only adds what's missing (found by name): roles, categories, channels in them, and the first messages (posted once,
when the bot hasn't posted that message there yet). It never deletes, renames or edits anything already there, so
running it again is safe. With "apply": false in server.json it only says what it would do (a trial).

The bot's token comes from the DISCORD_BOT_TOKEN secret, read only here, from the environment; it's never printed.
"""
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


def call(method, path, body=None):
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

    chans = call("GET", f"/guilds/{gid}/channels")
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
        if ch and apply:
            old = call("GET", f"/channels/{ch['id']}/messages?limit=50")
            if any(x["author"]["id"] == me["id"] and x["content"].splitlines()[:1] == [first] for x in old):
                continue
        elif ch:
            # not applying: say it would post, unless it already did
            old = call("GET", f"/channels/{ch['id']}/messages?limit=50")
            if any(x["author"]["id"] == me["id"] and x["content"].splitlines()[:1] == [first] for x in old):
                continue
        did.append(f"message “{first.lstrip('# ')}” in #{m['channel']}" + (" (pinned)" if m.get("pin") else ""))
        if apply and ch:
            posted = call("POST", f"/channels/{ch['id']}/messages", {"content": m["text"]})
            if m.get("pin"):
                call("PUT", f"/channels/{ch['id']}/pins/{posted['id']}")

    if not did:
        note("notice", "Everything in server.json is already there: nothing to do")
    for i in range(0, len(did), 10):
        note("notice", ("Made: " if apply else "Would make: ") + " · ".join(did[i:i + 10]))
    if not community:
        note("notice", "Community isn't on yet, so #announcements is a normal channel (turn on Server Settings › Enable Community first if you want people to follow it)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
