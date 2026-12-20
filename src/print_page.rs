//! The body of the page to print for what the window shows: a month as a table of days, any other view as an agenda
//! list (a heading per day, then its events). Plain tables and paragraphs only (the printer's HTML engine has no grid or
//! flexbox). The window wraps it with the print stylesheet of the kit and hands it to `fili-print`.
//!
//! Input (JSON built by the window): `title`; `mode` ("month" or "list"); for a month `weekdays` (names) and `weeks`
//! (rows of `{day, other, items}`, `items` = lines of text); for a list `groups` (`{heading, items}`, an item being
//! `{time, title, place, calendar}`); `empty` (the text when there is nothing to list).
use serde_json::Value;
use std::fmt::Write as _;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("").trim()
}

fn month(view: &Value) -> String {
    let mut out = String::from("<table class=\"fili-month\" width=\"100%\">\n<tr>");
    for d in view["weekdays"].as_array().into_iter().flatten() {
        let _ = write!(out, "<th>{}</th>", escape(d.as_str().unwrap_or("")));
    }
    out.push_str("</tr>\n");
    for week in view["weeks"].as_array().into_iter().flatten() {
        out.push_str("<tr>");
        for cell in week.as_array().into_iter().flatten() {
            let class = if cell["other"].as_bool().unwrap_or(false) {
                "fili-other"
            } else {
                "fili-day"
            };
            let _ = write!(
                out,
                "<td class=\"{class}\"><b>{}</b>",
                cell["day"].as_i64().unwrap_or(0)
            );
            for item in cell["items"].as_array().into_iter().flatten() {
                let _ = write!(out, "<br>{}", escape(item.as_str().unwrap_or("")));
            }
            out.push_str("</td>");
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</table>");
    out
}

fn list(view: &Value) -> String {
    let groups = view["groups"].as_array().cloned().unwrap_or_default();
    if groups.is_empty() {
        return format!(
            "<p class=\"fili-muted\">{}</p>",
            escape(text(view, "empty"))
        );
    }
    let mut out = String::new();
    for g in &groups {
        let _ = write!(
            out,
            "<h3>{}</h3>\n<table class=\"fili-agenda\">\n",
            escape(text(g, "heading"))
        );
        for item in g["items"].as_array().into_iter().flatten() {
            let place = text(item, "place");
            let calendar = text(item, "calendar");
            let mut detail = String::new();
            if !place.is_empty() {
                let _ = write!(
                    detail,
                    "<br><span class=\"fili-muted\">{}</span>",
                    escape(place)
                );
            }
            if !calendar.is_empty() {
                let _ = write!(
                    detail,
                    "<br><span class=\"fili-muted\">{}</span>",
                    escape(calendar)
                );
            }
            let _ = writeln!(
                out,
                "<tr><th>{}</th><td>{}{detail}</td></tr>",
                escape(text(item, "time")),
                escape(text(item, "title"))
            );
        }
        out.push_str("</table>\n");
    }
    out
}

/// The title of the page and its body
pub fn page_body(view: &Value) -> (String, String) {
    let title = text(view, "title").to_string();
    let content = if text(view, "mode") == "month" {
        month(view)
    } else {
        list(view)
    };
    (
        title.clone(),
        format!("<h1>{}</h1>\n{content}", escape(&title)),
    )
}

/// Extra CSS of the application after the print stylesheet of the kit
pub const EXTRA: &str = "\
.fili-month th { text-align: center; }\n\
.fili-month td { height: 62pt; font-size: 8pt; width: 14%; }\n\
.fili-month td b { font-size: 9pt; }\n\
.fili-other { color: #888; background-color: #f6f6f7; }\n\
.fili-agenda th { width: 80pt; background-color: white; border: none; border-bottom: 0.5pt solid #ccc; font-weight: normal; color: #333; }\n\
.fili-agenda td { border: none; border-bottom: 0.5pt solid #ccc; }\n";

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_month_is_a_table_of_days() {
        let v = json!({
            "title": "December 2026", "mode": "month", "weekdays": ["Mon", "Tue"],
            "weeks": [[{"day": 30, "other": true, "items": []}, {"day": 1, "other": false, "items": ["10:00 A & B"]}]]
        });
        let (title, body) = page_body(&v);
        assert_eq!(title, "December 2026");
        assert!(body.contains("<th>Mon</th><th>Tue</th>"), "{body}");
        assert!(
            body.contains("<td class=\"fili-other\"><b>30</b></td>"),
            "{body}"
        );
        assert!(body.contains("<b>1</b><br>10:00 A &amp; B"), "{body}");
        assert!(!body.contains("flex") && !body.contains("grid"), "{body}");
    }

    #[test]
    fn a_list_has_a_heading_per_day_and_says_when_empty() {
        let v = json!({
            "title": "Week", "mode": "list", "empty": "Nothing planned",
            "groups": [{"heading": "Monday 7 December", "items": [
                {"time": "10:00–11:00", "title": "Stand <up>", "place": "Room 1", "calendar": "Work"},
                {"time": "All day", "title": "Holiday"}]}]
        });
        let (_, body) = page_body(&v);
        assert!(body.contains("<h3>Monday 7 December</h3>"), "{body}");
        assert!(body.contains("<th>10:00–11:00</th><td>Stand &lt;up&gt;<br><span class=\"fili-muted\">Room 1</span>"), "{body}");
        assert!(body.contains("<th>All day</th><td>Holiday</td>"), "{body}");
        let (_, empty) = page_body(
            &json!({"title": "Day", "mode": "list", "groups": [], "empty": "Nothing planned"}),
        );
        assert!(empty.contains("Nothing planned"), "{empty}");
    }
}
