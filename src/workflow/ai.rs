use super::*;
use crate::ai::{
    MAX_PATCH, Provider,
    models::{Model, Models},
};

/// The model receives exactly the patch in this review. Other staged
/// contents, repository configuration and the current draft stay out.
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    const COPILOT: &str = concat!(
        "GitHub Copilot • online • active saved GitHub.com account\n",
        "Send this patch through gh. This can download Copilot CLI and ",
        "use your AI allowance. Check for sensitive information first."
    );
    let provider = if command == "ai copilot" {
        Provider::Copilot
    } else {
        let model = if let Some(number) = command.strip_prefix("ai saved ") {
            let index = number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or("Choose a saved model number starting at 1.")?;
            Models::load(&app.models_file)?
                .saved
                .into_iter()
                .nth(index)
                .ok_or("Model not found. Open Preferences to check saved models.")?
        } else if let Some(id) = command.strip_prefix("ai ollama ") {
            Model {
                id: id.into(),
                ..Default::default()
            }
            .normalized()?
        } else {
            return Err("Use ai copilot, ai ollama MODEL or ai saved NUMBER.".into());
        };
        if model.endpoint.is_empty() {
            Provider::Ollama(model.id)
        } else {
            Provider::Chat(model)
        }
    };
    let target = match &provider {
        Provider::Copilot => COPILOT.to_owned(),
        Provider::Ollama(model) => format!(
            "Ollama • {model} • 127.0.0.1:11434\nSend this patch to the local Ollama server."
        ),
        Provider::Chat(model) => {
            let key = if model.key_env.is_empty() {
                "No API key".to_owned()
            } else {
                format!("Bearer key from {}", model.key_env)
            };
            format!(
                "Send patch to {}\nModel • {} • {key}\nOnly send to a trusted server. Usage may be billed.",
                model.endpoint, model.id
            )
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
        let selected = crate::git::selection::prepare_with_lines(
            &root,
            &status,
            &app.marked,
            &app.partial,
            true,
        )?;
        let scope = if app.partial.is_empty() {
            "includes full working edits"
        } else {
            "includes selected lines"
        };
        (
            format!("{} checked • {scope}", app.marked.len()),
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
    let visible: std::collections::HashSet<_> = app.visible.iter().map(|f| &f.path).collect();
    let hidden = status
        .files
        .iter()
        .filter(|f| {
            let included = if app.checked {
                app.marked.contains(&f.path)
            } else {
                f.xy[0] != b'.'
            };
            included && !visible.contains(&f.path)
        })
        .count();
    let warning = if hidden > 0 {
        format!("WARNING • Your filter has hidden {hidden} included change(s).\n")
    } else {
        String::new()
    };
    let overwrite = if app.draft.is_empty() {
        ""
    } else {
        "\nReplace the current draft on success. Ctrl-Z restores it."
    };
    let body = format!(
        "{target}\nGenerate an editable message only. No commit will be created.{overwrite}\n{warning}\n{scope} • {} bytes\n{patch}",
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
