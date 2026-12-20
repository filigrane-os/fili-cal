//! Where an event comes from, when another application made it: the note of Carnet that holds the date, the message of
//! Facteur... The event says it in one iCalendar property (the contract "Event source" of the Filigrane API, docs/api.md):
//!
//! ```text
//! X-FILI-SOURCE;X-FILI-APP=fili-notes:/home/me/Notes/Plan.md
//! ```
//!
//! `X-FILI-APP` is the application id (the name of its desktop entry, `fili-notes.desktop`); the value is the item, a file
//! path or a URI, given to the application the way the system gives it a file or a link: in place of the `%f`/`%F`/`%u`/`%U`
//! of the `Exec` line of its desktop entry. Nothing is run through a shell, and an application whose entry takes no file
//! and no link cannot be asked to open one: the window then shows no "Open" button.
use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
};

use crate::ics::Event;

const PROP: &str = "X-FILI-SOURCE";
const PARAM: &str = "X-FILI-APP";

/// The application and the item an event comes from
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub app: String,
    pub item: String,
}

/// An application id is the name of a desktop entry: letters, digits, `.`, `_` and `-`
fn valid_app(app: &str) -> bool {
    !app.is_empty()
        && app.len() <= 100
        && !app.starts_with(['-', '.'])
        && app
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// An item is one line that cannot be read as an option: an absolute path or a URI
fn valid_item(item: &str) -> bool {
    !item.is_empty()
        && item.len() <= 4096
        && !item.starts_with('-')
        && !item.chars().any(char::is_control)
        && (item.starts_with('/') || item.split_once(':').is_some_and(|(s, _)| is_scheme(s)))
}

fn is_scheme(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// `APP:ITEM` as `--source` takes it
pub fn parse(text: &str) -> Result<Source, String> {
    let (app, item) = text
        .split_once(':')
        .ok_or("--source needs APP:ITEM (fili-notes:/home/me/Notes/Plan.md)")?;
    let (app, item) = (app.trim(), item.trim());
    if !valid_app(app) {
        return Err(format!("--source: {app} is not an application id"));
    }
    if !valid_item(item) {
        return Err("--source: the item is an absolute path or a URI".into());
    }
    Ok(Source {
        app: app.to_string(),
        item: item.to_string(),
    })
}

impl Event {
    /// The application and item the event comes from, when one says it and both are well formed
    pub fn source(&self) -> Option<Source> {
        self.extra.iter().find_map(|l| {
            let (name, value) = l.split_once(':')?;
            let mut parts = name.split(';');
            if !parts.next()?.eq_ignore_ascii_case(PROP) {
                return None;
            }
            let app = parts
                .filter_map(|p| p.split_once('='))
                .find(|(k, _)| k.eq_ignore_ascii_case(PARAM))
                .map(|(_, v)| v.trim_matches('"').to_string())?;
            let item = value.trim().to_string();
            (valid_app(&app) && valid_item(&item)).then_some(Source { app, item })
        })
    }
    /// Replaces the source (None removes it)
    pub fn set_source(&mut self, source: Option<&Source>) {
        self.extra.retain(|l| {
            !l.split([';', ':'])
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case(PROP))
        });
        if let Some(s) = source {
            self.extra
                .push(format!("{PROP};{PARAM}={}:{}", s.app, s.item));
        }
    }
}

// ───── desktop entries ─────

/// What Agenda needs of a desktop entry: its name (in the language of the desktop) and its command
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub exec: String,
}

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let rest = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(
            rest.split(':')
                .map(PathBuf::from)
                .filter(|p| p.is_absolute()),
        )
        .collect()
}

/// The `[Desktop Entry]` group of a desktop file: `Name` (the one of `lang` when there is one) and `Exec`
pub fn parse_entry(text: &str, lang: &str) -> Option<Entry> {
    let (mut name, mut local, mut exec, mut inside) = (None, None, None, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        match k.trim() {
            "Name" => name = Some(v.trim().to_string()),
            "Exec" => exec = Some(v.trim().to_string()),
            "Hidden" if v.trim() == "true" => return None,
            k if !lang.is_empty() && k == format!("Name[{lang}]") => {
                local = Some(v.trim().to_string());
            }
            _ => {}
        }
    }
    Some(Entry {
        name: local.or(name)?,
        exec: exec?,
    })
}

/// The desktop entry of an application, the first one found in the data folders
fn entry_of(app: &str) -> Option<Entry> {
    let lang = crate::i18n::lang();
    data_dirs().iter().find_map(|d| {
        let text =
            std::fs::read_to_string(d.join("applications").join(format!("{app}.desktop"))).ok()?;
        parse_entry(&text, &lang)
    })
}

/// The words of an `Exec` line (double quotes group, a backslash escapes in them)
fn split_exec(exec: &str) -> Vec<String> {
    let (mut words, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => cur.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// The command that opens the item with the `Exec` line of an entry, or None when the entry takes no file and no link (or the
/// item is not of the kind it takes: a file code needs a local path)
pub fn command(exec: &str, item: &str) -> Option<Vec<String>> {
    let words = split_exec(exec);
    let code = words
        .iter()
        .find(|w| matches!(w.as_str(), "%f" | "%F" | "%u" | "%U"))?
        .clone();
    let item = if matches!(code.as_str(), "%f" | "%F") {
        match item.strip_prefix("file://") {
            Some(p) => crate::ics::percent_decode(p),
            None if item.starts_with('/') => item.to_string(),
            None => return None,
        }
    } else {
        item.to_string()
    };
    let mut out = Vec::new();
    let mut given = false;
    for w in words {
        match w.as_str() {
            "%f" | "%F" | "%u" | "%U" => {
                if !given {
                    out.push(item.clone());
                    given = true;
                }
            }
            // the other field codes (%i %c %k, deprecated ones) are dropped
            w if w.len() == 2 && w.starts_with('%') && w != "%%" => {}
            w => out.push(w.replace("%%", "%")),
        }
    }
    (!out.is_empty()).then_some(out)
}

fn cache() -> &'static Mutex<HashMap<String, Option<Entry>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Entry>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The name of the application that can open the item of the event ("Carnet"), "" when none can
pub fn opener_name(e: &Event) -> String {
    let Some(s) = e.source() else {
        return String::new();
    };
    let entry = {
        let mut c = cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        c.entry(s.app.clone())
            .or_insert_with(|| entry_of(&s.app))
            .clone()
    };
    entry
        .filter(|en| command(&en.exec, &s.item).is_some())
        .map_or(String::new(), |en| en.name)
}

/// Opens the item of the event in the application it comes from
pub fn open(e: &Event) -> Result<(), String> {
    use crate::i18n::{tr, trf};
    let s = e
        .source()
        .ok_or_else(|| tr("this event does not come from an application").to_string())?;
    let entry = entry_of(&s.app).ok_or_else(|| trf("%1 is not installed", &[&s.app]))?;
    let argv =
        command(&entry.exec, &s.item).ok_or_else(|| trf("%1 cannot open it", &[&entry.name]))?;
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| trf("%1 is not installed", &[&entry.name]))?;
    // waited for, so that it never stays a zombie
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
// The tests point the program at a temporary store through the environment (set_var), one at a time
#[allow(unsafe_code)]
mod tests {
    use super::*;

    fn ev_with(line: &str) -> Event {
        Event {
            extra: vec![line.to_string()],
            ..Event::default()
        }
    }

    #[test]
    fn reads_and_writes_the_property() {
        let mut e = Event::default();
        let s = parse("fili-notes:/home/me/Notes/Plan.md").unwrap();
        e.set_source(Some(&s));
        assert_eq!(
            e.extra,
            ["X-FILI-SOURCE;X-FILI-APP=fili-notes:/home/me/Notes/Plan.md"]
        );
        assert_eq!(e.source(), Some(s));
        // it survives a round trip through the iCalendar text
        let back = crate::ics::parse_ics(&crate::ics::to_ics(&Event {
            start: crate::when::now(),
            ..e.clone()
        }));
        assert_eq!(back[0].source(), e.source());
        e.set_source(None);
        assert!(e.extra.is_empty() && e.source().is_none());
    }

    #[test]
    fn a_uri_item_and_lowercase_names() {
        let e = ev_with("x-fili-source;x-fili-app=\"fili-mail\":message:<abc@example.org>");
        assert_eq!(
            e.source(),
            Some(Source {
                app: "fili-mail".into(),
                item: "message:<abc@example.org>".into()
            })
        );
    }

    #[test]
    fn refuses_what_could_be_an_option_or_a_path_out_of_the_applications() {
        for bad in [
            "X-FILI-SOURCE;X-FILI-APP=../../bin/sh:/etc/passwd",
            "X-FILI-SOURCE;X-FILI-APP=fili-notes:--help",
            "X-FILI-SOURCE;X-FILI-APP=fili-notes:relative/path.md",
            "X-FILI-SOURCE:/home/me/a.md",
        ] {
            assert_eq!(ev_with(bad).source(), None, "{bad}");
        }
        assert!(parse("fili-notes").is_err());
        assert!(parse("fili notes:/a").is_err());
        assert!(parse("fili-notes:-x").is_err());
    }

    #[test]
    fn the_item_takes_the_place_of_the_field_code() {
        assert_eq!(
            command("fili-notes %f", "/n/a b.md").unwrap(),
            ["fili-notes", "/n/a b.md"]
        );
        assert_eq!(
            command("fili-notes %f", "file:///n/a%20b.md").unwrap(),
            ["fili-notes", "/n/a b.md"]
        );
        assert_eq!(
            command("fili-mail %u", "message:<a@b>").unwrap(),
            ["fili-mail", "message:<a@b>"]
        );
        assert_eq!(
            command("\"/opt/my app/run\" --x %i %U %%s", "mid:1").unwrap(),
            ["/opt/my app/run", "--x", "mid:1", "%s"]
        );
        // a file code takes no link; an entry without a code opens nothing
        assert_eq!(command("fili-notes %f", "message:<a@b>"), None);
        assert_eq!(command("fili-im", "/a"), None);
    }

    #[test]
    fn the_entry_and_its_name_in_the_language() {
        let text = "[Desktop Entry]\nName=Notes\nName[fr]=Carnet\nExec=fili-notes %f\n[Desktop Action capture]\nName=Capture\nExec=fili-notes capture\n";
        assert_eq!(
            parse_entry(text, "fr"),
            Some(Entry {
                name: "Carnet".into(),
                exec: "fili-notes %f".into()
            })
        );
        assert_eq!(parse_entry(text, "en").unwrap().name, "Notes");
        assert_eq!(
            parse_entry("[Desktop Entry]\nName=A\nExec=a %f\nHidden=true\n", ""),
            None
        );
    }

    #[test]
    fn finds_the_entry_in_the_data_folders_and_opens_with_it() {
        let _g = crate::cli::STORE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("fili-cal-source-{}", std::process::id()));
        let apps = dir.join("share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        let out = dir.join("opened");
        let script = dir.join("opener");
        std::fs::write(
            &script,
            format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", out.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        std::fs::write(
            apps.join("fili-test-opener.desktop"),
            format!(
                "[Desktop Entry]\nName=Opener\nExec={} %f\n",
                script.display()
            ),
        )
        .unwrap();
        let old = std::env::var_os("XDG_DATA_HOME");
        // SAFETY: the tests that change the environment take turns (STORE_LOCK)
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("share")) };
        let e = ev_with("X-FILI-SOURCE;X-FILI-APP=fili-test-opener:/n/Plan.md");
        assert_eq!(opener_name(&e), "Opener");
        open(&e).unwrap();
        let mut said = String::new();
        for _ in 0..200 {
            said = std::fs::read_to_string(&out).unwrap_or_default();
            if !said.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(said, "/n/Plan.md");
        assert_eq!(
            opener_name(&ev_with("X-FILI-SOURCE;X-FILI-APP=fili-not-installed:/a")),
            ""
        );
        assert!(open(&ev_with("X-FILI-SOURCE;X-FILI-APP=fili-not-installed:/a")).is_err());
        // SAFETY: as above, still under STORE_LOCK
        unsafe {
            match old {
                Some(v) => std::env::set_var("XDG_DATA_HOME", v),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
