// Markdown export of book edits, for merging them into the master copy by
// hand or with a coding agent.

use crate::models::{BookRevision, RevisionChange};

fn natural_key(s: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut num = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else {
            if !num.is_empty() {
                out.push((std::mem::take(&mut text), num.parse().unwrap_or(0)));
                num.clear();
            }
            text.push(c);
        }
    }
    out.push((text, num.parse().unwrap_or(0)));
    out
}

fn fenced(text: &str) -> String {
    let mut run = 0;
    let mut longest = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}text\n{text}\n{fence}\n")
}

fn utc_minute(ts: &str) -> String {
    match (ts.get(..10), ts.get(11..16)) {
        (Some(d), Some(t)) => format!("{d} {t} UTC"),
        _ => ts.to_string(),
    }
}

/// Paragraph numbers in a chapter change at every split or merge. Rows in
/// the same epoch of a chapter use the same numbering and can be combined.
/// Rows must be in revision order.
pub fn epochs<'a>(rows: impl IntoIterator<Item = (i64, &'a str, &'a str)>) -> Vec<usize> {
    let mut state: std::collections::HashMap<&str, (usize, Option<i64>)> =
        std::collections::HashMap::new();
    rows.into_iter()
        .map(|(id, kind, href)| {
            let (epoch, open) = state.entry(href).or_insert((0, None));
            if kind == "restructure" {
                if *open != Some(id) {
                    *epoch += 1;
                    *open = Some(id);
                }
            } else if open.is_some() {
                *epoch += 1;
                *open = None;
            }
            *epoch
        })
        .collect()
}

struct Net<'a> {
    epoch: usize,
    href: &'a str,
    chapter: &'a str,
    index: i64,
    old: &'a str,
    new: &'a str,
    who: Vec<String>,
    revs: Vec<i64>,
    last: &'a str,
}

/// One entry per paragraph: its text before the first listed edit and after
/// the last one. Rows must be in revision order.
pub fn edits_markdown(
    title: &str,
    key: &str,
    since: Option<&str>,
    until: Option<&str>,
    unmerged: bool,
    generated: &str,
    rows: &[(BookRevision, RevisionChange)],
) -> String {
    let mut net: Vec<Net> = Vec::new();
    let ep = epochs(
        rows.iter()
            .map(|(r, c)| (r.id, r.kind.as_str(), c.chapter_href.as_str())),
    );
    for ((r, c), epoch) in rows.iter().zip(ep) {
        let who = r.username.clone().unwrap_or_else(|| "deleted user".into());
        match net
            .iter_mut()
            .find(|n| n.href == c.chapter_href && n.epoch == epoch && n.index == c.para_index)
        {
            Some(n) => {
                n.new = &c.new_text;
                n.last = &r.updated_at;
                if !n.who.contains(&who) {
                    n.who.push(who);
                }
                if !n.revs.contains(&r.id) {
                    n.revs.push(r.id);
                }
            }
            None => net.push(Net {
                epoch,
                href: &c.chapter_href,
                chapter: c.chapter_title.as_deref().unwrap_or(&c.chapter_href),
                index: c.para_index,
                old: &c.old_text,
                new: &c.new_text,
                who: vec![who],
                revs: vec![r.id],
                last: &r.updated_at,
            }),
        }
    }
    net.retain(|n| n.old != n.new);
    net.sort_by(|a, b| {
        natural_key(a.href)
            .cmp(&natural_key(b.href))
            .then(a.epoch.cmp(&b.epoch))
            .then(a.index.cmp(&b.index))
    });

    let mut hrefs: Vec<&str> = net.iter().map(|n| n.href).collect();
    hrefs.dedup();

    let mut out = format!("# Edits to {title}\n\n");
    out.push_str(&format!(
        "Book key {key}. Exported {}. {} paragraph(s) changed in {} chapter(s).\n",
        utc_minute(generated),
        net.len(),
        hrefs.len()
    ));
    if unmerged {
        out.push_str("Only edits not yet merged into the master copy are listed.\n");
    }
    if let Some(s) = since {
        out.push_str(&format!("Edits saved after {}.\n", utc_minute(s)));
    }
    out.push_str(concat!(
        "\nEach entry shows one paragraph before and after the edits, in Markdown (\\*italic\\*). ",
        "Find the before text in the master copy and replace it with the after text. ",
        "Paragraphs are numbered from 1 within the chapter, and the chapter heading is paragraph 1. ",
        "Several edits to one paragraph are combined into one entry. ",
        "A split paragraph shows as one paragraph becoming two, with a blank line between them; ",
        "a paragraph joined onto the one before it shows as becoming empty. ",
        "An added or removed scene break shows as a line with \\* \\* \\*, ",
        "in the entry of the paragraph it comes before.\n",
    ));
    if let Some(u) = until {
        out.push_str(&format!(
            "\nOnce merged, mark them: POST /api/books/{key}/edits/merged with {{\"until\": \"{u}\"}}\n"
        ));
    }
    if net.is_empty() {
        out.push_str("\nNo changes.\n");
        return out;
    }

    let mut current = "";
    for n in &net {
        if n.href != current {
            current = n.href;
            out.push_str(&format!("\n## {}\n", n.chapter));
        }
        let revs: Vec<String> = n.revs.iter().map(|r| r.to_string()).collect();
        out.push_str(&format!(
            "\n### Paragraph {}\n\nEdited by {}, last {} (revision {}).\n\nBefore:\n\n{}\nAfter:\n\n{}",
            n.index + 1,
            n.who.join(", "),
            utc_minute(n.last),
            revs.join(", "),
            fenced(n.old),
            fenced(n.new)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rev(id: i64, who: &str, at: &str) -> BookRevision {
        BookRevision {
            id,
            ol_key: "K".into(),
            user_id: Some(who.into()),
            username: Some(who.into()),
            kind: "edit".into(),
            chapter_href: None,
            chapter_title: None,
            snapshot_path: None,
            before_sha: String::new(),
            after_sha: String::new(),
            restored_to: None,
            created_at: at.into(),
            updated_at: at.into(),
            merged_at: None,
            merged_by: None,
            changes: 1,
        }
    }

    fn change(href: &str, title: &str, i: i64, old: &str, new: &str) -> RevisionChange {
        RevisionChange {
            chapter_href: href.into(),
            chapter_title: Some(title.into()),
            para_index: i,
            block: Some("p".into()),
            old_text: old.into(),
            new_text: new.into(),
            old_plain: old.into(),
            new_plain: new.into(),
            old_xml: old.into(),
            new_xml: new.into(),
        }
    }

    #[test]
    fn combines_edits_per_paragraph_and_orders_chapters() {
        let rows = vec![
            (
                rev(2, "editor", "2026-11-24T22:56:04.226Z"),
                change("OEBPS/c10.xhtml", "Chapter 10", 4, "teh door", "the door"),
            ),
            (
                rev(3, "editor", "2026-11-24T23:10:00.000Z"),
                change("OEBPS/c2.xhtml", "Chapter 2", 7, "a *b* c", "a *b* ```c```"),
            ),
            (
                rev(4, "owner", "2026-11-25T08:00:00.000Z"),
                change(
                    "OEBPS/c10.xhtml",
                    "Chapter 10",
                    4,
                    "the door",
                    "the red door",
                ),
            ),
            (
                rev(5, "editor", "2026-11-25T09:00:00.000Z"),
                change("OEBPS/c2.xhtml", "Chapter 2", 9, "x", "y"),
            ),
            (
                rev(6, "editor", "2026-11-25T09:01:00.000Z"),
                change("OEBPS/c2.xhtml", "Chapter 2", 9, "y", "x"),
            ),
        ];
        let md = edits_markdown(
            "CR-7 (Seven)",
            "K",
            None,
            Some("2026-11-25T09:01:00.000Z"),
            true,
            "2026-11-25T10:00:00.000Z",
            &rows,
        );
        assert!(md.starts_with("# Edits to CR-7 (Seven)\n"));
        assert!(md.contains("2 paragraph(s) changed in 2 chapter(s)"));
        assert!(md.find("## Chapter 2").unwrap() < md.find("## Chapter 10").unwrap());
        assert!(md.contains("### Paragraph 5\n\nEdited by editor, owner, last 2026-11-25 08:00 UTC (revision 2, 4)."));
        assert!(md.contains("```text\nteh door\n```\n\nAfter:\n\n```text\nthe red door\n```"));
        assert!(
            md.contains("````text\na *b* ```c```\n````"),
            "fence longer than any backtick run"
        );
        assert!(
            !md.contains("Paragraph 10"),
            "edited and put back is left out"
        );
        assert!(md.contains("{\"until\": \"2026-11-25T09:01:00.000Z\"}"));
    }

    #[test]
    fn empty_export_says_so() {
        let md = edits_markdown("B", "K", None, None, true, "2026-11-25T10:00:00.000Z", &[]);
        assert!(md.contains("No changes."));
    }
}

#[cfg(test)]
mod epoch_tests {
    use super::epochs;

    #[test]
    fn numbering_changes_at_each_split_or_merge() {
        let rows = [
            (1, "edit", "a"),
            (1, "edit", "a"),
            (2, "restructure", "a"),
            (2, "restructure", "a"),
            (3, "edit", "a"),
            (3, "edit", "b"),
            (4, "edit", "a"),
        ];
        assert_eq!(epochs(rows), vec![0, 0, 1, 1, 2, 0, 2]);
    }
}
