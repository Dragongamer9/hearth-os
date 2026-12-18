// Hearth Link (docs/HEARTH-LINK-PLUGIN.md): your Hearth devices, game copies between them, Hearth Storage and pairing,
// in Steam Game Mode's Quick Access. Everything goes to Hearth Link on this device (main.py, an allow-list of its
// commands). Nothing of Steam's screens is changed; the only Steam call is its own restart, offered after a Steam game
// was copied here, and only while Steam has it.
import { ButtonItem, DropdownItem, Field, PanelSection, PanelSectionRow, ProgressBarWithInfo, TextField, ToggleField, staticClasses } from "@decky/ui";
import { definePlugin, toaster } from "@decky/api";
import { Component, Fragment, ReactNode, useEffect, useRef, useState } from "react";
import { FaNetworkWired } from "react-icons/fa";
import {
  Answer, Down, Game, Job, POLL, STORAGE_POLL, Status, afterCopy, active, ago, bytes, canWake, deviceLine, healthSummary, hasStorage,
  SyncInfo, availableLine, jobActions, jobLine, lanCodeOk, left, netCodeOk, percent, sendable, serverOf, showCode, syncLines,
  HOME_POLL, HomeQuick, aiAppsLine, aiLine, backupLine, homeLine, homeShown, pausedLine, remoteLine,
} from "./model";
import { HearthOnly, hearthOs } from "./hearth-only";
import { RoomsSection } from "./rooms";   // Rooms in Game Mode (board 8)
import { StorageInfo, deckyInstall, fetchPlugin, games, getStatus, getStorage, linkCall, restartSteam, setSync, startLink, steamCanRestart, syncInfo,
  homeServer, homeServerLight, homeServerResume } from "./link";
import { DiscordQuick, Toast, discordOpen, discordSet, discordSetup, discordStatus, discordToasts, notificationAction } from "./link";
import { ServerShort, servers } from "./link";

const warn = { color: "#ffb37a" };
const dim = { fontSize: 12, color: "#8d99a8" };
const Line = (p: { children: ReactNode; style?: any }) => <PanelSectionRow><div className={staticClasses.Text} style={p.style}>{p.children}</div></PanelSectionRow>;

function Copy(p: { j: Job; act: (cmd: string, args: any, done?: string) => void }) {
  const { j } = p;
  const after = j.state === "done" ? afterCopy(j) : null;
  return (
    <>
      <PanelSectionRow>
        <ProgressBarWithInfo label={j.title} nProgress={percent(j)} sOperationText={jobLine(j)} indeterminate={j.state === "preparing" || j.state === "comparing"}
          description={j.from ? `From ${j.from}` : undefined} />
      </PanelSectionRow>
      {after && <Line style={dim}>{after.text}</Line>}
      {after?.steam && (steamCanRestart()
        ? <PanelSectionRow><ButtonItem layout="below" onClick={() => restartSteam()}>Restart Steam to see it</ButtonItem></PanelSectionRow>
        : <Line style={dim}>Restart Steam from its Power menu to see it.</Line>)}
      {jobActions(j).map((a) => (
        <PanelSectionRow key={a}>
          <ButtonItem layout="below" onClick={() => p.act(a === "clear" ? "transfer.clear" : `transfer.${a}`, a === "clear" ? {} : { id: j.id })}>
            {{ pause: "Pause", resume: "Resume", cancel: "Cancel", clear: "Clear finished" }[a]}
          </ButtonItem>
        </PanelSectionRow>
      ))}
    </>
  );
}

function NotRunning(p: { s: Down; again: () => void; now: number }) {
  const [msg, setMsg] = useState("");
  const last = p.s.last?.status;
  return (
    <>
      <PanelSection title="Hearth Link">
        <Line style={warn}>{p.s.error}{p.s.installed ? "" : ". It isn't part of this Hearth OS."}</Line>
        <Line style={dim}>Nothing can be sent, fetched or paired until it runs. What's below is what this device last saw.</Line>
        {p.s.installed && (
          <PanelSectionRow>
            <ButtonItem layout="below" onClick={async () => { const r = await startLink(); setMsg(r.ok ? "Starting Hearth Link…" : r.error || ""); setTimeout(p.again, 2500); }}>
              Start Hearth Link
            </ButtonItem>
          </PanelSectionRow>
        )}
        {msg && <Line style={dim}>{msg}</Line>}
      </PanelSection>
      {last?.peers && (
        <PanelSection title="Devices (last seen)">
          <Line style={dim}>As this device saw them {ago(p.s.last!.at, p.now)}</Line>
          {last.me && <Field label={`${last.me.name} (this device)`} description="Hearth Link is off here" />}
          {last.peers.map((d) => <Field key={d.id} label={d.name} description={`Last seen ${ago(d.lastSeen, p.now)}`} />)}
          {!last.peers.length && <Line style={dim}>No other devices were paired.</Line>}
        </PanelSection>
      )}
    </>
  );
}

function Pairing(p: { s: Status; act: (cmd: string, args: any, done?: string) => Promise<boolean>; now: number }) {
  const { s } = p;
  const [target, setTarget] = useState<string>("");
  const [code, setCode] = useState("");
  const pr = s.pairing;
  const pairing = s.nearby.filter((n) => n.pairing);
  const join = async () => {
    const c = code.replace(/\s/g, "");
    if (await p.act("pair.join", target === "net" ? { code: code.trim() } : { id: target, code: c }, "Paired")) { setCode(""); setTarget(""); }
  };
  return (
    <PanelSection title="Pair a device">
      {s.pairEvent && <Line style={s.pairEvent.ok ? undefined : warn}>{s.pairEvent.ok ? `Paired with ${s.pairEvent.name}` : s.pairEvent.error || "Didn't pair"}</Line>}
      {s.joining && <Line style={dim}>{({ looking: "Looking up the code…", found: `Found ${s.joining.name}…`, connecting: `Connecting to ${s.joining.name}…` } as Record<string, string>)[s.joining.state] || `Pairing with ${s.joining.name}…`}</Line>}
      {pr ? (
        <>
          <Field label="This device's code" description={`Type it on the other Hearth device · ${left(pr.until, p.now)} left`}>
            <div style={{ fontSize: 30, fontWeight: 700, letterSpacing: "0.12em" }}>{showCode(pr.code)}</div>
          </Field>
          {pr.netCode && <Field label="Internet code" description={`For a device somewhere else · ${left(pr.netUntil, p.now)} left`}><div style={{ fontSize: 20, fontWeight: 700 }}>{pr.netCode}</div></Field>}
          {!pr.netCode && s.shortCodes && <PanelSectionRow><ButtonItem layout="below" onClick={() => p.act("pair.open", { internet: true })}>Also allow a device somewhere else</ButtonItem></PanelSectionRow>}
          <PanelSectionRow><ButtonItem layout="below" onClick={() => p.act("pair.close", {})}>Stop showing the code</ButtonItem></PanelSectionRow>
        </>
      ) : (
        <PanelSectionRow><ButtonItem layout="below" description="Shows a 6-digit code to type on the new device" onClick={() => p.act("pair.open", {})}>Show this device's code</ButtonItem></PanelSectionRow>
      )}
      {pairing.map((n) => (
        <PanelSectionRow key={n.id}>
          <ButtonItem layout="below" description="It's showing a code: pick it, then type that code" onClick={() => { setTarget(n.id); setCode(""); }}>
            {target === n.id ? `Type ${n.name}'s code below` : `Pair with ${n.name}`}
          </ButtonItem>
        </PanelSectionRow>
      ))}
      {s.shortCodes && target !== "net" && <PanelSectionRow><ButtonItem layout="below" onClick={() => { setTarget("net"); setCode(""); }}>Enter an internet code</ButtonItem></PanelSectionRow>}
      {target && (
        <>
          <PanelSectionRow>
            <TextField label={target === "net" ? "Internet code" : "6-digit code"} value={code} onChange={(e: any) => setCode(e.target.value)} />
          </PanelSectionRow>
          <PanelSectionRow>
            <ButtonItem layout="below" disabled={target === "net" ? !netCodeOk(code) : !lanCodeOk(code)} onClick={join}>Pair</ButtonItem>
          </PanelSectionRow>
        </>
      )}
      {!pr && !pairing.length && !target && <Line style={dim}>A device to pair with shows up here once it shows its code (Settings › Hearth Link on it).</Line>}
    </PanelSection>
  );
}

function Storage(p: { s: Status; info: StorageInfo | null; act: (cmd: string, args: any, done?: string) => Promise<boolean>; now: number }) {
  const { s, info } = p;
  const h = info?.health && !info.health.error ? healthSummary(info.health, p.now) : null;
  return (
    <PanelSection title="Hearth Storage">
      {s.storage.server && <Line>This device is Hearth Storage</Line>}
      {s.storage.servers.map((v) => {
        const peer = s.peers.find((x) => x.id === v.id);
        const on = !!peer?.online;
        return (
          <Field key={v.id} label={v.name} description={`${on ? "Online" : "Asleep or away"}${v.free ? ` · ${bytes(v.free)} free` : ""}${v.seen ? ` · checked ${ago(v.seen, p.now)}` : ""}`}>
            {!on && v.canWake && <ButtonItem onClick={() => p.act("storage.wake", { server: v.id }, `Waking ${v.name}`)}>Wake</ButtonItem>}
          </Field>
        );
      })}
      <PanelSectionRow>
        <ButtonItem layout="below" description={`Your Hearth data on every device · last change ${ago(s.lastChange, p.now)}`} onClick={() => p.act("sync.now", {}, "Synced")}>Sync now</ButtonItem>
      </PanelSectionRow>
      {!info && <Line style={dim}>Asking Hearth Storage…</Line>}
      {info && (
        <>
          <Field label="Download once" description={info.cache.error || (info.cache.enabled
            ? `${info.cache.available.length} game${info.cache.available.length === 1 ? "" : "s"} to get from ${info.cache.using || "Hearth Storage"}${info.cache.updates.length ? ` · ${info.cache.updates.length} update${info.cache.updates.length === 1 ? "" : "s"}` : ""}`
            : "Off (Settings › Hearth Link › Hearth Storage)")} />
          {[...s.storage.jobs, ...info.cache.jobs.filter((j) => !s.storage.jobs.some((x) => x.id === j.id))].filter(active).map((j) => (
            <PanelSectionRow key={j.id}><ProgressBarWithInfo label={j.title} nProgress={percent(j)} sOperationText={jobLine(j)} /></PanelSectionRow>
          ))}
          {info.cache.available.slice(0, 5).map((g) => (
            <PanelSectionRow key={g.game}>
              <ButtonItem layout="below" description={g.size ? bytes(g.size) : undefined} onClick={() => p.act("storage.cache.get", { game: g.game }, `Getting ${g.title} from Hearth Storage`)}>Get {g.title}</ButtonItem>
            </PanelSectionRow>
          ))}
          <Field label="Saves that follow you" description={info.saves.error || (info.saves.follow ? (info.saves.games.length ? `${info.saves.games.length} game${info.saves.games.length === 1 ? "" : "s"}` : "No saves synced yet") : "Off (the switch under Sync between your devices)")} />
          {info.saves.follow && info.saves.games.slice(0, 6).map((g, i) => (
            <Line key={i} style={g.conflict ? { ...dim, ...warn } : dim}>{g.title} · {g.conflict ? "two different saves: pick one in Hearth" : g.pending ? "waiting to sync" : `synced ${ago(g.at, p.now)}`}</Line>
          ))}
          <Field label="Update cache" description={info.updates.error || (info.updates.enabled
            ? `${info.updates.fetching ? "Fetching an update · " : ""}${info.updates.cached.length ? `Hearth OS ${info.updates.cached[0].version || "update"} kept` : "Nothing kept yet"}${info.updates.using ? ` · from ${info.updates.using}` : ""}`
            : "Off")} />
          <Field label="Device health" description={info.health.error || h?.line || ""} />
          {h?.warnings.slice(0, 5).map((w, i) => <Line key={i} style={{ ...dim, ...warn }}>{w}</Line>)}
          {h && !h.warnings.length && <Line style={dim}>All good</Line>}
        </>
      )}
    </PanelSection>
  );
}

// Sync between your devices: three switches, each this device's own (Decky plugins and Hearth settings start off;
// saves that follow you is Hearth Link's own setting, shown as it is). Nothing changes until you turn one on.
function Sync(p: { s: Status; act: (cmd: string, args: any, done?: string) => Promise<boolean>; say: (t: string, bad?: boolean) => void }) {
  const { s } = p;
  const [info, setInfo] = useState<SyncInfo | null>(null);
  const [getting, setGetting] = useState("");
  const load = () => syncInfo().then(setInfo).catch(() => {});
  useEffect(() => { load(); const t = setInterval(load, 15000); return () => clearInterval(t); }, []);
  const sw = info?.switches || { plugins: false, settings: false };
  const lines = syncLines(sw, s.storage.savesFollow, hasStorage(s));
  const flip = async (name: "plugins" | "settings", on: boolean) => {
    const r = await setSync(name, on).catch((e) => ({ ok: false, error: String(e) } as any));
    if (!r.ok) p.say(r.error || "Couldn't change that", true);
    load();
  };
  const install = async (folder: string, name: string) => {
    setGetting(folder);
    const r = await fetchPlugin(folder).catch((e) => ({ ok: false, error: String(e) }));
    if (!r.ok) { setGetting(""); p.say(r.error || `Couldn't get ${name}`, true); return; }
    const ok = await deckyInstall(r);
    setGetting("");
    p.say(ok ? `Decky asks before it installs ${name}` : `This Decky can't install it from here: get ${name} from the Decky store`, !ok);
    load();
  };
  return (
    <PanelSection title="Sync between your devices">
      <PanelSectionRow><ToggleField label="Sync Decky plugins" description={lines.plugins} checked={sw.plugins} disabled={!info} onChange={(v: boolean) => flip("plugins", v)} /></PanelSectionRow>
      {sw.plugins && info?.available.map((a) => (
        <PanelSectionRow key={a.folder}>
          <ButtonItem layout="below" disabled={!!getting || !a.online} description={availableLine(a)} onClick={() => install(a.folder, a.name)}>
            {getting === a.folder ? `Getting ${a.name}…` : `Install ${a.name}`}
          </ButtonItem>
        </PanelSectionRow>
      ))}
      {sw.plugins && info && !info.available.length && <Line style={dim}>This device has every plugin your other devices have.</Line>}
      <PanelSectionRow><ToggleField label="Saves follow you" description={lines.saves} checked={s.storage.savesFollow}
        onChange={(v: boolean) => p.act("storage.saves.set", { follow: v }, v ? "Saves follow you" : "Saves stay on each device")} /></PanelSectionRow>
      <PanelSectionRow><ToggleField label="Sync Hearth settings" description={lines.settings} checked={sw.settings} disabled={!info} onChange={(v: boolean) => flip("settings", v)} /></PanelSectionRow>
    </PanelSection>
  );
}

function Panel() {
  const [s, setS] = useState<Answer | null>(null);
  const [info, setInfo] = useState<StorageInfo | null>(null);
  const [now, setNow] = useState(Date.now());
  const [msg, setMsg] = useState<{ t: string; bad?: boolean } | null>(null);
  const [mine, setMine] = useState<Game[] | null>(null);
  const [sendGame, setSendGame] = useState("");
  const [sendTo, setSendTo] = useState("");
  const [peer, setPeer] = useState("");
  const [theirs, setTheirs] = useState<Game[] | null>(null);
  const [busy, setBusy] = useState(false);
  const alive = useRef(true);
  const again = () => getStatus().then((v) => alive.current && setS(v)).catch(() => {});
  const storageAgain = () => getStorage().then((v) => alive.current && setInfo(v?.running ? v : null)).catch(() => {});
  useEffect(() => {
    again();
    const t = setInterval(() => { again(); setNow(Date.now()); }, POLL);
    return () => { alive.current = false; clearInterval(t); };
  }, []);
  const up = s?.running === true;
  const storageOn = up && hasStorage(s as Status);
  useEffect(() => {
    if (!storageOn) return;
    storageAgain();
    const t = setInterval(storageAgain, STORAGE_POLL);
    return () => clearInterval(t);
  }, [storageOn]);
  useEffect(() => { if (up && mine === null) games().then(setMine).catch(() => setMine([])); }, [up]);

  const act = async (cmd: string, args: any, done?: string): Promise<boolean> => {
    setBusy(true); setMsg(null);
    const r = await linkCall(cmd, args).catch((e) => ({ ok: false, error: String(e) }));
    setBusy(false);
    if (r.ok) { if (done) setMsg({ t: done }); } else setMsg({ t: r.error || "That didn't work", bad: true });
    again();
    if (cmd.startsWith("storage.")) storageAgain();
    return r.ok;
  };
  const browse = async (id: string) => {
    if (peer === id) { setPeer(""); setTheirs(null); return; }
    setPeer(id); setTheirs(null);
    try { setTheirs(await games(id)); } catch (e: any) { setTheirs([]); setMsg({ t: e?.message || "Couldn't ask that device", bad: true }); }
  };

  if (!s) return <PanelSection><Line>Asking Hearth Link…</Line></PanelSection>;
  if (!s.running) return <NotRunning s={s} again={again} now={now} />;
  const servers = s.storage.servers;
  const online = s.peers.filter((d) => d.online);
  const list = sendable(mine || []);
  const copies = s.transfers;
  return (
    <>
      {msg && <PanelSection><Line style={msg.bad ? warn : undefined}>{msg.t}</Line></PanelSection>}
      {s.playing && <PanelSection><Line style={dim}>A game is running: Hearth Link keeps quiet until it closes.</Line></PanelSection>}
      <PanelSection title="Devices">
        <Field label={`${s.me.name} (this device)`} description={`Hearth Link is on${s.storage.server ? " · Hearth Storage" : ""}`} />
        {s.peers.map((d) => (
          <div key={d.id}>
            <Field label={`${d.name}${serverOf(d, servers) ? " · Hearth Storage" : ""}`} description={deviceLine(d, now)}>
              {canWake(d, servers) && <ButtonItem onClick={() => act("storage.wake", { server: d.id }, `Waking ${d.name}`)}>Wake</ButtonItem>}
            </Field>
            {d.online && (
              <PanelSectionRow>
                <ButtonItem layout="below" onClick={() => browse(d.id)}>{peer === d.id ? `Hide ${d.name}'s games` : `Get a game from ${d.name}`}</ButtonItem>
              </PanelSectionRow>
            )}
            {peer === d.id && (
              theirs === null ? <Line style={dim}>Asking {d.name}…</Line>
                : !theirs.length ? <Line style={dim}>No games to get from {d.name}.</Line>
                  : theirs.slice(0, 12).map((g) => (
                    <PanelSectionRow key={g.id}>
                      <ButtonItem layout="below" disabled={busy} description={`${g.size ? bytes(g.size) + " · " : ""}${g.store}`}
                        onClick={() => act("get", { peer: d.id, game: g.id, title: g.title }, `Getting ${g.title} from ${d.name}`)}>Get {g.title}</ButtonItem>
                    </PanelSectionRow>
                  ))
            )}
          </div>
        ))}
        {!s.peers.length && <Line style={dim}>No other Hearth devices yet: pair one below.</Line>}
      </PanelSection>

      <PanelSection title="Send a game">
        {!online.length ? <Line style={dim}>None of your other devices is online.</Line> : (
          <>
            <PanelSectionRow>
              <DropdownItem label="Game on this device" strDefaultLabel={mine === null ? "Reading…" : list.length ? "Pick a game" : "No games installed"}
                rgOptions={list.map((g) => ({ data: g.id, label: `${g.title}${g.size ? ` · ${bytes(g.size)}` : ""}` }))}
                selectedOption={sendGame || null} onChange={(o: any) => setSendGame(o.data)} />
            </PanelSectionRow>
            <PanelSectionRow>
              <DropdownItem label="To" strDefaultLabel="Pick a device" rgOptions={online.map((d) => ({ data: d.id, label: d.name }))}
                selectedOption={sendTo || null} onChange={(o: any) => setSendTo(o.data)} />
            </PanelSectionRow>
            <PanelSectionRow>
              <ButtonItem layout="below" disabled={busy || !sendGame || !online.some((d) => d.id === sendTo)}
                description="The other device copies it from this one, straight over your network (or the internet)"
                onClick={() => act("send", { peer: sendTo, game: sendGame }, `Sent: ${online.find((d) => d.id === sendTo)?.name} copies it once it says yes`)}>Send</ButtonItem>
            </PanelSectionRow>
          </>
        )}
        {s.sending.map((x, i) => {
          const size = (mine || []).find((g) => g.title === x.title)?.size || 0;
          return (
            <PanelSectionRow key={i}>
              <ProgressBarWithInfo label={`Sending ${x.title} to ${x.to}`} nProgress={size ? Math.min(100, Math.round((x.bytes * 100) / size)) : 0} indeterminate={!size}
                sOperationText={`${bytes(x.bytes)}${size ? ` of ${bytes(size)}` : ""} sent`} description={`${x.to} can pause or cancel it`} />
            </PanelSectionRow>
          );
        })}
      </PanelSection>

      {(copies.length > 0 || s.offers.length > 0) && (
        <PanelSection title="Copies">
          {s.offers.map((o) => (
            <div key={o.id}>
              <Field label={`${o.from} wants to send ${o.title}`} description={o.size ? bytes(o.size) : undefined} />
              <PanelSectionRow><ButtonItem layout="below" onClick={() => act("offer.accept", { id: o.id }, `Getting ${o.title}`)}>Get it</ButtonItem></PanelSectionRow>
              <PanelSectionRow><ButtonItem layout="below" onClick={() => act("offer.decline", { id: o.id })}>No thanks</ButtonItem></PanelSectionRow>
            </div>
          ))}
          {copies.map((j) => <Copy key={j.id} j={j} act={act} />)}
        </PanelSection>
      )}

      {s.peers.length > 0 && <Sync s={s} act={act} say={(t, bad) => setMsg({ t, bad })} />}
      {storageOn && <Storage s={s} info={info} act={act} now={now} />}
      <Pairing s={s} act={act} now={now} />
    </>
  );
}

/** Its own error boundary: whatever goes wrong inside the Home server tile, the rest of the panel stays. */
class Guard extends Component<{ children: ReactNode }, { broken: boolean }> {
  state = { broken: false };
  static getDerivedStateFromError() { return { broken: true }; }
  componentDidCatch() { /* the tile just goes away */ }
  render() { return this.state.broken ? null : this.props.children; }
}

/** Home server (docs/HOME-SERVER.md) in Game Mode: this PC's sharing and backups in short, Light mode while you play,
 *  and letting paused jobs run now. Only on a PC that's a home server; never asks for a password. */
function HomeServer() {
  const [q, setQ] = useState<HomeQuick | null>(null);
  const [now, setNow] = useState(Date.now());
  const [msg, setMsg] = useState<{ t: string; bad?: boolean } | null>(null);
  const alive = useRef(true);
  const load = () => homeServer().then((v) => { if (alive.current) { setQ(v || null); setNow(Date.now()); } }).catch(() => alive.current && setQ(null));
  useEffect(() => {
    load();
    const t = setInterval(load, HOME_POLL);
    return () => { alive.current = false; clearInterval(t); };
  }, []);
  if (!q || !homeShown(q)) return null;
  const said = (r: HomeQuick | null, ok: string) => {
    if (r && r.ok === false) setMsg({ t: r.error || "That didn't work", bad: true }); else setMsg({ t: ok });
    load();
  };
  const light = async (on: boolean) => said(await homeServerLight(on).catch(() => null),
    on ? "Light mode on: big jobs wait while you play" : "Light mode off: backups and snapshots run on time, even while you play");
  const resume = async (on: boolean) => said(await homeServerResume(on).catch(() => null),
    on ? "Paused jobs can run now (for up to 4 hours)" : "Big jobs wait for your game again");
  const paused = pausedLine(q);
  return (
    <PanelSection title="Home server">
      <Field label={q.host || "This PC"} description={homeLine(q)} />
      <Line style={q.backups.failed.length ? warn : dim}>{backupLine(q, now)}</Line>
      {q.alerts.map((a, i) => <Line key={i} style={warn}>{a}</Line>)}
      {aiLine(q) && <Line style={dim}>{aiLine(q)}</Line>}
      {aiAppsLine(q) && <Line style={dim}>{aiAppsLine(q)}</Line>}
      {remoteLine(q) && <Line style={warn}>{remoteLine(q)}</Line>}
      <PanelSectionRow>
        <ToggleField label="Light mode while you play" checked={q.lightMode} onChange={(v: boolean) => light(v)}
          description={q.lightMode ? "Big jobs (backups, snapshots) wait while you play. Sharing keeps working" : "Off: backups and snapshots run on time, even while you play"} />
      </PanelSectionRow>
      {paused && !q.resumed && <Line style={dim}>{paused}</Line>}
      {q.lightMode && q.playing && !q.resumed && q.paused.length > 0 && (
        <PanelSectionRow><ButtonItem layout="below" onClick={() => resume(true)} description="Only for now: Light mode stays on">Let paused jobs run now</ButtonItem></PanelSectionRow>
      )}
      {q.resumed && (
        <PanelSectionRow><ButtonItem layout="below" onClick={() => resume(false)} description="Paused jobs are running now">Pause them again while I play</ButtonItem></PanelSectionRow>
      )}
      {msg && <Line style={msg.bad ? warn : dim}>{msg.t}</Line>}
      <Line style={dim}>More in Desktop Mode: Settings › Home server</Line>
    </PanelSection>
  );
}

// ---- Your server (docs/SERVER-APPS.md): a paired Hearth PC using Server mode, in short (its status over Hearth Link).
// Read only here; its full dashboard is its web page or Desktop Mode's Settings › Hearth Link › Your devices.
function YourServers() {
  const [list, setList] = useState<ServerShort[]>([]);
  const alive = useRef(true);
  const load = () => servers().then((v) => { if (alive.current) setList(Array.isArray(v) ? v : []); }).catch(() => alive.current && setList([]));
  useEffect(() => { load(); const t = setInterval(load, 15000); return () => { alive.current = false; clearInterval(t); }; }, []);
  if (!list.length) return null;
  const word: Record<string, string> = { active: "running", failed: "stopped", activating: "starting" };
  return (
    <>
      {list.map((v, i) => (
        <PanelSection key={i} title={`Your server: ${v.name}`}>
          <Field label={v.online ? (v.title || "Online") : "Offline"} description={v.online ? (v.mode === "server" ? "In Server mode" : v.playing ? "Someone's playing on it" : "Not in Server mode now") : "Last known"} />
          {v.alerts.map((a, j) => <Line key={`a${j}`} style={warn}>{a}</Line>)}
          {v.services.filter((t) => t.state !== "off").map((t, j) => (
            <Line key={`s${j}`} style={t.state === "running" ? dim : warn}>{`${t.title}: ${t.chip}${t.big && t.big !== "0" ? ` · ${t.big} ${t.unit}` : ""}`}</Line>
          ))}
          {v.apps.length > 0 && <Line style={dim}>{`Server apps: ${v.apps.map((a) => `${a.name} (${word[a.state] || "starting"})`).join(", ")}`}</Line>}
        </PanelSection>
      ))}
    </>
  );
}

// ---- Discord (docs/DISCORD.md): since 1.6 Hearth's friends are Discord's. Open Discord, its "Playing" status and
// friends joining; the setup (the application ID, which Discord) is Hearth Settings › Discord in a window.
function DiscordSection() {
  const [d, setD] = useState<DiscordQuick | null>(null);
  const [msg, setMsg] = useState("");
  const alive = useRef(true);
  const load = () => discordStatus().then((v) => { if (alive.current) setD(v || null); }).catch(() => alive.current && setD(null));
  useEffect(() => { load(); const t = setInterval(load, 15000); return () => { alive.current = false; clearInterval(t); }; }, []);
  if (!d || !d.available) return null;
  const set = async (key: "enabled" | "askToJoin", on: boolean) => { const r = await discordSet(key, on).catch(() => null); if (r && r.ok === false) setMsg(r.error || "That didn't work"); load(); };
  return (
    <PanelSection title="Discord">
      <PanelSectionRow>
        <ButtonItem layout="below" onClick={async () => { const r = await discordOpen().catch(() => null); setMsg(r && r.ok ? "Opening Discord…" : (r && r.error) || "Discord didn't start"); }}
          description={d.opens ? "Your friends, chats and invites" : "Pick and install a Discord first (Set up Discord)"}>Open Discord</ButtonItem>
      </PanelSectionRow>
      {d.appId ? (
        <>
          <PanelSectionRow>
            <ToggleField label="Show what I'm playing on Discord" checked={!!d.enabled} onChange={(v: boolean) => set("enabled", v)}
              description="Rich Presence, while Discord runs" />
          </PanelSectionRow>
          <PanelSectionRow>
            <ToggleField label="Let friends ask to join" checked={!!d.askToJoin} onChange={(v: boolean) => set("askToJoin", v)}
              description="Ask to join / Join on your game in Discord: the game on their Hearth, or Play together with Remote play on" />
          </PanelSectionRow>
        </>
      ) : <Line style={dim}>"Playing" on Discord needs a Discord application ID: Set up Discord.</Line>}
      {d.invite && d.invite.playTogether && d.invite.pin && <Line>Play together PIN {d.invite.pin} (friends joining from Discord see it too)</Line>}
      <PanelSectionRow>
        <ButtonItem layout="below" onClick={async () => { const r = await discordSetup().catch(() => null); setMsg(r && r.ok ? "Opening Hearth Settings › Discord…" : "Hearth Settings didn't open"); }}>Set up Discord</ButtonItem>
      </PanelSectionRow>
      {msg && <Line style={dim}>{msg}</Line>}
    </PanelSection>
  );
}

/** Discord's notifications (and other apps') while Steam Game Mode runs, as Decky toasts: the backend's notification
 *  bridge collects them; only what each notification itself says. */
let toastSeq = 0;
// The newest notification with buttons (Hearth Player's "A disc was inserted": Play disc, Eject), for Quick Access.
let withButtons: Toast | null = null;
const buttonWatchers = new Set<() => void>();
function setWithButtons(t: Toast | null) { withButtons = t; buttonWatchers.forEach((f) => f()); }
async function press(t: Toast, key: string) {
  await notificationAction(t.id ?? 0, key).catch(() => null);
  if (withButtons === t) setWithButtons(null);
}
function startToasts(): () => void {
  let first = true;
  const t = setInterval(async () => {
    const list = await discordToasts(toastSeq).catch(() => []);
    for (const n of list || []) {
      toastSeq = Math.max(toastSeq, n.seq);
      const acts = n.actions || [];
      if (acts.length && n.id) setWithButtons(n);
      if (!first) {
        // A toast with buttons does the first one when pressed (Play disc); all of them are in Quick Access too.
        const body = acts.length ? `${n.body || n.app} · Press to ${acts[0][1].toLowerCase()} (Quick Access › Hearth Link: ${acts.map((a) => a[1]).join(", ")})` : (n.body || n.app);
        try { toaster.toast({ title: n.title || n.app, body, onClick: acts.length ? () => { press(n, acts[0][0]); } : undefined }); } catch { /* Decky has no toaster */ }
      }
    }
    first = false;
  }, 3000);
  return () => clearInterval(t);
}

/** Quick Access › Hearth Link: the newest notification that has buttons (a disc that went in: Play disc, Eject). */
function NoticeButtons() {
  const [, redraw] = useState(0);
  useEffect(() => { const f = () => redraw((x) => x + 1); buttonWatchers.add(f); return () => { buttonWatchers.delete(f); }; }, []);
  const t = withButtons;
  if (!t || !(t.actions || []).length) return null;
  return (
    <PanelSection title={t.title || t.app}>
      <Line>{t.body}</Line>
      {(t.actions || []).map(([key, label]) => (
        <PanelSectionRow key={key}>
          <ButtonItem layout="below" onClick={() => press(t, key)}>{label}</ButtonItem>
        </PanelSectionRow>
      ))}
    </PanelSection>
  );
}
// ---- end Discord

// ---- Family and friends with Moonlight (docs/HEARTH-LINK.md): the PCs that let this one connect (online or not: each is
// asked once when the panel opens, nothing polls), Connect (Moonlight through Hearth Link) and Remove; and when someone
// is connected to this PC, who, with Stop sharing now. Turning it on and adding people: Settings › Gaming › Family and friends.
type Friend = { id: string; name: string; online: boolean; sharing: boolean | null; what: string; ask: boolean };
type Friends = { friends: Friend[]; connected: { name: string; relay: boolean; until: number | null } | null; moonlight: boolean };
type Share = { on: boolean; session: { who: string; what: string; until: number | null; connected: boolean } | null };
const whatWord = (w: string) => (w === "games" ? "Games only" : "Whole desktop");
const minsLeft = (until: number | null | undefined) => {
  if (!until) return "";
  const m = Math.max(0, Math.ceil((until - Date.now()) / 60000));
  return m >= 60 ? ` · ${Math.floor(m / 60)} h ${m % 60} min left` : ` · ${m} min left`;
};
function friendLine(p: Friend): string {
  if (!p.online) return "Offline";
  if (p.sharing === false) return "Online · not letting anyone connect right now";
  return `Online · ${whatWord(p.what)}${p.ask ? " · they're asked first" : ""}`;
}
function FamilySection() {
  const [f, setF] = useState<Friends | null>(null);
  const [mine, setMine] = useState<Share | null>(null);
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState("");
  const alive = useRef(true);
  const load = (check: boolean) => {
    linkCall("moonlight.friends", check ? { check: true } : {}).then((r) => { if (alive.current && r && r.ok) setF(r.data as Friends); }).catch(() => {});
    linkCall("moonlight.share.status", {}).then((r) => { if (alive.current && r && r.ok) setMine(r.data as Share); }).catch(() => {});
  };
  useEffect(() => { load(true); return () => { alive.current = false; }; }, []);
  // Only while something's connected: the time left and whether it ended.
  const live = !!(mine?.session || f?.connected);
  useEffect(() => { if (!live) return; const t = setInterval(() => load(false), 20000); return () => clearInterval(t); }, [live]);
  const act = async (key: string, cmd: string, args: Record<string, unknown>, said: string) => {
    setBusy(key); setMsg(key.startsWith("connect:") ? "Asking… they may need to say yes on their PC" : "");
    const r = await linkCall(cmd, args).catch(() => ({ ok: false, error: "Hearth Link didn't answer" }));
    if (!alive.current) return;
    setBusy(""); setMsg(r.ok ? said : r.error || "That didn't work"); load(true);
  };
  const list = f?.friends || [];
  const sess = mine?.session;
  if (!list.length && !sess && !f?.connected) return null;
  return (
    <PanelSection title="Family and friends">
      {sess && (
        <>
          <Line>{`${sess.who} is connected to this PC`}</Line>
          <Line style={dim}>{`They can see and control it and hear its sound · ${whatWord(sess.what)}${minsLeft(sess.until)}`}</Line>
          <PanelSectionRow>
            <ButtonItem layout="below" disabled={busy === "stop"} onClick={() => act("stop", "moonlight.stop", {}, "Stopped: they were disconnected")}>Stop sharing now</ButtonItem>
          </PanelSectionRow>
        </>
      )}
      {f?.connected && (
        <PanelSectionRow>
          <ButtonItem layout="below" description={`Moonlight is open${f.connected.relay ? " · through Hearth Link's relay" : ""}${minsLeft(f.connected.until)}`}
            onClick={() => act("disconnect", "moonlight.disconnect", {}, "Disconnected")}>{`Disconnect from ${f.connected.name}`}</ButtonItem>
        </PanelSectionRow>
      )}
      {list.map((p) => (
        <Fragment key={p.id}>
          <PanelSectionRow>
            <ButtonItem layout="below" description={friendLine(p)} disabled={!p.online || p.sharing === false || !!f?.connected || !!busy}
              onClick={() => act(`connect:${p.id}`, "moonlight.connect", { id: p.id }, `Connected to ${p.name}: Moonlight is opening`)}>
              {busy === `connect:${p.id}` ? `Asking ${p.name}…` : `Connect to ${p.name}`}
            </ButtonItem>
          </PanelSectionRow>
          <PanelSectionRow>
            <ButtonItem layout="inline" disabled={!!busy} onClick={() => act(`remove:${p.id}`, "moonlight.forget", { id: p.id }, `${p.name} is off your list`)}>{`Remove ${p.name}`}</ButtonItem>
          </PanelSectionRow>
        </Fragment>
      ))}
      {f && !f.moonlight && list.length > 0 && <Line style={warn}>Moonlight isn't installed: Desktop Mode › Settings › Gaming › Remote play › Moonlight</Line>}
      {msg && <Line style={dim}>{msg}</Line>}
    </PanelSection>
  );
}
// ---- end Family and friends

export default definePlugin(() => {
  let stop: (() => void) | null = null;
  let gone = false;
  hearthOs().then((ok) => { if (ok && !gone) stop = startToasts(); });
  return {
    name: "Hearth Link",
    titleView: <div className={staticClasses.Title}>Hearth Link</div>,
    content: <HearthOnly name="Hearth Link" what="Your saves, plugins and settings on every Hearth device."><Guard><RoomsSection /></Guard><NoticeButtons /><Guard><HomeServer /></Guard><Guard><YourServers /></Guard><Panel /><Guard><FamilySection /></Guard><Guard><DiscordSection /></Guard></HearthOnly>,
    icon: <FaNetworkWired />,
    onDismount() { gone = true; if (stop) stop(); },
  };
});
