//! This fork is called buwu. Upstream's sources keep saying "Burrow", so they merge cleanly; the name
//! is changed in what people see: the web app's files when they are embedded (build.rs, which
//! includes this file too) and the server's messages when they are sent.
//!
//! Only the capitalised name is display text. The lowercase one is in file names, headers, tokens,
//! cookies, page comments and the pairing protocol, which have to stay the same as upstream's.
#![allow(dead_code)] // build.rs and the server each use a part

pub const NAME: &str = "buwu";

/// The display name in one of the web app's files or in a fixed text.
pub fn text(s: &str) -> String {
    rename(s, |before, _| {
        // the X-Burrow-Share header, and `name === 'Burrow'`: what a server without an owner name calls itself
        before.ends_with("X-") || before.ends_with("== '") || before.ends_with("== \"")
    })
    // the command shown under Settings, Claude, the extension it offers, and the search example
    .replace("--transport http burrow ", "--transport http buwu ")
    .replace("download: 'burrow.mcpb'", "download: 'buwu.mcpb'")
    .replace("tag:project/burrow", "tag:project/buwu")
}

/// The display name in a message that may quote a page: "Projects/Burrow.md" and “Burrow” stay.
pub fn message(s: &str) -> String {
    rename(s, |before, after| before.ends_with(['/', '“', '"', '\'', '#']) || after.starts_with(['/', '”', '"']) || after.starts_with(".md") || after.starts_with(".base"))
}

fn rename(s: &str, keep: impl Fn(&str, &str) -> bool) -> String {
    const FROM: &str = "Burrow";
    let mut out = String::with_capacity(s.len());
    let mut done = 0;
    for (i, _) in s.match_indices(FROM) {
        let end = i + FROM.len();
        out.push_str(&s[done..i]);
        out.push_str(if keep(&s[..i], &s[end..]) { FROM } else { NAME });
        done = end;
    }
    out.push_str(&s[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_people_read_is_renamed() {
        assert_eq!(text("title: 'Burrow', 'Connected Burrows', `${n}’s Burrow`"), "title: 'buwu', 'Connected buwus', `${n}’s buwu`");
        for s in ["headers['X-Burrow-Share']", "name === 'Burrow'", "f.name !== 'Burrow'", "'burrow-pair:https://…'", "<!-- burrow:wide -->", "window.burrowTheme"] {
            assert_eq!(text(s), s);
        }
        assert_eq!(text("!name || name === 'Burrow' ? 'Burrow' : name"), "!name || name === 'Burrow' ? 'buwu' : name");
    }

    #[test]
    fn messages_keep_page_names() {
        assert_eq!(message("The other Burrow didn’t answer."), "The other buwu didn’t answer.");
        for s in ["Projects/Burrow.md exists", "“Burrow” exists", "Burrow.md exists"] {
            assert_eq!(message(s), s);
        }
    }
}
