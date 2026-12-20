// Network folders of the library (a NAS share): Baladeur connects them itself, without going through Casier first.
//
// The tracks of a share are known to the core by their gvfs path ($XDG_RUNTIME_DIR/gvfs/smb-share:server=nas,share=music,
// user=ana/...), which only exists while the share is mounted. Baladeur remembers the network location (smb://ana@nas/music)
// and, when its folder is missing, mounts it with `gio mount`, the same mechanism as Casier (src/volumes.rs of fili-file):
// the questions of gio (user, domain, password) are answered on its standard input, and the password comes from the user's
// keyring through `secret-tool`, under the same attributes as Casier's (service=casier host=… user=…). So a password Casier
// kept connects Baladeur too, and one typed in Baladeur with "Remember" serves Casier. The password never goes in an argument
// or a file of ours. Once mounted, gvfs gives back the same folder, so the paths of the library are valid again.
// Without Qt: tested by cargo test with fake `gio` and `secret-tool` scripts (no real share is ever mounted by the tests).
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

// An SMB share: the part of a location that gets mounted
#[derive(Clone, Debug, PartialEq, Eq)]
// `share` is the SMB word for the shared folder of the host
#[allow(clippy::struct_field_names)]
pub struct Share {
    pub host: String,
    pub share: String,
    pub user: String,
}

impl Share {
    // "smb://ana@nas/music" (no password, ever)
    pub fn uri(&self) -> String {
        if self.user.is_empty() {
            format!("smb://{}/{}", self.host, self.share)
        } else {
            format!("smb://{}@{}/{}", self.user, self.host, self.share)
        }
    }
}

// Why a mount failed: no password is known (the user is asked for it), the password was refused (asked again, with the
// reason), or anything else (told as is)
#[derive(Debug, PartialEq, Eq)]
pub enum MountError {
    NeedPassword,
    Auth,
    Failed(String),
}

impl MountError {
    // Whether the user is asked for the password
    pub fn asks_password(&self) -> bool {
        matches!(self, MountError::NeedPassword | MountError::Auth)
    }

    pub fn text(&self) -> String {
        match self {
            MountError::NeedPassword => String::new(),
            MountError::Auth => crate::i18n::tr("Wrong user name or password").to_string(),
            MountError::Failed(e) => e.clone(),
        }
    }
}

pub fn gvfs_dir() -> PathBuf {
    let runtime = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| format!("/run/user/{}", crate::sys::uid()));
    PathBuf::from(runtime).join("gvfs")
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16).and_then(|d| u8::try_from(d).ok());
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// The share of a gvfs folder name: "smb-share:server=nas,share=music,user=ana"
pub fn parse_entry(name: &str) -> Option<Share> {
    let fields = name.strip_prefix("smb-share:")?;
    let field = |k: &str| fields.split(',').find_map(|p| p.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    let share = Share { host: field("server"), share: field("share"), user: field("user") };
    (!share.host.is_empty() && !share.share.is_empty()).then_some(share)
}

// smb://[user[:password]@]host/share/rest -> the share and the rest ("" for the share itself); the domain of
// "DOMAIN;user" is left with the user, as gio takes it
pub fn parse_uri(uri: &str) -> Option<(Share, String)> {
    let rest = uri.trim().strip_prefix("smb://")?;
    let (auth, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (user, host) = match auth.rsplit_once('@') {
        Some((u, h)) => (decode(u.split(':').next().unwrap_or("")), h.to_string()),
        None => (String::new(), auth.to_string()),
    };
    let path = path.trim_matches('/');
    let (share, sub) = path.split_once('/').unwrap_or((path, ""));
    let share = Share { host, share: decode(share), user };
    (!share.host.is_empty() && !share.share.is_empty()).then(|| (share, decode(sub.trim_matches('/'))))
}

// A path inside a gvfs SMB folder (mounted or not) -> the share and the rest
pub fn share_of_path(path: &str, gvfs: &Path) -> Option<(Share, String)> {
    let rest = Path::new(path).strip_prefix(gvfs).ok()?.to_str()?;
    let (name, sub) = rest.split_once('/').unwrap_or((rest, ""));
    Some((parse_entry(name)?, sub.trim_matches('/').to_string()))
}

// The network location of a library folder or file: a smb:// address or a gvfs path, as an address with its rest
pub fn location(target: &str, gvfs: &Path) -> Option<(Share, String)> {
    parse_uri(target).or_else(|| share_of_path(target, gvfs))
}

fn same_share(a: &Share, mounted: &Share) -> bool {
    // gvfs may write the names in another case ("Ana" typed "ana"); a share asked without a user matches any mount of it
    a.host.eq_ignore_ascii_case(&mounted.host)
        && a.share.eq_ignore_ascii_case(&mounted.share)
        && (a.user.is_empty() || a.user.eq_ignore_ascii_case(&mounted.user))
}

// The gvfs folder of the share while it is mounted
pub fn mounted_root(share: &Share, gvfs: &Path) -> Option<PathBuf> {
    std::fs::read_dir(gvfs)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_str().and_then(parse_entry).is_some_and(|m| same_share(share, &m)))
        .map(|e| e.path())
}

// The local path of a location (address or gvfs path) while its share is mounted
pub fn local_path(target: &str, gvfs: &Path) -> Option<String> {
    let (share, rest) = location(target, gvfs)?;
    let root = mounted_root(&share, gvfs)?;
    Some(if rest.is_empty() { root } else { root.join(rest) }.display().to_string())
}

// The address to remember for a location: "smb://ana@nas/music/Jazz"
pub fn network_uri(target: &str, gvfs: &Path) -> Option<String> {
    let (share, rest) = location(target, gvfs)?;
    Some(if rest.is_empty() { share.uri() } else { format!("{}/{rest}", share.uri()) })
}

// ---- keyring (shared with Casier) -----------------------------------------------------------------------------------

fn attributes(host: &str, user: &str) -> [String; 6] {
    ["service", "casier", "host", host, "user", user].map(String::from)
}

pub fn lookup_with(program: &str, host: &str, user: &str) -> Option<String> {
    if host.is_empty() || user.is_empty() {
        return None;
    }
    let out = Command::new(program)
        .arg("lookup")
        .args(attributes(host, user))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let password = String::from_utf8_lossy(&out.stdout).trim_end_matches(['\n', '\r']).to_string();
    (out.status.success() && !password.is_empty()).then_some(password)
}

pub fn store_with(program: &str, host: &str, user: &str, password: &str) -> Result<(), String> {
    let mut child = Command::new(program)
        .arg("store")
        .arg(format!("--label=Casier: {user}@{host}"))
        .args(attributes(host, user))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(password.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

// ---- gio mount --------------------------------------------------------------------------------------------------------

// Answer to a question of `gio mount` ("User [ana]: ", "Domain [WORKGROUP]: ", "Password: ", "Anonymous? (y/n) "); None
// when the text is not a pending question. An empty default (Enter) keeps what gio proposes.
pub fn answer(prompt: &str, user: &str, password: &str) -> Option<String> {
    let line = prompt.rsplit('\n').next().unwrap_or("");
    if !line.ends_with(": ") && !line.ends_with("(y/n) ") && !line.ends_with("(y/n)? ") {
        return None;
    }
    let l = line.to_lowercase();
    Some(if l.contains("anonymous") {
        "n".into()
    } else if l.starts_with("user") {
        user.into()
    } else if l.starts_with("password") {
        password.into()
    } else {
        String::new()
    })
}

// Runs `program mount URI` (gio) and answers its questions. Asked for a password it does not have, or asked a second time (the
// first was refused): MountError::Auth at once. "Already mounted" is a success. Gives up after `limit`.
pub fn run_gio(program: &[String], uri: &str, user: &str, password: &str, limit: Duration) -> Result<(), MountError> {
    let mut child = Command::new(&program[0])
        .args(&program[1..])
        .args(["mount", uri])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| MountError::Failed(e.to_string()))?;
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 512];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                return;
            }
        }
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let stop = |child: &mut std::process::Child, e: MountError| {
        let _ = child.kill();
        let _ = child.wait();
        Err(e)
    };
    let (mut seen, start, mut passwords) = (String::new(), Instant::now(), 0);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {}
            Err(e) => return stop(&mut child, MountError::Failed(e.to_string())),
        }
        if start.elapsed() > limit {
            return stop(&mut child, MountError::Failed(crate::i18n::tr("The server did not answer").to_string()));
        }
        let Ok(chunk) = rx.recv_timeout(Duration::from_millis(50)) else { continue };
        seen.push_str(&String::from_utf8_lossy(&chunk));
        let Some(reply) = answer(&seen, user, password) else { continue };
        if seen.rsplit('\n').next().unwrap_or("").to_lowercase().starts_with("password") {
            passwords += 1;
            if password.is_empty() {
                return stop(&mut child, MountError::NeedPassword);
            }
            if passwords > 1 {
                return stop(&mut child, MountError::Auth);
            }
        }
        log::debug!("gio asked {:?}", seen.rsplit('\n').next().unwrap_or(""));
        let _ = writeln!(stdin, "{reply}");
        let _ = stdin.flush();
        seen.clear();
    };
    let msg = err.join().unwrap_or_default();
    if status.success() || msg.contains("already mounted") {
        return Ok(());
    }
    let low = msg.to_lowercase();
    if low.contains("permission denied") || low.contains("password") || low.contains("logon failure") {
        return Err(MountError::Auth);
    }
    let text = msg.trim().rsplit(": ").next().unwrap_or("").trim().to_string();
    Err(MountError::Failed(if text.is_empty() { crate::i18n::tr("The share could not be connected").to_string() } else { text }))
}

// The tools a mount uses; tests put fake scripts in their place
pub struct Tools {
    pub gio: Vec<String>,
    pub secret_tool: String,
    pub gvfs: PathBuf,
    pub limit: Duration,
}

impl Tools {
    pub fn system() -> Self {
        // stdbuf -o0: gio's questions end without a newline, a buffered stdout would never show them
        let unbuffered = Command::new("stdbuf").arg("--version").stdout(Stdio::null()).status().is_ok_and(|s| s.success());
        let gio = if unbuffered { vec!["stdbuf".into(), "-o0".into(), "gio".into()] } else { vec!["gio".into()] };
        Tools { gio, secret_tool: "secret-tool".into(), gvfs: gvfs_dir(), limit: Duration::from_secs(60) }
    }
}

// Mounts the share of `target` (address or gvfs path) and returns the local path of the target. Without a password, the one
// the keyring keeps for this user on this host is used; `remember` keeps a typed password that worked in the keyring.
pub fn mount_with(tools: &Tools, target: &str, user: &str, password: &str, remember: bool) -> Result<String, MountError> {
    let Some((mut share, _)) = location(target, &tools.gvfs) else {
        return Err(MountError::Failed(crate::i18n::tr("Not a network folder").to_string()));
    };
    if !user.is_empty() {
        share.user = user.to_string();
    }
    if let Some(path) = local_path(&rebased(target, &share, &tools.gvfs), &tools.gvfs) {
        return Ok(path);
    }
    let kept = if password.is_empty() { lookup_with(&tools.secret_tool, &share.host, &share.user) } else { None };
    let pass = kept.as_deref().unwrap_or(password);
    log::info!("connecting {} (password {})", share.uri(), if pass.is_empty() { "none" } else { "given" });
    run_gio(&tools.gio, &share.uri(), &share.user, pass, tools.limit)?;
    if remember
        && kept.is_none()
        && !password.is_empty()
        && !share.user.is_empty()
        && let Err(e) = store_with(&tools.secret_tool, &share.host, &share.user, password)
    {
        log::warn!("the password could not be kept in the keyring: {e}");
    }
    local_path(&rebased(target, &share, &tools.gvfs), &tools.gvfs)
        .ok_or_else(|| MountError::Failed(crate::i18n::tr("Connected, but the folder was not found").to_string()))
}

// The target as an address on `share` (a user typed in the password dialog replaces the one of the address)
fn rebased(target: &str, share: &Share, gvfs: &Path) -> String {
    let rest = location(target, gvfs).map(|(_, r)| r).unwrap_or_default();
    if rest.is_empty() { share.uri() } else { format!("{}/{rest}", share.uri()) }
}

// ---- remembered locations ---------------------------------------------------------------------------------------------
// ~/.local/state/filigrane/fili-music-network: one address per line (never a password), the most recent first

pub fn read_locations(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("smb://"))
        .map(String::from)
        .collect()
}

pub fn remember_location(file: &Path, uri: &str) {
    let uri = uri.trim().to_string();
    if !uri.starts_with("smb://") {
        return;
    }
    let mut list = read_locations(file);
    list.retain(|u| *u != uri);
    list.insert(0, uri);
    list.truncate(20);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, list.join("\n") + "\n");
}

// The shares the library needs: the folders of the library's sources (gvfs paths kept by the core, or addresses), one
// entry per share, each with whether it is mounted now
pub fn needed_shares(sources: &[String], gvfs: &Path) -> Vec<(Share, bool)> {
    let mut out: Vec<Share> = Vec::new();
    for target in sources {
        if let Some((share, _)) = location(target, gvfs)
            && !out.iter().any(|s| same_share(s, &share) && same_share(&share, s))
        {
            out.push(share);
        }
    }
    out.into_iter().map(|s| {
        let mounted = mounted_root(&s, gvfs).is_some();
        (s, mounted)
    }).collect()
}

// The folders of the library's sources, read from the core's database (read only)
pub fn source_paths(db: &str) -> Vec<String> {
    use rusqlite::{Connection, OpenFlags};
    let Ok(conn) = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY) else { return vec![] };
    let Ok(mut stmt) = conn.prepare("SELECT path FROM sources WHERE path IS NOT NULL") else { return vec![] };
    stmt.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fili-music-net-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // Linux refuses to run a file still open for writing by a process started beside it: wait until it runs
    fn script(dir: &Path, name: &str, body: &str) -> String {
        let p = dir.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        for _ in 0..500 {
            match Command::new(&p).arg("--probe").stdout(Stdio::null()).stderr(Stdio::null()).status() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(10)),
                _ => break,
            }
        }
        p.display().to_string()
    }

    // A fake gio: "mount URI" asks the user and the password and, when the password is right, creates the gvfs folder
    fn fake_gio(dir: &Path, gvfs: &Path, good: &str) -> String {
        script(
            dir,
            "gio",
            &format!(
                "[ \"$1\" = mount ] || exit 0\necho \"$2\" >> '{d}/mounted'\nprintf 'Authentication Required\\nUser [ana]: '\nread u\nprintf 'Domain [WORKGROUP]: '\nread dom\nprintf 'Password: '\nread p\nif [ \"$p\" = '{good}' ]; then mkdir -p '{g}/smb-share:server=nas,share=music,user='\"$u\"; exit 0; fi\nprintf 'Password: '\nread p\necho 'gio: smb://nas/music: Failed to mount Windows share: Permission denied' >&2\nexit 2",
                d = dir.display(),
                g = gvfs.display()
            ),
        )
    }

    fn fake_secret(dir: &Path, kept: Option<&str>) -> String {
        let lookup = match kept {
            Some(p) => format!("printf '{p}'"),
            None => "exit 1".into(),
        };
        script(
            dir,
            "secret-tool",
            &format!("case \"$1\" in\n store) cat > '{d}/stored'; echo \"$@\" > '{d}/args';;\n lookup) {lookup};;\nesac", d = dir.display()),
        )
    }

    fn tools(dir: &Path, gio: String, secret: String) -> Tools {
        Tools { gio: vec![gio], secret_tool: secret, gvfs: dir.join("gvfs"), limit: Duration::from_secs(10) }
    }

    #[test]
    fn a_gvfs_folder_name_gives_its_share() {
        let s = parse_entry("smb-share:server=10.0.0.5,share=backup,user=Ana").unwrap();
        assert_eq!(s.uri(), "smb://Ana@10.0.0.5/backup");
        assert_eq!(parse_entry("smb-share:server=nas,share=music").unwrap().uri(), "smb://nas/music");
        assert_eq!(parse_entry("sftp:host=nas"), None);
        assert_eq!(parse_entry("smb-share:server=nas"), None);
    }

    #[test]
    fn an_address_gives_the_share_and_the_rest_without_the_password() {
        let (s, rest) = parse_uri("smb://ana:secret@nas/music/Jazz/Miles%20Davis/").unwrap();
        assert_eq!((s.host.as_str(), s.share.as_str(), s.user.as_str()), ("nas", "music", "ana"));
        assert_eq!(rest, "Jazz/Miles Davis");
        assert_eq!(parse_uri("smb://nas/music").unwrap().1, "");
        assert_eq!(parse_uri("smb://nas/"), None);
        assert_eq!(parse_uri("/home/ana/Music"), None);
    }

    #[test]
    fn the_transient_gvfs_path_becomes_the_address_to_remember() {
        let gvfs = Path::new("/run/user/1000/gvfs");
        let p = "/run/user/1000/gvfs/smb-share:server=10.0.0.5,share=backup,user=Ana/Music";
        assert_eq!(network_uri(p, gvfs).as_deref(), Some("smb://Ana@10.0.0.5/backup/Music"));
        assert_eq!(network_uri("smb://nas/music", gvfs).as_deref(), Some("smb://nas/music"));
        assert_eq!(network_uri("/home/ana/Music", gvfs), None);
        assert_eq!(network_uri("/run/user/1000/gvfs/sftp:host=nas/x", gvfs), None);
    }

    #[test]
    fn a_mounted_share_is_found_whatever_the_case_gvfs_wrote() {
        let dir = scratch("found");
        let gvfs = dir.join("gvfs");
        fs::create_dir_all(gvfs.join("smb-share:server=nas,share=music,user=Ana/Jazz")).unwrap();
        assert_eq!(
            local_path("smb://ana@NAS/Music/Jazz", &gvfs),
            Some(gvfs.join("smb-share:server=nas,share=music,user=Ana/Jazz").display().to_string())
        );
        // No user asked: any mount of the share; another user: not this one
        assert!(local_path("smb://nas/music", &gvfs).is_some());
        assert_eq!(local_path("smb://bob@nas/music", &gvfs), None);
        assert_eq!(local_path("smb://ana@nas/other", &gvfs), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn questions_of_gio_get_their_answer() {
        assert_eq!(answer("Authentication Required\nUser [ana]: ", "ana", "pw").as_deref(), Some("ana"));
        assert_eq!(answer("Domain [WORKGROUP]: ", "ana", "pw").as_deref(), Some(""));
        assert_eq!(answer("Password: ", "ana", "pw").as_deref(), Some("pw"));
        assert_eq!(answer("Anonymous? (y/n) ", "ana", "pw").as_deref(), Some("n"));
        assert_eq!(answer("Authentication Required\n", "ana", "pw"), None);
    }

    #[test]
    fn the_password_kept_in_the_keyring_mounts_the_share() {
        let dir = scratch("kept");
        let t = tools(&dir, fake_gio(&dir, &dir.join("gvfs"), "s3cret"), fake_secret(&dir, Some("s3cret")));
        let path = mount_with(&t, "smb://ana@nas/music/Jazz", "", "", false).unwrap();
        assert!(path.ends_with("smb-share:server=nas,share=music,user=ana/Jazz"), "{path}");
        // The share is mounted, not the folder inside it, and never with the password in the address
        assert_eq!(fs::read_to_string(dir.join("mounted")).unwrap().trim(), "smb://ana@nas/music");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unmounted_gvfs_path_of_the_library_is_mounted_again() {
        let dir = scratch("gvfs-path");
        let gvfs = dir.join("gvfs");
        let t = tools(&dir, fake_gio(&dir, &gvfs, "pw"), fake_secret(&dir, Some("pw")));
        let lost = gvfs.join("smb-share:server=nas,share=music,user=ana/Rock/a.flac");
        assert_eq!(mount_with(&t, &lost.display().to_string(), "", "", false).unwrap(), lost.display().to_string());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn no_password_anywhere_asks_the_user_instead_of_waiting() {
        let dir = scratch("none");
        let t = tools(&dir, fake_gio(&dir, &dir.join("gvfs"), "pw"), fake_secret(&dir, None));
        let start = Instant::now();
        assert_eq!(mount_with(&t, "smb://ana@nas/music", "", "", false), Err(MountError::NeedPassword));
        assert!(start.elapsed() < Duration::from_secs(5));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_refused_password_is_not_sent_twice() {
        let dir = scratch("wrong");
        let t = tools(&dir, fake_gio(&dir, &dir.join("gvfs"), "pw"), fake_secret(&dir, None));
        assert_eq!(mount_with(&t, "smb://ana@nas/music", "", "nope", true), Err(MountError::Auth));
        // Nothing kept for a password that did not work
        assert!(!dir.join("stored").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_typed_password_that_works_goes_to_the_keyring_through_stdin() {
        let dir = scratch("remember");
        let t = tools(&dir, fake_gio(&dir, &dir.join("gvfs"), "s3cret pass"), fake_secret(&dir, None));
        mount_with(&t, "smb://nas/music", "ana", "s3cret pass", true).unwrap();
        assert_eq!(fs::read_to_string(dir.join("stored")).unwrap(), "s3cret pass");
        let args = fs::read_to_string(dir.join("args")).unwrap();
        assert!(args.contains("service casier host nas user ana") && !args.contains("s3cret"), "{args}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn already_mounted_is_a_success_and_other_errors_are_told() {
        let dir = scratch("errors");
        let already = script(&dir, "gio-already", "echo 'gio: smb://nas/music: Location is already mounted' >&2; exit 2");
        assert_eq!(run_gio(&[already], "smb://nas/music", "", "", Duration::from_secs(5)), Ok(()));
        let down = script(&dir, "gio-down", "echo 'gio: smb://nas/music: Failed to mount Windows share: Connection timed out' >&2; exit 2");
        assert_eq!(
            run_gio(&[down], "smb://nas/music", "", "", Duration::from_secs(5)),
            Err(MountError::Failed("Connection timed out".into()))
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_server_that_never_answers_is_given_up() {
        let dir = scratch("slow");
        let slow = script(&dir, "gio-slow", "[ \"$1\" = mount ] && exec sleep 30");
        let start = Instant::now();
        assert!(matches!(run_gio(&[slow], "smb://nas/music", "", "", Duration::from_millis(300)), Err(MountError::Failed(_))));
        assert!(start.elapsed() < Duration::from_secs(5));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn locations_are_remembered_once_most_recent_first() {
        let dir = scratch("remembered");
        let file = dir.join("net");
        remember_location(&file, "smb://ana@nas/music");
        remember_location(&file, "smb://nas/films");
        remember_location(&file, "smb://ana@nas/music");
        remember_location(&file, "/home/ana/Music");
        assert_eq!(read_locations(&file), ["smb://ana@nas/music", "smb://nas/films"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_shares_the_library_needs_say_whether_they_are_mounted() {
        let dir = scratch("needed");
        let gvfs = dir.join("gvfs");
        fs::create_dir_all(gvfs.join("smb-share:server=nas,share=films,user=ana")).unwrap();
        let sources = vec![
            "smb://ana@nas/music/Jazz".to_string(),
            gvfs.join("smb-share:server=nas,share=music,user=ana/Rock").display().to_string(),
            gvfs.join("smb-share:server=nas,share=films,user=ana").display().to_string(),
            "/home/ana/Music".to_string(),
        ];
        let needed = needed_shares(&sources, &gvfs);
        let summary: Vec<(String, bool)> = needed.into_iter().map(|(s, m)| (s.uri(), m)).collect();
        assert_eq!(summary, [("smb://ana@nas/music".to_string(), false), ("smb://ana@nas/films".to_string(), true)]);
        let _ = fs::remove_dir_all(dir);
    }
}
