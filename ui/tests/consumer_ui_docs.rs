use std::path::{Path, PathBuf};

fn repo_root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Ok(manifest.join(".."))
}

fn read(repo: &Path, rel: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(repo.join(rel))?)
}

fn count_icon_variants(icons_rs: &str) -> usize {
    let Some(start) = icons_rs.find("pub enum IconName") else {
        return 0;
    };
    let Some(end) = icons_rs[start..].find("\n}\n") else {
        return 0;
    };
    icons_rs[start..start + end]
        .lines()
        .skip(1)
        .filter(|line| {
            let trimmed = line.trim();
            trimmed.ends_with(',')
                && trimmed.len() > 1
                && trimmed[..trimmed.len() - 1]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic())
        })
        .count()
}

#[test]
fn test_consumer_ui_docs_icon_count_matches_icons_rs() -> Result<(), Box<dyn std::error::Error>> {
    let repo = repo_root()?;
    let doc = read(&repo, "agents/consumer-ui.md")?;
    let icons_rs = read(&repo, "ui/src/icons.rs")?;
    let count = count_icon_variants(&icons_rs);
    assert!(count > 0, "no IconName variants parsed");
    assert!(
        doc.contains(&format!("({count} icons)")),
        "agents/consumer-ui.md must state ({count} icons)"
    );
    assert!(
        doc.contains("ui/src/icons.rs"),
        "agents/consumer-ui.md must point to ui/src/icons.rs"
    );
    Ok(())
}

#[test]
fn test_consumer_ui_docs_signatures_stay_in_sync() -> Result<(), Box<dyn std::error::Error>> {
    let repo = repo_root()?;
    let doc = read(&repo, "agents/consumer-ui.md")?;
    let button_rs = read(&repo, "ui/src/theme/button.rs")?;
    assert!(
        button_rs.contains("focus_handle: &gpui::FocusHandle")
            || button_rs.contains("focus_handle: &FocusHandle"),
        "icon_button_with_focus must take &FocusHandle"
    );
    assert!(
        doc.contains("focus_handle: &FocusHandle"),
        "docs must state focus_handle: &FocusHandle"
    );
    assert!(
        doc.contains("`Tokens.colors` is a field"),
        "docs must state tokens.colors is a field"
    );
    assert!(
        doc.contains("label: impl Into<SharedString>"),
        "docs must state the SharedString label signature"
    );
    // Deprecated wrappers stay semver-safe but must carry the deprecation.
    assert!(
        button_rs.contains("pub fn droplet(") && button_rs.contains("pub fn droplet_with_icon("),
        "droplet helpers must remain defined"
    );
    assert!(
        button_rs.contains("pub fn toned(") && button_rs.contains("pub fn toned_with_icon("),
        "toned helpers must be defined as the color-forward replacements"
    );
    assert_eq!(
        button_rs
            .matches(
                "#[deprecated(note = \"Use button::toned or button::toned_with_icon instead.\")]"
            )
            .count(),
        2,
        "both droplet helpers must be deprecated in favour of button::toned"
    );
    assert!(
        doc.contains("button::toned"),
        "docs must document button::toned"
    );
    // Recipes (calls at the start of a line) must not use the deprecated
    // helpers; prose/signature references are allowed.
    assert!(!doc.contains("\nbutton::droplet_with_icon("));
    assert!(!doc.contains("\nbutton::droplet("));
    assert!(doc.contains("pebble::button_with_style"));
    Ok(())
}
