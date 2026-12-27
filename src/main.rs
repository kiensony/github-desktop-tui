use crossterm::event::{self, Event, KeyEventKind};
use github_desktop_tui::{
    app::{Action, App, CloneDialog, Request, palette::PaletteSettings},
    git::{diff::patch, inspect},
    input::{
        Intent, Workflow, capture, key,
        mouse::{Mouse, Response},
        workflow_key,
    },
    ui::{render, render_with_mouse},
    workflow::{execute, review},
};
use std::{
    env,
    io::{self, IsTerminal},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Share the idle timer with motion so continuous hovering cannot trigger
/// a terminal query per cell. Recheck before dispatching button events.
fn size_check_due(last: &mut Instant, now: Instant, immediate: bool) -> bool {
    if !immediate && now.duration_since(*last) < Duration::from_millis(250) {
        return false;
    }
    *last = now;
    true
}

fn main() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let argument = args.next();
    let resume = argument.is_none();
    let path = argument.unwrap_or_else(|| ".".into());
    if path == "--help" || path == "-h" {
        println!(
            "github-desktop-tui [WORKTREE]\n  --clone OWNER/NAME NEW_DIR\n  --init NEW_DIR [--readme] [--rust-ignore] [--mit]\n\
             \nWith no path, reopen the last repository or show the welcome screen.\n\
             Use github-desktop-tui . to open the current worktree.\n\
             Set GDT_NO_RECENTS=1 to disable recent paths and automatic reopening.\n\
             m or F10 menu   o open repository   l clone repository   A accounts\n\
             {}\n\
             h History   Enter files / diff   Home details   Esc back\n\
             {}\n\
             Ctrl-S reviews a draft. Ctrl-Y confirms the displayed action. Esc cancels.\n\
             \n{}\n\
             Set GDT_NO_MOUSE=1 to keep native terminal text selection.",
            github_desktop_tui::input::PALETTE_HINTS,
            github_desktop_tui::input::HINTS,
            github_desktop_tui::input::MOUSE_HINTS
        );
        return Ok(());
    }
    let setup = path == "--clone" || path == "--init";
    let path = if path == "--clone" {
        let source = args
            .next()
            .and_then(|s| s.into_string().ok())
            .ok_or("Supply a repository.")?;
        let dir = args.next().ok_or("Choose a new destination.")?;
        if args.next().is_some() {
            return Err("Use --clone OWNER/NAME NEW_DIR.".into());
        }
        eprintln!("Cloning… press q to cancel.");

        let interactive = io::stdin().is_terminal();
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = crossterm::terminal::disable_raw_mode();
            hook(info)
        }));
        if interactive {
            crossterm::terminal::enable_raw_mode()
                .map_err(|_| "Cannot start interactive clone.")?;
        }
        let result = github_desktop_tui::setup::clone_repo(
            &source,
            std::path::Path::new(&dir),
            || {
                interactive
                    && event::poll(Duration::ZERO).unwrap_or(false)
                    && matches!(event::read(),Ok(Event::Key(k)) if matches!(k.code,event::KeyCode::Char('q')|event::KeyCode::Esc)||k.modifiers.contains(event::KeyModifiers::CONTROL))
            },
        );
        if interactive {
            crossterm::terminal::disable_raw_mode().map_err(|_| "Cannot restore terminal.")?;
        }
        result?;
        dir
    } else if path == "--init" {
        let dir = args.next().ok_or("Supply a new directory.")?;
        github_desktop_tui::setup::create(std::path::Path::new(&dir), &args.collect::<Vec<_>>())?;
        dir
    } else {
        if args.next().is_some() {
            return Err("Supply one worktree directory.".into());
        }
        path
    };
    let path = PathBuf::from(path);
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        inspect(&path)?;
        if setup {
            return Ok(());
        }
        return Err("Run in an interactive terminal.".into());
    }
    let mut app = App::default();
    app.plain = env::var_os("NO_COLOR").is_some();
    app.models_file = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .filter(|p| p.is_absolute())
        .map(|p| p.join("github-desktop-tui/models.json"))
        .unwrap_or_default();
    let mut recent_file = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .filter(|p| p.is_absolute() && env::var_os("GDT_NO_RECENTS").is_none())
        .map(|p| p.join("github-desktop-tui/repositories"));
    if let Some(file) = &recent_file {
        match github_desktop_tui::app::read_recent(file) {
            Ok(recent) => app.recent = recent,
            Err(e) => {
                recent_file = None;
                app.notice = e;
            }
        }
    }
    let remember = |app: &mut App| {
        if let Some(file) = &recent_file
            && let Err(e) = app.save_recent(file)
        {
            app.notice = e;
        }
    };
    let target = if resume {
        app.recent.first().map(|repo| repo.path.clone())
    } else {
        Some(path.clone())
    };
    let initial = match target.as_deref().map(|dir| app.open_repository(dir)) {
        None => None,
        Some(Ok(req)) => {
            if !resume {
                remember(&mut app);
            }
            req
        }
        Some(Err(e)) if setup => return Err(e),
        Some(Err(e)) => {
            if resume {
                app.notice = format!("Could not reopen the last repository. {e}");
            } else if !e.contains("Open a Git repository") {
                app.notice = e;
            }
            None
        }
    };
    let palette_file = app.models_file.with_file_name("palette.json");
    match PaletteSettings::load(&palette_file) {
        Ok(palette) => app.palette = palette,
        Err(message) if app.notice.is_empty() => app.notice = message,
        Err(_) => {}
    }
    let (tx, rx) = mpsc::channel::<Request>();
    let (done, results) = mpsc::channel();
    thread::spawn(move || {
        while let Ok(mut req) = rx.recv() {
            for newer in rx.try_iter() {
                req = newer;
            }
            let result = patch(&req.root, &req.file, req.kind, req.opts);
            if done.send(Action::Loaded(req, result)).is_err() {
                break;
            }
        }
    });
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = capture(false);
        previous(info)
    }));
    let session = (|| -> io::Result<()> {
        let mut terminal = ratatui::try_init()?;
        capture(true)?;
        if let Some(req) = initial {
            tx.send(req)
                .map_err(|_| io::Error::other("Patch worker stopped"))?;
        }
        let mut action = None;
        let mut mouse = Mouse::default();
        let mouse_enabled = env::var_os("GDT_NO_MOUSE").is_none();
        let mut dirty = true;
        let mut size_checked = Instant::now();
        let mut fetching: Option<github_desktop_tui::app::FetchJob> = None;
        loop {
            if let Some(panel) = &mut app.clone_dialog {
                use github_desktop_tui::app::CloneUpdate;
                match panel.poll() {
                    CloneUpdate::Idle => {}
                    CloneUpdate::Redraw => dirty = true,
                    CloneUpdate::Open(dest) => {
                        dirty = true;
                        app.clone_dialog = None;
                        match app.open_repository(&dest) {
                            Ok(req) => {
                                app.notice = "Repository cloned and opened".into();
                                remember(&mut app);
                                if let Some(req) = req {
                                    tx.send(req)
                                        .map_err(|_| io::Error::other("Patch worker stopped"))?;
                                }
                            }
                            Err(e) => app.notice = format!("Clone finished. {e}"),
                        }
                    }
                }
            }
            if let Some(chooser) = &mut app.chooser
                && chooser
                    .loading
                    .as_ref()
                    .is_some_and(|job| job.is_finished())
                && let Some(job) = chooser.loading.take()
            {
                let (copilot, local) = job
                    .join()
                    .unwrap_or_else(|_| (false, Err("Model discovery stopped.".into())));
                chooser.unavailable = !copilot;
                match local {
                    Ok(list) => chooser.local = list,
                    Err(e) if chooser.notice.is_empty() => chooser.notice = e,
                    Err(_) => {}
                }
                if chooser.selected == 0 && chooser.models.preferred.is_none() {
                    chooser.selected = chooser.default_index();
                }
                dirty = true;
            }
            if app.finish_generation() {
                dirty = true;
            }
            if fetching.as_ref().is_some_and(|j| j.is_finished())
                && let Some(job) = fetching.take()
            {
                let (dir, result) = job
                    .join()
                    .map_err(|_| io::Error::other("Fetch worker stopped"))?;
                if result.is_err() {
                    app.watches.retain(|w| w.root != dir);
                    app.notice = format!(
                        "Background fetch stopped for {dir:?}. Check remote and credentials."
                    );
                    dirty = true;
                } else if dir == app.root
                    && let Ok((_, new)) = inspect(&dir)
                    && let Some(status) = &mut app.status
                {
                    status.tracking = new.tracking;
                    dirty = true
                }
            }
            if let Some(panel) = &mut app.accounts
                && panel.query.as_ref().is_some_and(|j| j.is_finished())
                && let Some(job) = panel.query.take()
            {
                match job
                    .join()
                    .unwrap_or_else(|_| Err("Account check stopped.".into()))
                {
                    Ok(list) => {
                        panel.list = list;
                        panel.selected = panel.selected.min(panel.list.len() + 1);
                    }
                    Err(e) => panel.notice = e,
                }
                dirty = true;
            }
            if fetching.is_none() && app.review.is_none() {
                fetching = app.next_fetch()
            }
            if let Some(update) = action.take() {
                if let Some(req) = app.update(update) {
                    tx.send(req)
                        .map_err(|_| io::Error::other("Patch worker stopped"))?;
                }
                dirty = true;
            }
            for loaded in results.try_iter() {
                app.update(loaded);
                dirty = true
            }
            dirty |= app.poll_history();
            if dirty {
                terminal.draw(|f| render_with_mouse(f, &app, &mut mouse))?;
                dirty = false
            }
            if !event::poll(Duration::from_millis(40))? {
                // PTY relays can change the window size without a SIGWINCH.
                // Check occasionally while idle, without redrawing unchanged cells.
                if size_check_due(&mut size_checked, Instant::now(), false) {
                    dirty = terminal.size()? != terminal.get_frame().area().as_size();
                }
                continue;
            }
            let event = event::read()?;
            dirty = true;
            let event = if let Event::Mouse(e) = event {
                if !mouse_enabled {
                    dirty = false;
                    continue;
                }
                let immediate = e.kind != event::MouseEventKind::Moved;
                if size_check_due(&mut size_checked, Instant::now(), immediate)
                    && terminal.size()? != terminal.get_frame().area().as_size()
                {
                    mouse = Mouse::default();
                    continue;
                }
                match mouse.event(&mut app, e) {
                    Response::Ignore => {
                        dirty = false;
                        continue;
                    }
                    Response::Redraw => continue,
                    Response::Move(by) => {
                        action = Some(Action::Move(by));
                        continue;
                    }
                    Response::Key(key) => Event::Key(key),
                }
            } else {
                event
            };
            match event {
                Event::Paste(value) => {
                    mouse = Mouse::default();
                    github_desktop_tui::input::paste(&mut app, &value)
                }
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    mouse = Mouse::default();
                    let Some(k) = github_desktop_tui::input::menu_event(&mut app, k) else {
                        continue;
                    };
                    match workflow_key(&mut app, k) {
                        Workflow::Stay => {}
                        Workflow::AddModel => app.add_model_from_picker(),
                        Workflow::SavePalette(next) => {
                            if let Some(panel) = &mut app.model_preferences
                                && let Some(editor) = &mut panel.palette
                            {
                                match next.save(&palette_file, &app.palette) {
                                    Ok(()) => {
                                        app.palette = next;
                                        editor.draft = next;
                                        editor.field = None;
                                        editor.hex.clear();
                                        panel.notice = "Palette saved".into();
                                    }
                                    Err(message) => panel.notice = message,
                                }
                            }
                        }
                        Workflow::SaveModel(change) => {
                            if matches!(change, github_desktop_tui::app::ModelChange::Remove(_)) {
                                let size = terminal.size()?;
                                if size.width < 40 || size.height < 8 {
                                    continue;
                                }
                            }
                            if let Err(e) = app.change_model(change)
                                && let Some(panel) = &mut app.model_preferences
                            {
                                panel.notice = e;
                            }
                        }
                        Workflow::Clone(page) => {
                            let base = app
                                .clone_dialog
                                .take()
                                .map(|panel| panel.base)
                                .or_else(|| app.root.parent().map(PathBuf::from))
                                .or_else(|| path.canonicalize().ok().filter(|p| p.is_dir()))
                                .unwrap_or(env::current_dir()?);
                            app.clone_dialog = Some(CloneDialog::new(page, base));
                        }
                        Workflow::StartClone => {
                            let size = terminal.size()?;
                            if size.width < 40 || size.height < 8 {
                                continue;
                            }
                            if let Some(panel) = &mut app.clone_dialog
                                && let Err(e) = panel.start()
                            {
                                panel.notice = e;
                                panel.target = None;
                            }
                        }
                        Workflow::Accounts(change) => {
                            use github_desktop_tui::github::accounts::{AuthChange, identities};
                            let Some(panel) = &mut app.accounts else {
                                continue;
                            };
                            if let Some(change) = change {
                                let size = terminal.size()?;
                                if size.width < 40
                                    || size.height < 8
                                    || panel.pending.as_ref() != Some(&change)
                                {
                                    continue;
                                }
                                panel.pending = None;
                                let result = change.perform();
                                if matches!(change, AuthChange::Login(_)) {
                                    let size = terminal.size()?;
                                    terminal.resize(ratatui::layout::Rect::new(
                                        0,
                                        0,
                                        size.width,
                                        size.height,
                                    ))?;
                                }
                                if let Err(e) = result {
                                    panel.notice = e;
                                    continue;
                                }
                                panel.notice = "Account updated".into();
                                panel.list.clear();
                                panel.selected = 0;
                            } else {
                                panel.notice.clear();
                            }
                            panel.pinned = github_desktop_tui::git::run_git(
                                &app.root,
                                &["config", "--local", "--get", "desktop.account"],
                                None,
                                512,
                            )
                            .ok()
                            .and_then(|bytes| String::from_utf8(bytes).ok())
                            .map(|s| s.trim().to_owned());
                            panel.env_override = [
                                "GH_TOKEN",
                                "GITHUB_TOKEN",
                                "GH_ENTERPRISE_TOKEN",
                                "GITHUB_ENTERPRISE_TOKEN",
                            ]
                            .iter()
                            .any(|key| env::var_os(key).is_some());
                            panel.query = Some(thread::spawn(identities));
                        }
                        Workflow::Browse(dir) => {
                            let base = if app.status.is_none()
                                && dir == std::path::Path::new(".")
                                && path.is_dir()
                            {
                                &path
                            } else {
                                &dir
                            };
                            let recent = if app.clone_dialog.is_some() {
                                &[][..]
                            } else {
                                &app.recent
                            };
                            match github_desktop_tui::app::Picker::browse(base, recent) {
                                Ok(picker) => app.picker = Some(picker),
                                Err(e) => {
                                    if let Some(picker) = &mut app.picker {
                                        picker.error = e
                                    } else if let Some(panel) = &mut app.clone_dialog {
                                        panel.notice = e
                                    } else {
                                        app.notice = e
                                    }
                                }
                            }
                        }
                        Workflow::Open(path) => match app.open_repository(&path) {
                            Ok(req) => {
                                remember(&mut app);
                                if let Some(req) = req {
                                    tx.send(req)
                                        .map_err(|_| io::Error::other("Patch worker stopped"))?;
                                }
                            }
                            Err(e) => {
                                if let Some(picker) = &mut app.picker {
                                    picker.error = e
                                } else {
                                    app.notice = e
                                }
                            }
                        },
                        Workflow::Complete => {
                            app.notice = app.complete().err().unwrap_or_default();
                            app.focus_draft_end();
                        }
                        Workflow::LoadAmend => match github_desktop_tui::git::run_git(
                            &app.root,
                            &["log", "-1", "--format=%B"],
                            None,
                            1 << 20,
                        ) {
                            Ok(bytes) => {
                                app.draft = String::from_utf8_lossy(&bytes).trim_end().to_string();
                                app.focus_draft_end();
                                app.composing = true;
                            }
                            Err(e) => app.notice = e,
                        },
                        Workflow::Command(command) => {
                            if matches!(command.as_str(), "preferences" | "models") {
                                if let Ok(colors) = PaletteSettings::load(&palette_file) {
                                    app.palette = colors;
                                }
                                app.open_model_preferences();
                                continue;
                            }
                            if command == "ai" {
                                if app.status.is_none() {
                                    app.notice = "Open a repository first.".into();
                                    continue;
                                }
                                if app.composing && app.amend {
                                    app.notice = "Use a new commit draft for AI generation.".into();
                                    continue;
                                }
                                let mut chooser = github_desktop_tui::ai::Chooser {
                                    loading: Some(thread::spawn(|| {
                                        use github_desktop_tui::ai::{has_copilot, installed};
                                        (
                                            has_copilot(),
                                            installed(&std::sync::atomic::AtomicBool::new(false)),
                                        )
                                    })),
                                    ..Default::default()
                                };
                                match github_desktop_tui::ai::models::Models::load(&app.models_file)
                                {
                                    Ok(models) => chooser.models = models,
                                    Err(e) => chooser.notice = e,
                                }
                                chooser.selected = chooser.default_index();
                                app.chooser = Some(chooser);
                                continue;
                            }
                            if command == "image" {
                                if let Err(e) = app.compare_image() {
                                    app.notice = e
                                }
                                continue;
                            }
                            if matches!(
                                command.split_whitespace().next(),
                                Some("suggest" | "groups" | "mark-group")
                            ) {
                                if let Err(e) = app.suggest(&command) {
                                    app.notice = e
                                }
                                continue;
                            }
                            if matches!(
                                command.split_whitespace().next(),
                                Some("open" | "repos" | "alias" | "group" | "forget" | "locate")
                            ) {
                                match app.workspace(&command) {
                                    Ok(req) => {
                                        if matches!(
                                            command.split_whitespace().next(),
                                            Some("open" | "forget" | "locate")
                                        ) {
                                            remember(&mut app);
                                        }
                                        if let Some(req) = req {
                                            tx.send(req).map_err(|_| {
                                                io::Error::other("Patch worker stopped")
                                            })?;
                                        }
                                    }
                                    Err(e) => app.notice = e,
                                }
                                continue;
                            }
                            app.page = 0;
                            match review(&app, &command) {
                                Ok(plan) => {
                                    if command == "history" {
                                        app.page = app
                                            .history_page
                                            .min(plan.body.lines().count().saturating_sub(1))
                                    }
                                    app.review = Some(plan)
                                }
                                Err(e) => app.notice = e,
                            }
                        }
                        Workflow::Confirm => {
                            let size = terminal.size()?;
                            if size.width < 40 || size.height < 8 {
                                continue;
                            }
                            let Some(plan) = app.review.take() else {
                                continue;
                            };
                            app.page = 0;
                            if matches!(
                                plan.steps.as_slice(),
                                [github_desktop_tui::workflow::Step::Generate { .. }]
                            ) {
                                match github_desktop_tui::ai::start(&app, plan) {
                                    Ok(job) => {
                                        app.generating = Some(job);
                                        app.notice = "Generating AI draft… Esc cancel".into();
                                    }
                                    Err(e) => app.notice = e,
                                }
                                continue;
                            }
                            app.notice = "Running Git and applicable hooks…".into();
                            terminal.draw(|f| render(f, &app))?;
                            let outcome = if matches!(
                                plan.steps.as_slice(),
                                [github_desktop_tui::workflow::Step::Watch(_)]
                            ) {
                                app.watch(&plan)
                            } else {
                                execute(&app, &plan)
                            };
                            match outcome {
                                Ok(draft) => {
                                    app.preferences();
                                    if app.notify {
                                        eprint!("\x07");
                                    }
                                    app.notice = "Completed".into();
                                    if let Some(id) = plan.title.strip_prefix("rerun ") {
                                        match review(&app,&format!("run {id}")){Ok(view)=>app.review=Some(view),Err(_)=>app.notice="Rerun requested. Status refresh failed. Check :runs.".into()}
                                    }
                                    app.applied(&plan.title, draft);
                                }
                                Err(e) => app.notice = e,
                            }
                            if plan.steps.iter().any(|s| {
                                matches!(s, github_desktop_tui::workflow::Step::Interactive(_))
                            }) {
                                let size = terminal.size()?;
                                terminal.resize(ratatui::layout::Rect::new(
                                    0,
                                    0,
                                    size.width,
                                    size.height,
                                ))?;
                            }
                            match inspect(&app.root) {
                                Ok((_, s)) => action = Some(Action::Refresh(s)),
                                Err(e) => app.notice = e,
                            }
                        }
                        Workflow::Pass => match key(&mut app, k) {
                            Intent::Quit => break,
                            Intent::Stay => {}
                            Intent::Resize(divider, delta) => {
                                divider.adjust(&mut app, terminal.size()?, delta)
                            }
                            Intent::Refresh => match inspect(&app.root) {
                                Ok((_, status)) => action = Some(Action::Refresh(status)),
                                Err(e) => app.notice = e,
                            },
                            Intent::Change(a) => action = Some(a),
                        },
                    }
                }
                _ => {}
            }
        }
        Ok(())
    })();
    let cursor = capture(false);
    let restore = ratatui::try_restore();
    session
        .and(cursor)
        .and(restore)
        .map_err(|e| format!("Terminal error: {e}"))
}

#[test]
fn idle_and_hover_share_a_timer_but_clicks_always_recheck_the_terminal() {
    let start = Instant::now();
    let mut last = start;
    let mut check =
        |ms, immediate| size_check_due(&mut last, start + Duration::from_millis(ms), immediate);
    assert!(!check(240, false));
    assert!(check(250, false));
    assert!(!check(252, false));
    assert!(check(253, true));
    assert!(check(254, true));
    assert!(!check(500, false));
    assert!(check(504, false));
}
