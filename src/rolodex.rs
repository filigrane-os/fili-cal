//! The address book of Filigrane (Rolodex, `fili-contact`) when it is installed: the people whose name or address starts with
//! what is typed, for the guests of an event. Optional and read only: without it, or when it does not answer within two seconds,
//! there are no suggestions and the guests are typed in full.
use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(2);

/// `[{name, email}]`, at most `limit`
pub fn suggest(prefix: &str, limit: usize) -> Value {
    let prefix = prefix.trim();
    if prefix.chars().count() < 2 || prefix.starts_with('-') {
        return json!([]);
    }
    let Ok(mut child) = Command::new("fili-contact")
        .args([
            "suggest",
            prefix,
            "--kind",
            "email",
            "--limit",
            &limit.to_string(),
            "--json",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return json!([]);
    };
    let Some(mut out) = child.stdout.take() else {
        return json!([]);
    };
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut out).take(1024 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let end = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return json!([]),
            Ok(None) if Instant::now() >= end => {
                let _ = child.kill();
                let _ = child.wait();
                return json!([]);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    people_of(&serde_json::from_slice(&reader.join().unwrap_or_default()).unwrap_or(Value::Null))
}

fn people_of(list: &Value) -> Value {
    Value::Array(
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let email = p["email"].as_str().filter(|e| e.contains('@'))?;
                let name = p["name"]
                    .as_str()
                    .filter(|n| !n.contains('@'))
                    .unwrap_or("");
                Some(json!({"name": name, "email": email}))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_address_book_becomes_name_and_address() {
        let list = json!([{"uid": "u", "name": "Ada", "email": "ada@x.org"}, {"name": "ada@y.org", "email": "ada@y.org"}, {"name": "No address"}]);
        assert_eq!(
            people_of(&list),
            json!([{"name": "Ada", "email": "ada@x.org"}, {"name": "", "email": "ada@y.org"}])
        );
        assert_eq!(suggest("a", 5), json!([]), "one letter is too little");
        assert_eq!(suggest("--json", 5), json!([]));
    }
}
