use super::*;
use crate::github::accounts::{Accounts, AuthChange};

pub(super) fn render_accounts(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    panel: &Accounts,
    mouse: &mut Mouse,
) {
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let block = Block::bordered()
        .title(" GitHub Accounts ")
        .border_style(Style::new().cyan());
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let hints = if panel.pending.is_some() {
        if area.width < 40 || area.height < 8 {
            "Esc cancel • enlarge terminal"
        } else {
            "Esc cancel"
        }
    } else if panel.enterprise.is_some() {
        "Esc cancel  Enter review sign-in"
    } else if app.status.is_some() {
        "Esc back  Enter choose  l login  e enterprise  L clone  d sign out  p use here  u unpin  r refresh"
    } else {
        "Esc back  Enter choose  l login  e enterprise  L clone  d sign out  r refresh"
    };
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), footer);
    if let Some(change) = &panel.pending {
        if area.height >= 8 {
            confirmation(frame, footer, mouse, "confirm", app.armed);
        }
        let (title, info) = match change {
            AuthChange::Login(host) => (
                format!("Sign in to {}", safe(host)),
                "Continue in your browser with GitHub CLI. Follow the device code prompt in this terminal. GitHub CLI stores credentials in the system credential store or a plain-text file if that store is unavailable. Only use a host you trust.",
            ),
            AuthChange::Switch(account) => (
                format!("Switch to {}/{}", safe(&account.host), safe(&account.login)),
                "Make this account active for GitHub CLI on this host across repositories. Repository overrides and Git author settings stay unchanged.",
            ),
            AuthChange::Logout(account) => (
                format!(
                    "Sign out of {}/{}",
                    safe(&account.host),
                    safe(&account.login)
                ),
                "Remove this saved account locally across repositories. Git credentials for this host may be cleared. The OAuth token stays valid. Repository overrides may need updating.",
            ),
        };
        let lines = vec![
            Line::from(title).yellow().bold(),
            Line::default(),
            Line::from(info),
        ];
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
        return;
    }
    if let Some(host) = &panel.enterprise {
        frame.render_widget(
            Paragraph::new(vec![
                "GitHub Enterprise hostname".bold().into(),
                "Example  github.example.org".dark_gray().into(),
                Line::from(format!("{}▏", safe(host))).cyan(),
                Line::from(safe(&panel.notice)).yellow(),
            ])
            .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    }
    let mut notes = Vec::new();
    if !panel.notice.is_empty() {
        notes.push(Line::from(safe(&panel.notice)).yellow());
    }
    if panel.query.is_some() {
        notes.push("Checking saved accounts with gh…".cyan().into());
    } else if panel.list.is_empty() && panel.notice.is_empty() {
        notes.push("Signed out • Choose a host to get started.".cyan().into());
    }
    if let Some(pin) = &panel.pinned {
        notes.push(Line::from(format!("Repository account  {}", safe(pin))).cyan());
    }
    if panel.env_override {
        notes.push(
            "A token in your environment can override the active gh account."
                .yellow()
                .into(),
        );
    }
    if inner.height >= 10 {
        notes.push(
            "Git author name and email are configured separately."
                .dark_gray()
                .into(),
        );
    }
    let [list, notes_area] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length((notes.len() as u16).min(inner.height.saturating_sub(2))),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(notes).wrap(Wrap { trim: false }), notes_area);
    let offset = panel
        .selected
        .saturating_sub(usize::from(list.height.saturating_sub(1)));
    let options = [
        "Sign in to GitHub.com".into(),
        "Sign in to GitHub Enterprise".into(),
    ]
    .into_iter()
    .chain(panel.list.iter().map(|a| {
        format!(
            "{}  @{}  •  {}",
            if a.active { "Active" } else { "Saved " },
            safe(&a.login),
            safe(&a.host)
        )
    }));
    let lines: Vec<_> = options
        .enumerate()
        .skip(offset)
        .take(list.height as usize)
        .map(|(i, s)| {
            let row = Rect::new(list.x, list.y + (i - offset) as u16, list.width, 1);
            mouse.regions.push((row, Target::Account(i)));
            if i == panel.selected {
                Line::from(format!("› {s}")).black().on_cyan().bold()
            } else {
                Line::from(format!("  {s}"))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), list);
}
