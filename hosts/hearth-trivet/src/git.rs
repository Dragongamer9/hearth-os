//! A job's code, saved the safe way (docs/TRIVET.md, "Saving code"): in a git checkout the owner picks, on the job's
//! own branch, in Trivet's own working folder (a `git worktree` under ~/.local/share/hearth-trivet/work), so his own
//! checkout is never touched. Commits are made by git with the name and email set in that checkout, with no lines
//! added (no Co-authored-by or anything like it). Sending it to GitHub uses that checkout's own way of signing in
//! (git's credential helper or ssh key): Trivet never asks for, sees or keeps a password or token, and git is never
//! allowed to stop and ask (GIT_TERMINAL_PROMPT=0, ssh BatchMode). Approve never merges into main or master.

use crate::jobs::Branch;
use crate::protocol::Block;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

fn git_in(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").env("GIT_ASKPASS", "true").env("SSH_ASKPASS", "true").env("LC_ALL", "C");
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    let out = c.output().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "git isn't installed on this PC".to_string() } else { e.to_string() })?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if e.is_empty() { format!("git {} didn't work", args.first().unwrap_or(&"")) } else { e.lines().last().unwrap_or("").to_string() })
    }
}

/// What Trivet shows about a checkout: its folder, branch, where it's sent (remote), and the name commits get.
pub fn info(dir: &str) -> Value {
    let p = Path::new(dir);
    if dir.is_empty() {
        return json!({"ok": false, "why": "No folder chosen yet"});
    }
    if !p.is_dir() {
        return json!({"ok": false, "why": format!("{dir} isn't there anymore")});
    }
    let top = match git_in(p, &["rev-parse", "--show-toplevel"]) {
        Ok(t) => t,
        Err(_) => return json!({"ok": false, "why": format!("{dir} isn't a git checkout")}),
    };
    let tp = Path::new(&top);
    let branch = git_in(tp, &["symbolic-ref", "--short", "-q", "HEAD"]).unwrap_or_default();
    let remote = git_in(tp, &["remote", "get-url", "origin"]).unwrap_or_default();
    let who = git_in(tp, &["config", "user.name"]).unwrap_or_default();
    let email = git_in(tp, &["config", "user.email"]).unwrap_or_default();
    let name = tp.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    json!({"ok": true, "path": top, "name": name, "branch": branch, "remote": remote, "who": who, "email": email, "web": web_url(&remote, "")})
}

/// A path an AI gave for a file, made safe: relative, inside the checkout, not in .git. None: not used.
pub fn safe_path(p: &str) -> Option<String> {
    let p = p.trim().trim_matches(|c| c == '`' || c == '"' || c == '\'').trim_start_matches("./");
    if p.is_empty() || p.len() > 300 || p.contains('\0') || p.contains('\\') {
        return None;
    }
    let path = Path::new(p);
    if path.is_absolute() {
        return None;
    }
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => {
                let s = s.to_str()?;
                if s == ".git" || s.is_empty() {
                    return None;
                }
                parts.push(s.to_string());
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if parts.is_empty() { None } else { Some(parts.join("/")) }
}

fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
        if o.len() >= 32 {
            break;
        }
    }
    o.trim_matches('-').to_string()
}

pub fn work_dir(job: u64) -> PathBuf {
    crate::data_dir().join("work").join(format!("job-{job}"))
}

/// The job's branch, in Trivet's own working folder, from the checkout's current branch.
pub fn start(repo: &str, job: u64, title: &str) -> Result<Branch, String> {
    let i = info(repo);
    if i["ok"] != true {
        return Err(i["why"].as_str().unwrap_or("That folder can't be used").to_string());
    }
    let top = i["path"].as_str().unwrap_or(repo).to_string();
    let base = i["branch"].as_str().unwrap_or("").to_string();
    if base.is_empty() {
        return Err(format!("{top} isn't on a branch; switch it to one first"));
    }
    let who = i["who"].as_str().unwrap_or("").to_string();
    if who.is_empty() {
        return Err(format!("git has no name set in {top} (git config user.name), so Trivet won't commit there"));
    }
    let branch = format!("trivet/job-{job}-{}", slug(title));
    let wt = work_dir(job);
    if wt.exists() {
        let _ = git_in(Path::new(&top), &["worktree", "remove", "--force", &wt.to_string_lossy()]);
        let _ = std::fs::remove_dir_all(&wt);
    }
    if let Some(d) = wt.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    git_in(Path::new(&top), &["worktree", "add", "-b", &branch, &wt.to_string_lossy(), &base])?;
    Ok(Branch { repo: top, base, branch, worktree: wt.to_string_lossy().to_string(), remote: i["remote"].as_str().unwrap_or("").to_string(), who, ..Default::default() })
}

/// Saves an answer's files to the job's branch and commits them. Ok(None): nothing new to save.
pub fn save(b: &mut Branch, files: &[Block], message: &str) -> Result<Option<(String, Vec<String>)>, String> {
    let wt = Path::new(&b.worktree);
    if !wt.is_dir() {
        return Err("The job's working folder is gone".into());
    }
    let mut written = Vec::new();
    for f in files {
        let Some(rel) = safe_path(&f.file) else { continue };
        let full = wt.join(&rel);
        if let Some(d) = full.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("Couldn't make {}: {e}", d.display()))?;
        }
        let mut body = f.code.clone();
        if !body.ends_with('\n') {
            body.push('\n');
        }
        std::fs::write(&full, body).map_err(|e| format!("Couldn't write {rel}: {e}"))?;
        written.push(rel);
    }
    if written.is_empty() {
        return Ok(None);
    }
    let mut add = vec!["add", "--"];
    add.extend(written.iter().map(|s| s.as_str()));
    git_in(wt, &add)?;
    if git_in(wt, &["diff", "--cached", "--quiet"]).is_ok() {
        return Ok(None);
    }
    git_in(wt, &["commit", "-q", "-m", message])?;
    let sha = git_in(wt, &["rev-parse", "--short", "HEAD"])?;
    b.commits.push(sha.clone());
    Ok(Some((sha, written)))
}

/// Sends the job's branch to GitHub (the checkout's own sign-in). Never the base branch.
pub fn push(b: &mut Branch) -> Result<(), String> {
    if b.remote.is_empty() {
        b.error = "This checkout has no remote, so the branch stays on this PC".into();
        return Err(b.error.clone());
    }
    match git_in(Path::new(&b.worktree), &["push", "-q", "-u", "origin", &format!("HEAD:refs/heads/{}", b.branch)]) {
        Ok(_) => {
            b.pushed = true;
            b.error.clear();
            Ok(())
        }
        Err(e) => {
            b.error = format!("Couldn't send it to GitHub: {e}");
            Err(b.error.clone())
        }
    }
}

/// The branch's files: path, lines added, lines taken out.
pub fn changes(b: &Branch) -> Vec<Value> {
    let range = format!("{}...{}", b.base, b.branch);
    git_in(Path::new(&b.repo), &["diff", "--numstat", &range])
        .map(|o| {
            o.lines()
                .filter_map(|l| {
                    let mut w = l.split('\t');
                    let a = w.next()?.parse::<i64>().unwrap_or(0);
                    let d = w.next()?.parse::<i64>().unwrap_or(0);
                    Some(json!({"path": w.next()?, "add": a, "del": d}))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The house rules Trivet can check itself on the branch (the job page's "House rules check"): each with yes, no or
/// can't tell (null) and why.
pub fn checks(b: &Branch, ci: &Value, answers_text: &str) -> Vec<Value> {
    let repo = Path::new(&b.repo);
    let range = format!("{}..{}", b.base, b.branch);
    let log = git_in(repo, &["log", "--format=%an%x1f%cn%x1f%B%x1e", &range]).unwrap_or_default();
    let commits: Vec<(String, String, String)> = log.split('\x1e').filter(|c| !c.trim().is_empty()).map(|c| {
        let mut f = c.trim_start().splitn(3, '\x1f');
        (f.next().unwrap_or("").to_string(), f.next().unwrap_or("").to_string(), f.next().unwrap_or("").to_string())
    }).collect();
    let mut out = Vec::new();
    let only_owner = commits.iter().all(|(a, c, _)| a == &b.who && c == &b.who);
    out.push(json!({"label": format!("Committed only as {}", if b.who.is_empty() { "you" } else { &b.who }), "ok": if commits.is_empty() { Value::Null } else { json!(only_owner) },
        "why": if commits.is_empty() { "No commits yet".to_string() } else if only_owner { format!("{} commits, all as {}", commits.len(), b.who) } else { "A commit has another name".to_string() }}));
    let attrib = commits.iter().any(|(_, _, m)| { let l = m.to_lowercase(); l.contains("co-authored-by") || l.contains("claude-session") || l.contains("generated with") });
    out.push(json!({"label": "No attribution lines", "ok": if commits.is_empty() { Value::Null } else { json!(!attrib) }, "why": if attrib { "A commit message has an attribution line" } else { "" }}));
    let ci_known = ci["known"] == true;
    out.push(json!({"label": "Built and tested in CI only", "ok": if ci_known { json!(ci["status"].is_string()) } else { Value::Null }, "why": if ci_known { ci["name"].as_str().unwrap_or("").to_string() } else { ci["why"].as_str().unwrap_or("Can't tell: no CI run seen").to_string() }}));
    let tagged = git_in(repo, &["tag", "--contains", &b.branch]).map(|t| !t.trim().is_empty()).unwrap_or(false);
    let in_main = ["origin/main", "origin/master", "main", "master"].iter().any(|m| git_in(repo, &["merge-base", "--is-ancestor", &b.branch, m]).is_ok() && git_in(repo, &["rev-parse", "--verify", "-q", m]).is_ok() && !commits.is_empty());
    out.push(json!({"label": "Nothing merged or released", "ok": !(tagged || in_main), "why": if tagged { "A tag points at the job's commits" } else if in_main { "The job's commits are in main" } else { "" }}));
    let diff = git_in(repo, &["diff", "-U0", &format!("{}...{}", b.base, b.branch)]).unwrap_or_default();
    let version = diff.lines().any(|l| (l.starts_with('+') || l.starts_with('-')) && !l.starts_with("+++") && !l.starts_with("---") && {
        let t = l[1..].trim_start();
        t.starts_with("version = \"") || t.starts_with("\"version\":") || t.contains("<Version>") || t.starts_with("versionName") || t.starts_with("versionCode")
    });
    out.push(json!({"label": "No version number picked", "ok": !version, "why": if version { "A version line changed" } else { "" }}));
    let files = changes(b);
    let fixes = { let l = answers_text.to_lowercase(); l.contains("bug") || l.contains(" fix") || commits.iter().any(|(_, _, m)| m.to_lowercase().contains("fix")) };
    let tested = files.iter().any(|f| f["path"].as_str().map(|p| p.to_lowercase().contains("test")).unwrap_or(false));
    out.push(json!({"label": "Every bug fix has a test", "ok": if !fixes { json!(true) } else { json!(tested) }, "why": if fixes && !tested { "A fix came without a test file" } else { "" }}));
    out
}

/// Approve: merges the job's branch into the branch it came from (never main or master), and sends that to GitHub
/// when the checkout has a remote. Releases nothing. Ok: what happened, in plain words.
pub fn approve(b: &mut Branch, job: u64, title: &str) -> Result<String, String> {
    if ["main", "master"].contains(&b.base.as_str()) {
        return Err(format!("Trivet never merges into {}: that's for you to do", b.base));
    }
    let repo = Path::new(&b.repo);
    let open = git_in(repo, &["worktree", "list", "--porcelain"]).unwrap_or_default().lines().any(|l| l == format!("branch refs/heads/{}", b.base));
    if b.remote.is_empty() && open {
        return Err(format!("{} is open in your checkout and has no GitHub to send to: merge it there with git merge {}", b.base, b.branch));
    }
    let tmp = crate::data_dir().join("work").join(format!("merge-{job}"));
    let _ = git_in(repo, &["worktree", "remove", "--force", &tmp.to_string_lossy()]);
    let _ = std::fs::remove_dir_all(&tmp);
    let start = if b.remote.is_empty() {
        b.base.clone()
    } else {
        git_in(repo, &["fetch", "-q", "origin", &b.base])?;
        format!("origin/{}", b.base)
    };
    git_in(repo, &["worktree", "add", "--detach", &tmp.to_string_lossy(), &start])?;
    let t = tmp.as_path();
    let r = (|| -> Result<String, String> {
        git_in(t, &["merge", "--no-ff", "-q", "-m", &format!("Merge Trivet job {job}: {title}"), &b.branch])?;
        let sha = git_in(t, &["rev-parse", "HEAD"])?;
        let mut said = Vec::new();
        if !b.remote.is_empty() {
            git_in(t, &["push", "-q", "origin", &format!("HEAD:refs/heads/{}", b.base)])?;
            said.push(format!("Merged into {} on GitHub", b.base));
        }
        // the local branch moves too, unless it's open in a checkout (then the owner pulls it there)
        if open {
            said.push(format!("{} is open in your checkout: pull there to get it", b.base));
        } else {
            git_in(repo, &["branch", "-f", &b.base, &sha])?;
            if b.remote.is_empty() {
                said.push(format!("Merged into {} on this PC", b.base));
            }
        }
        Ok(said.join(". "))
    })();
    let _ = git_in(repo, &["worktree", "remove", "--force", &tmp.to_string_lossy()]);
    if r.is_ok() {
        b.merged = true;
    }
    r
}

/// The branch's page on GitHub (or the repo's when `branch` is empty); "" for other remotes.
pub fn web_url(remote: &str, branch: &str) -> String {
    let r = remote.trim().trim_end_matches(".git");
    let rest = r.strip_prefix("git@github.com:").or_else(|| r.strip_prefix("https://github.com/")).or_else(|| r.strip_prefix("ssh://git@github.com/"));
    match rest {
        Some(p) if p.split('/').count() == 2 => if branch.is_empty() { format!("https://github.com/{p}") } else { format!("https://github.com/{p}/tree/{branch}") },
        _ => String::new(),
    }
}

/// The newest CI run for the branch, from the GitHub CLI when it's installed and signed in (its own sign-in: Trivet
/// never handles it). {known: false, why} when it can't tell.
pub fn ci(b: &Branch) -> Value {
    if !b.pushed {
        return json!({"known": false, "why": "Not sent to GitHub yet"});
    }
    let out = Command::new("gh")
        .current_dir(&b.worktree)
        .args(["run", "list", "--branch", &b.branch, "--limit", "5", "--json", "databaseId,status,conclusion,name,url,workflowName,displayTitle"])
        .env("GH_PROMPT_DISABLED", "1")
        .output();
    let out = match out {
        Ok(o) if o.status.success() => o,
        Ok(o) => return json!({"known": false, "why": format!("GitHub's gh command didn't answer: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("not signed in?"))}),
        Err(_) => return json!({"known": false, "why": "Can't tell: GitHub's gh command isn't on this PC"}),
    };
    let runs: Value = serde_json::from_slice(&out.stdout).unwrap_or(json!([]));
    let Some(r) = runs.as_array().and_then(|a| a.first()) else { return json!({"known": false, "why": "No CI run for this branch yet"}) };
    let status = if r["status"] == "completed" { r["conclusion"].as_str().unwrap_or("done").to_string() } else { "running".to_string() };
    json!({"known": true, "status": status, "name": r["workflowName"].as_str().or(r["name"].as_str()).unwrap_or(""), "url": r["url"], "id": r["databaseId"], "runs": runs.clone()})
}

/// A picture CI made for the branch (an artifact with "shot" or "picture" in its name), downloaded once; its path.
pub fn ci_picture(b: &Branch, run_id: i64) -> Option<PathBuf> {
    let dir = crate::data_dir().join("ci").join(format!("{run_id}"));
    let find = |d: &Path| -> Option<PathBuf> {
        let mut stack = vec![d.to_path_buf()];
        let mut found: Vec<PathBuf> = Vec::new();
        while let Some(x) = stack.pop() {
            for e in std::fs::read_dir(&x).ok()?.flatten() {
                let p = e.path();
                if p.is_dir() { stack.push(p) } else if p.extension().map(|e| e == "png").unwrap_or(false) { found.push(p) }
            }
        }
        found.sort();
        found.into_iter().next()
    };
    if let Some(p) = find(&dir) {
        return Some(p);
    }
    let _ = std::fs::create_dir_all(&dir);
    for pat in ["*shot*", "*picture*", "*screens*"] {
        let _ = Command::new("gh").current_dir(&b.worktree).args(["run", "download", &run_id.to_string(), "-D", &dir.to_string_lossy(), "-p", pat]).env("GH_PROMPT_DISABLED", "1").output();
        if let Some(p) = find(&dir) {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_from_answers_are_kept_inside() {
        assert_eq!(safe_path("hosts/android/truck/StereoCard.kt").as_deref(), Some("hosts/android/truck/StereoCard.kt"));
        assert_eq!(safe_path("`./src/a.rs`").as_deref(), Some("src/a.rs"));
        assert_eq!(safe_path("../etc/passwd"), None);
        assert_eq!(safe_path("/etc/passwd"), None);
        assert_eq!(safe_path("a/../../b"), None);
        assert_eq!(safe_path(".git/hooks/pre-commit"), None);
        assert_eq!(safe_path("x/.git/config"), None);
        assert_eq!(safe_path(""), None);
    }

    #[test]
    fn github_pages() {
        assert_eq!(web_url("git@github.com:Dragongamer9/hearth-os.git", "trivet/job-1"), "https://github.com/Dragongamer9/hearth-os/tree/trivet/job-1");
        assert_eq!(web_url("https://github.com/Dragongamer9/hearth-os", ""), "https://github.com/Dragongamer9/hearth-os");
        assert_eq!(web_url("https://gitlab.com/x/y.git", "b"), "");
    }

    fn sh(dir: &Path, args: &[&str]) {
        assert!(Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success(), "git {args:?}");
    }

    #[test]
    fn a_jobs_branch_commits_as_the_checkouts_name_and_approve_never_touches_main() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_DATA_HOME", d.path().join("data"));
        let repo = d.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, &["init", "-q", "-b", "feature/hearth-truck"]);
        sh(&repo, &["config", "user.name", "Dragongamer9"]);
        sh(&repo, &["config", "user.email", "Dragongamer9@users.noreply.github.com"]);
        std::fs::write(repo.join("README"), "x\n").unwrap();
        sh(&repo, &["add", "README"]);
        sh(&repo, &["commit", "-q", "-m", "first"]);
        let mut b = start(&repo.to_string_lossy(), 14, "Hearth Truck: add a Stock stereo card").unwrap();
        assert_eq!(b.branch, "trivet/job-14-hearth-truck-add-a-stock-stereo");
        assert_eq!(b.base, "feature/hearth-truck");
        let files = vec![
            Block { file: "src/StereoCard.kt".into(), lang: "kotlin".into(), code: "fun a() {}".into() },
            Block { file: "../escape.txt".into(), lang: String::new(), code: "no".into() },
        ];
        let (_, written) = save(&mut b, &files, "Job 14: ChatGPT's card").unwrap().unwrap();
        assert_eq!(written, vec!["src/StereoCard.kt".to_string()]);
        assert!(!d.path().join("data/hearth-trivet/work/escape.txt").exists());
        assert!(save(&mut b, &files, "again").unwrap().is_none(), "nothing new, no commit");
        let who = git_in(Path::new(&b.worktree), &["log", "-1", "--format=%an|%cn|%B"]).unwrap();
        assert_eq!(who.trim(), "Dragongamer9|Dragongamer9|Job 14: ChatGPT's card");
        assert!(changes(&b).iter().any(|f| f["path"] == "src/StereoCard.kt" && f["add"] == 1));
        let c = checks(&b, &json!({"known": false, "why": "x"}), "");
        assert_eq!(c[0]["ok"], true);
        assert_eq!(c[1]["ok"], true);
        assert!(push(&mut b).is_err(), "no remote: stays on this PC");
        // the base is open in the owner's checkout: Approve says so and leaves it alone
        assert!(approve(&mut b, 14, "t").unwrap_err().contains("merge it there"));
        assert_eq!(git_in(&repo, &["log", "-1", "--format=%s"]).unwrap(), "first");
        assert!(!b.merged);
        let mut m = b.clone();
        m.base = "main".into();
        assert!(approve(&mut m, 14, "t").unwrap_err().contains("never merges into main"));
        std::env::remove_var("XDG_DATA_HOME");
    }
}
