use super::*;
use crate::ai::{MAX_PATCH, Provider};

/// The model receives exactly the patch in this review. Other staged
/// contents, repository configuration and the current draft stay out.
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    let (provider,target)=match command {
        "ai copilot"=>(Provider::Copilot,
            "GitHub Copilot • online • stored GitHub.com account\nSend this patch to GitHub Copilot through gh. This can download Copilot CLI and use your AI allowance. Check for sensitive information first.".to_owned()),
        _=>{
            let model=command.strip_prefix("ai ollama ").ok_or("Use ai copilot or ai ollama MODEL.")?;
            if model.is_empty() || model.len()>250 || model.starts_with('-')
                || !model.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-/:".contains(&b)){
                return Err("Choose an installed Ollama model.".into());
            }
            (Provider::Ollama(model.into()),format!("Ollama • {model} • 127.0.0.1:11434\nSend this patch to the local Ollama server."))
        }
    };
    let (root, status) = inspect(&app.root)?;
    if root != app.root || app.status.as_ref() != Some(&status) {
        return Err("Refresh the repository before generating a message.".into());
    }
    if status.files.iter().any(|f| f.conflict) {
        return Err("Resolve conflicts before generating a message.".into());
    }
    let (scope, diff) = if app.checked {
        let selected = crate::git::selection::prepare(&root, &status, &app.marked, true)?;
        (
            format!("{} checked files including working edits", app.marked.len()),
            selected.diff,
        )
    } else {
        (
            "Staged changes".to_string(),
            run_git(
                &root,
                &[
                    "diff",
                    "--cached",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--submodule=short",
                ],
                None,
                4 << 20,
            )?,
        )
    };
    if diff.len() > MAX_PATCH {
        return Err("AI patch exceeds 16 KiB. Check fewer files or stage a smaller hunk.".into());
    }
    let patch = String::from_utf8(diff).map_err(|_| "AI drafts require a UTF-8 text patch.")?;
    if !patch.lines().any(|line| line.starts_with("@@ ")) {
        return Err("Check files with text changes or stage a text patch first.".into());
    }
    let overwrite = if app.draft.is_empty() {
        ""
    } else {
        "\nReplace the current draft on success. Ctrl-Z restores it."
    };
    let body = format!(
        "{target}\nGenerate an editable message only. No commit will be created.{overwrite}\n\n{scope} • {} bytes\n{patch}",
        patch.len()
    );
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps: vec![Step::Generate { provider, patch }],
        guard: Vec::new(),
    })
}
