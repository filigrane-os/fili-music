// fili-music: Baladeur, the music player of Filigrane. Without arguments it opens the window (Qt Quick, like Casier); the
// library, the playback and the queue are tornade-core's. `ctl` sends commands to an open window (menu of the fili-bar).
use fili_ui as _;

// The cxx-qt bridge: its generated glue is unsafe by nature (cxx-qt-build accepts no attribute on the bridge itself, hence
// on the module); the hand-written code of the file has no unsafe block. The generated constructor returns a Box.
#[allow(unsafe_code, clippy::unnecessary_box_returns)]
mod bridge;
mod ctl;
mod i18n;
mod logs;
mod mpris;
mod music;
mod netmount;
mod theme;
mod window;
// The FFI calls without a safe wrapper (libc, a Qt symbol): the only unsafe code outside the cxx-qt bridge
#[allow(unsafe_code)]
mod sys;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

// MusicBrainz rate limits each application by its User-Agent and asks for a name and a way to reach its authors: the
// generic one of the core is shared by every frontend of Tornade. The core reads it from the environment only.
#[allow(unsafe_code)]
fn set_user_agent() {
    if std::env::var_os("TORNADE_USER_AGENT").is_none() {
        // SAFETY: called first thing in main, while the program is still single-threaded
        unsafe {
            std::env::set_var(
                "TORNADE_USER_AGENT",
                format!("Filigrane-Baladeur/{} ( https://github.com/filigrane-os/filigrane )", env!("CARGO_PKG_VERSION")),
            );
        }
    }
}

fn main() {
    set_user_agent();
    // The core logs through `log`: RUST_LOG=debug fili-music shows what the player does on stderr; the Debug panel and
    // ~/.local/state/filigrane/logs/fili-music.log keep info and above (FILI_LOG=debug for more)
    logs::init(
        "fili-music",
        "filigrane-os/fili-music",
        option_env!("FILI_MUSIC_GIT").unwrap_or(env!("CARGO_PKG_VERSION")),
        theme::setting("debug", "incidents").as_deref() != Some("off"),
    );
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("-V" | "--version") => {
            println!("fili-music {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("-h" | "--help") => {
            println!(
                "fili-music {}: Baladeur, the music player of Filigrane\n\nUsage: fili-music [--no-header] [--no-footer] [FILE…]   open the window (the files replace the queue and play)\n       fili-music ctl [--pid PID] action NAME [ARG] | state | actions",
                env!("CARGO_PKG_VERSION")
            );
            return;
        }
        Some("ctl") => {
            match ctl::client(&args[2..]) {
                Ok(answer) => println!("{answer}"),
                Err(e) => {
                    eprintln!("fili-music ctl: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        _ => {}
    }
    // One window: a second launch brings the open one to the front
    // The first instance stays alive when its window is closed (the music goes on, the bar's media module drives it): a
    // later launch shows the hidden window again, or raises the visible one
    let files = file_args(&args[1..]);
    if let Some(pid) = ctl::windows().first() {
        if !files.is_empty() {
            // One line on the socket: the JSON of the paths (serde_json escapes any newline of a name)
            let list = serde_json::Value::from(files).to_string();
            let _ = ctl::client(&["--pid".into(), pid.to_string(), "action".into(), "open".into(), list]);
        }
        if !window::focus_pid(*pid) {
            let _ = ctl::client(&["--pid".into(), pid.to_string(), "action".into(), "show".into()]);
        }
        return;
    }
    music::set_pending_files(files);
    mpris::start();
    logs::capture_qt();
    let mut app = QGuiApplication::new();
    // Closing the window hides it (Main.qml): the player must survive the last window
    sys::quit_on_last_window_closed(false);
    // Wayland app-id (niri rules, fili-music.desktop)
    QGuiApplication::set_desktop_file_name(&QString::from("fili-music"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Development (`make run`): the QML is read from the source folders instead of the binary, so a change of a .qml file
        // needs no build. FILI_QML_DIR holds Main.qml; FILI_UI_QML the kit's folder, searched before the compiled-in Fili.UI.
        if let Ok(dir) = std::env::var("FILI_UI_QML") {
            engine.as_mut().add_import_path(&QString::from(&dir));
        }
        match std::env::var("FILI_QML_DIR") {
            Ok(dir) => engine.load(&QUrl::from(&format!("file://{dir}/Main.qml"))),
            Err(_) => engine.load(&QUrl::from("qrc:/qt/qml/Fili/Baladeur/qml/Main.qml")),
        }
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}

// The files of the command line (`fili-music FILE…`, %F of the desktop file, file:// URIs too), as absolute paths: the
// options (--no-header…) are not files, and a file that does not exist is left out
fn file_args(args: &[String]) -> Vec<String> {
    args.iter()
        .filter(|a| !a.starts_with('-'))
        .map(|a| a.strip_prefix("file://").map_or_else(|| a.clone(), percent_decode))
        .filter_map(|a| std::fs::canonicalize(&a).ok())
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len()
            && let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, fs};

    #[test]
    fn the_files_of_the_command_line_are_absolute_existing_files() {
        let dir = std::env::temp_dir().join(format!("fili-music-args-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let song = dir.join("a song é.flac");
        fs::write(&song, b"x").unwrap();
        let uri = format!("file://{}", song.display().to_string().replace(' ', "%20").replace('é', "%C3%A9"));
        let args: Vec<String> =
            vec!["--no-header".into(), song.display().to_string(), uri, dir.display().to_string(), "/nowhere.mp3".into()];
        let want = fs::canonicalize(&song).unwrap().display().to_string();
        assert_eq!(super::file_args(&args), vec![want.clone(), want]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn percent_decoding_keeps_what_is_not_an_escape() {
        assert_eq!(super::percent_decode("/a%20b%C3%A9"), "/a bé");
        assert_eq!(super::percent_decode("/100%"), "/100%");
        assert_eq!(super::percent_decode("/x%zz%2"), "/x%zz%2");
        assert_eq!(super::percent_decode("/é%é"), "/é%é");
    }

    fn read(rel: &str) -> String {
        fs::read_to_string(format!("{}/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    // A misspelled token does not fail at run time: the item just stays transparent
    #[test]
    fn every_theme_token_used_in_qml_is_defined() {
        let defined: Vec<String> = fs::read_to_string(env!("FILI_UI_THEME_QML"))
            .unwrap()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("readonly property "))
            .filter_map(|l| Some(l.split(':').next()?.split_whitespace().last()?.to_string()))
            .chain(["alpha".to_string()])
            .collect();
        for entry in fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == "FiliTheme.qml") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            for (i, _) in text.match_indices("FiliTheme.") {
                let name: String = text[i + 10..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                assert!(defined.contains(&name), "{}: FiliTheme.{name} is not defined", path.display());
            }
        }
    }

    // A function the QML calls on Fili or Music but that is not exposed (#[qinvokable]) is a run-time TypeError that no
    // other test sees: the button just does nothing
    #[test]
    fn every_function_called_by_the_qml_is_exposed() {
        let bridge = read("src/bridge.rs");
        let lines: Vec<&str> = bridge.lines().map(str::trim).collect();
        // name used from QML -> exposed or not, for every `fn` declared in the bridge's extern block
        let mut exposed: HashMap<String, bool> = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            // Declarations of the extern block end with ";" (the functions of the impl blocks end with "{")
            let Some(rest) = l.strip_prefix("fn ").filter(|_| l.ends_with(';')) else { continue };
            let rust_name = rest.split('(').next().unwrap_or("");
            let mut attrs = Vec::new();
            let mut j = i;
            while j > 0 && lines[j - 1].starts_with("#[") {
                j -= 1;
                attrs.push(lines[j]);
            }
            let cxx = attrs.iter().find_map(|a| a.strip_prefix("#[cxx_name = \"").and_then(|r| r.strip_suffix("\"]")));
            let camel = {
                let mut out = String::new();
                let mut up = false;
                for c in rust_name.chars() {
                    if c == '_' {
                        up = true;
                    } else if up {
                        out.extend(c.to_uppercase());
                        up = false;
                    } else {
                        out.push(c);
                    }
                }
                out
            };
            let ok = attrs.iter().any(|a| *a == "#[qinvokable]" || a.starts_with("#[qsignal"));
            exposed.insert(cxx.map_or(camel, String::from), ok);
        }
        for entry in fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap();
            for obj in ["Fili.", "Music."] {
                for (i, _) in text.match_indices(obj) {
                    let name: String = text[i + obj.len()..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                    if text[i + obj.len() + name.len()..].starts_with('(')
                        && let Some(false) = exposed.get(&name) {
                            panic!("{}: {obj}{name}() is called but not exposed to QML (missing #[qinvokable])", path.display());
                        }
                }
            }
        }
    }

    // A singleton that is not registered in build.rs is "not defined" at run time, which no other test would notice
    #[test]
    fn every_qml_singleton_is_registered() {
        let build = read("build.rs");
        for entry in fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = entry.unwrap().path();
            if fs::read_to_string(&path).unwrap().contains("pragma Singleton") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                assert!(
                    build.contains(&format!("\"qml/{name}\").singleton(true)")),
                    "{name} is not registered as a singleton in build.rs"
                );
            }
        }
    }

    // A QML file that build.rs does not list is "type not found" at run time
    #[test]
    fn every_qml_file_is_listed_in_build_rs() {
        let build = read("build.rs");
        for entry in fs::read_dir(format!("{}/qml", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            assert!(build.contains(&format!("\"qml/{name}\"")), "{name} is not listed in build.rs");
        }
    }
}
