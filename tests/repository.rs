use github_desktop_tui::git::{status::*, *};
use std::{fs, path::Path, process::Command};
fn git(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    out.stdout
}
fn repo() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgSign", "false"),
        ("core.hooksPath", "/dev/null"),
        ("core.excludesFile", "/dev/null"),
    ] {
        git(d.path(), &["config", key, value]);
    }
    d
}
#[test]
fn discovers_nested_worktree_without_touching_index() {
    let d = repo();
    let p = d.path();
    let sub = p.join("nested");
    fs::create_dir(&sub).unwrap();
    let (root, s) = inspect(&sub).unwrap();
    assert_eq!(root, p.canonicalize().unwrap());
    assert_eq!(s.branch, Branch::Unborn("main".into()));
    assert!(s.files.is_empty());
    fs::write(sub.join("-*\n"), "one").unwrap();
    git(p, &["add", "nested"]);
    fs::write(sub.join("-*\n"), "two").unwrap();
    let before = fs::read(p.join(".git/index")).unwrap();
    let s = inspect(p).unwrap().1;
    assert_eq!(s.files[0].xy, *b"AM");
    assert_eq!(s.files[0].path, Path::new("nested/-*\n"));
    assert_eq!(before, fs::read(p.join(".git/index")).unwrap());
    git(p, &["commit", "-m", "initial"]);
    git(p, &["switch", "--detach"]);
    assert!(matches!(inspect(p).unwrap().1.branch, Branch::Detached(_)));
}
#[test]
fn patches_are_literal_and_separate() {
    use diff::*;
    let d = repo();
    let p = d.path();
    for file in ["-*.txt", "-other.txt"] {
        fs::write(p.join(file), file).unwrap();
    }
    git(p, &["add", "--all"]);
    fs::write(p.join("-*.txt"), "work").unwrap();
    let get = |kind| {
        patch(
            p,
            inspect(p)
                .unwrap()
                .1
                .files
                .iter()
                .min_by_key(|f| &f.path)
                .unwrap(),
            kind,
            Options::default(),
        )
    };
    let index = get(Kind::Staged).unwrap();
    let work = get(Kind::Unstaged).unwrap();
    assert!(index.contains("+-*.txt") && !index.contains("other") && !index.contains("work"));
    assert!(work.contains("+work") && work.contains("--*.txt"));
    fs::write(p.join("!"), "preview").unwrap();
    assert!(get(Kind::Unstaged).unwrap().contains("+preview"));
    fs::write(p.join("!"), [0, 42]).unwrap();
    assert!(get(Kind::Unstaged).unwrap().contains("Binary"));
    fs::write(p.join("!"), vec![65; 2 << 20]).unwrap();
    assert!(get(Kind::Unstaged).unwrap_err().contains("large"));
}
#[test]
fn rename_and_conflict_are_explicit() {
    use diff::*;
    let d = repo();
    let p = d.path();
    fs::write(p.join("old"), "one").unwrap();
    git(p, &["add", "old"]);
    git(p, &["commit", "-m", "first"]);
    git(p, &["mv", "old", "new"]);
    let rename = &inspect(p).unwrap().1.files[0];
    assert_eq!(rename.old.as_deref(), Some(Path::new("old")));
    assert!(
        patch(p, rename, Kind::Staged, Options::default())
            .unwrap()
            .contains("rename to new")
    );
    git(p, &["commit", "-m", "move"]);
    git(p, &["switch", "-c", "side"]);
    for content in ["side", "main"] {
        fs::write(p.join("new"), content).unwrap();
        git(p, &["commit", "-am", content]);
        git(p, &["switch", "main"]);
    }
    assert!(
        !Command::new("git")
            .args(["merge", "side"])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(p)
            .output()
            .unwrap()
            .status
            .success()
    );
    let conflict = &inspect(p).unwrap().1.files[0];
    assert!(conflict.conflict);
    assert!(
        patch(p, conflict, Kind::Unstaged, Options::default())
            .unwrap_err()
            .contains("Conflict")
    );
}
#[test]
fn review_names_exact_marked_paths_and_detects_edits() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    for name in ["a", "b", "c"] {
        fs::write(p.join(name), "one").unwrap();
    }
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.marked.extend(["a".into(), "c".into()]);
    let plan = changes(&app, "stage").unwrap();
    assert!(plan.body.contains("+one"));
    assert_eq!(plan.steps.len(), 1);
    assert!(git(p, &["ls-files"]).is_empty());
    fs::write(p.join("a"), "two").unwrap();
    assert!(plan != changes(&app, "stage").unwrap());
    assert!(changes(&app, "unstage").is_err());
}
#[test]
fn commit_review_shows_hidden_index_and_author() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    fs::write(p.join("a"), "first").unwrap();
    git(p, &["add", "a"]);
    fs::write(p.join("a"), "second").unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.update(Action::Filter("missing".into()));
    app.draft = "Title\n\nBody\n\nCo-authored-by: T <t@example.invalid>".into();
    let plan = commit_review(&app, "commit").unwrap();
    assert!(plan.body.lines().next().unwrap().ends_with('>'));
    assert!(plan.body.contains("hidden") && plan.body.contains("test@example.invalid"));
    assert!(plan.body.contains("+first") && !plan.body.contains("second"));
    assert!(commit_review(&app, "amend").is_err());
    app.draft.clear();
    assert!(commit_review(&app, "commit").is_err());
}
#[test]
fn ignore_escapes_globs_and_prevents_symlink_writes() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    fs::write(p.join("a*b"), "new").unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "ignore").unwrap();
    assert!(plan.body.contains("/a\\*b"));
    assert!(!p.join(".gitignore").exists());
    std::os::unix::fs::symlink("a*b", p.join(".gitignore")).unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    assert!(review(&app, "ignore *.tmp").is_err());
    assert!(review(&app, "unknown").is_err());
}
#[test]
fn confirmed_changes_preserve_partial_edits_and_reject_stale_content() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    let file = p.join("a");
    fs::write(&file, "a\nb\nc\n").unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let apply = |app: &mut App, cmd: &str| {
        let plan = review(app, cmd).unwrap();
        if let Some(draft) = execute(app, &plan).unwrap() {
            app.draft = draft
        }
        app.update(Action::Refresh(inspect(p).unwrap().1))
    };
    apply(&mut app, "stage");
    apply(&mut app, "unstage");
    assert!(git(p, &["ls-files"]).is_empty());
    apply(&mut app, "stage all");
    app.draft = "first\n\nBody".into();
    apply(&mut app, "commit");
    assert_eq!(git(p, &["log", "-1", "--format=%s"]), b"first\n");
    fs::write(&file, "a\nextra\nb\nc\nother\n").unwrap();
    let req = app.update(Action::Refresh(inspect(p).unwrap().1)).unwrap();
    let view = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
    app.update(Action::Loaded(req, Ok(view)));
    app.scroll = 6;
    apply(&mut app, "stage line");
    assert_eq!(git(p, &["show", ":a"]), b"a\nextra\nb\nc\n");
    let plan = review(&app, "discard").unwrap();
    fs::write(&file, "newer\n").unwrap();
    assert!(execute(&app, &plan).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"newer\n");
    apply(&mut app, "discard");
    assert_eq!(fs::read(&file).unwrap(), b"a\nextra\nb\nc\n");
    app.draft = "second".into();
    apply(&mut app, "commit");
    app.draft = "corrected".into();
    apply(&mut app, "amend");
    assert_eq!(git(p, &["log", "-1", "--format=%s"]), b"corrected\n");
    apply(&mut app, "undo");
    assert_eq!(git(p, &["log", "-1", "--format=%s"]), b"first\n");
    assert_eq!(git(p, &["show", ":a"]), b"a\nextra\nb\nc\n");
    apply(&mut app, "ignore *.local");
    assert_eq!(fs::read(p.join(".gitignore")).unwrap(), b"*.local\n");
}
#[test]
fn history_lists_exact_paths_and_first_parent_changes_without_local_edits() {
    use github_desktop_tui::git::history::{commit, patch};
    use std::os::unix::ffi::OsStrExt;
    let d = repo();
    let p = d.path();
    let head = || {
        String::from_utf8(git(p, &["rev-parse", "HEAD"]))
            .unwrap()
            .trim()
            .to_owned()
    };
    let old = std::ffi::OsStr::from_bytes(b"-*\n\xff");
    fs::write(p.join(old), "one\n").unwrap();
    git(p, &["add", "--all"]);
    git(p, &["commit", "-m", "first", "-m", "details"]);
    let first = head();
    git(p, &["switch", "-qc", "topic"]);
    fs::rename(p.join(old), p.join("new path")).unwrap();
    git(p, &["add", "--all"]);
    git(p, &["commit", "-m", "move"]);
    git(p, &["switch", "-q", "main"]);
    git(p, &["commit", "--allow-empty", "-m", "empty"]);
    let empty = head();
    git(p, &["merge", "-m", "merged", "topic"]);
    fs::write(p.join("local"), "staged").unwrap();
    git(p, &["add", "local"]);
    fs::write(p.join("new path"), "worktree").unwrap();
    let index = fs::read(p.join(".git/index")).unwrap();

    let root = commit(p, &first).unwrap();
    assert_eq!(root.oid, first);
    assert!(root.author.contains("Test"));
    assert_eq!(root.message, "first\n\ndetails");
    assert!(!root.merge);
    assert_eq!(root.files.len(), 1);
    assert_eq!(root.files[0].kind, 'A');
    assert_eq!(root.files[0].path, Path::new(old));
    assert!(patch(p, &first, &root.files[0]).unwrap().contains("+one"));
    assert!(commit(p, &empty).unwrap().files.is_empty());
    let merged = commit(p, &head()).unwrap();
    assert!(merged.merge);
    assert_eq!(merged.files.len(), 1);
    assert_eq!(merged.files[0].kind, 'R');
    assert_eq!(merged.files[0].old.as_deref(), Some(Path::new(old)));
    assert_eq!(merged.files[0].path, Path::new("new path"));
    let moved = patch(p, &merged.oid, &merged.files[0]).unwrap();
    assert!(moved.contains("rename from") && moved.contains("rename to new path"));
    let mut app = github_desktop_tui::app::App::default();
    app.root = p.into();
    let shown = github_desktop_tui::workflow::review(&app, "show HEAD").unwrap();
    assert!(shown.body.contains("rename to new path"));
    assert!(commit(p, "--all").is_err());
    assert!(commit(p, &"0".repeat(40)).is_err());
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), index);
}
#[test]
fn history_patch_is_limited_to_the_selected_commit_and_literal_path() {
    use github_desktop_tui::git::history::{commit, patch};
    let d = repo();
    let p = d.path();
    for name in ["-*.txt", "-other.txt", "removed"] {
        fs::write(p.join(name), "base\n").unwrap();
    }
    git(p, &["add", "--all"]);
    git(p, &["commit", "-qm", "base"]);
    fs::write(p.join("-*.txt"), "wanted\n").unwrap();
    fs::write(p.join("-other.txt"), "unrelated\n").unwrap();
    fs::write(p.join("binary"), [0, 1, 2]).unwrap();
    fs::remove_file(p.join("removed")).unwrap();
    git(p, &["add", "--all"]);
    git(p, &["commit", "-qm", "edits"]);
    let oid = String::from_utf8(git(p, &["rev-parse", "HEAD"])).unwrap();
    fs::write(p.join("-*.txt"), "later\n").unwrap();
    git(p, &["commit", "-qam", "later"]);
    fs::write(p.join("-*.txt"), "working\n").unwrap();
    let detail = commit(p, oid.trim()).unwrap();
    let get = |i: usize| patch(p, &detail.oid, &detail.files[i]).unwrap();
    let text = get(0);
    assert!(text.contains("-base\n+wanted"));
    assert!(!text.contains("unrelated") && !text.contains("later") && !text.contains("working"));
    assert!(get(2).contains("Binary files"));
    assert!(get(3).contains("deleted file") && get(3).contains("-base"));
    assert!(patch(p, "--all", &detail.files[0]).is_err());
}
#[test]
fn entering_a_history_file_finds_the_edit_even_if_the_preview_is_pending() {
    use crossterm::event::KeyCode::{Enter, Esc, Home};
    use github_desktop_tui::{app::App, input::workflow_key, workflow::review};
    let d = repo();
    let p = d.path();
    for word in ["before", "after"] {
        fs::write(p.join("a"), format!("context\ncontext\ncontext\n{word}\n")).unwrap();
        git(p, &["add", "a"]);
        git(p, &["commit", "-qm", word, "-m", "long\ncommit\nmessage"]);
    }
    let mut app = App::default();
    app.root = p.into();
    app.review = Some(review(&app, "history").unwrap());
    app.poll_history();
    workflow_key(&mut app, Enter.into());
    for _ in 0..2 {
        workflow_key(&mut app, Enter.into());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.poll_history();
            let view = app.history.as_ref().unwrap();
            if !view.rows.is_empty() {
                let mut t =
                    ratatui::Terminal::new(ratatui::backend::TestBackend::new(34, 10)).unwrap();
                t.draw(|frame| github_desktop_tui::ui::render(frame, &app))
                    .unwrap();
                let screen = format!("{}", t.backend());
                assert!(
                    screen.contains("+after") && screen.contains("-before"),
                    "{screen}"
                );
                break;
            }
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        workflow_key(&mut app, Home.into());
        app.poll_history();
        assert_eq!(app.history.as_ref().unwrap().scroll, 0);
        workflow_key(&mut app, Esc.into());
    }
}
#[test]
fn history_worker_discards_old_commit_and_file_previews() {
    use github_desktop_tui::{app::App, workflow::review};
    use std::time::{Duration, Instant};
    let d = repo();
    let p = d.path();
    for version in ["one", "two"] {
        for file in ["a", "b"] {
            fs::write(p.join(file), format!("{file}-{version}\n")).unwrap();
        }
        git(p, &["add", "--all"]);
        git(p, &["commit", "-qm", version]);
    }
    let mut app = App::default();
    app.root = p.into();
    app.rows = github_desktop_tui::ui::numbered("working");
    app.review = Some(review(&app, "history").unwrap());
    assert!(app.poll_history());
    app.page = 1;
    let wait = |app: &mut App, expected: &str| {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            app.poll_history();
            let view = app.history.as_ref().unwrap();
            assert!(view.error.is_empty(), "{}", view.error);
            if !view.rows.is_empty() {
                assert!(view.rows.iter().any(|row| row.text == expected));
                return;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait(&mut app, "+a-one");
    let view = app.history.as_mut().unwrap();
    assert_eq!(view.entries.len(), 2);
    assert_eq!(view.entries[1].subject, "one");
    assert_eq!(view.detail.as_ref().unwrap().message, "one");
    view.file = 1;
    view.scroll = 7;
    view.pan = 12;
    assert!(app.poll_history());
    let view = app.history.as_ref().unwrap();
    assert!(view.rows.is_empty());
    assert_eq!((view.scroll, view.pan), (0, 0));
    app.page = 0;
    app.poll_history();
    app.page = 1;
    wait(&mut app, "+a-one");
    assert!(app.history.as_ref().unwrap().detail.is_some());
    app.page = 0;
    wait(&mut app, "+a-two");
    app.history.as_mut().unwrap().file = 1;
    wait(&mut app, "+b-two");
    assert_eq!(app.rows[0].text, "working");
    app.review = None;
    app.poll_history();
    assert!(app.history.is_none());
    app.review = Some(review(&app, "history 2").unwrap());
    app.poll_history();
    assert!(app.history.as_ref().unwrap().entries.is_empty());
}
#[test]
fn history_separates_author_and_subject_text_from_publication_status() {
    use github_desktop_tui::{app::App, workflow::review};
    let d = repo();
    let p = d.path();
    git(p, &["config", "user.name", "First • Last"]);
    git(
        p,
        &[
            "commit",
            "--allow-empty",
            "-qm",
            "Keep the label • unpushed",
        ],
    );
    git(p, &["commit", "--allow-empty", "-qm", "published"]);
    git(p, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(p, &["commit", "--allow-empty", "-qm", "next"]);
    let mut app = App::default();
    app.root = p.into();
    app.review = Some(review(&app, "history").unwrap());
    app.poll_history();
    let entries = &app.history.as_ref().unwrap().entries;
    assert!(entries[0].unpushed);
    assert!(!entries[2].unpushed);
    assert!(entries[2].author_date.ends_with("First • Last"));
    assert_eq!(entries[2].subject, "Keep the label • unpushed");
}
#[test]
fn history_details_range_and_refs_are_read_only() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::review};
    let mut app = App::default();
    app.root = p.into();
    let view = |cmd| review(&app, cmd).unwrap().body;
    assert!(view("help").contains("reorder"));
    assert!(view("history").contains("No commits"));
    for text in ["first", "second"] {
        fs::write(p.join("a b"), text).unwrap();
        git(p, &["add", "--all"]);
        git(p, &["commit", "-m", text, "-m", "description"]);
    }
    git(p, &["tag", "v2"]);
    git(p, &["branch", "side", "HEAD~"]);
    let log = view("history");
    for part in ["v2", "Test", "second", "first", "unpushed"] {
        assert!(log.contains(part));
    }
    for (page, name) in [("history", "HEAD"), ("history 1", "HEAD~")] {
        let oid = String::from_utf8(git(p, &["rev-parse", name])).unwrap();
        assert!(view(page).starts_with(oid.trim()));
    }
    assert!(view("history 2").contains("No matches"));
    assert!(review(&app, "history invalid").is_err());
    assert!(view("show HEAD a b").contains("description"));
    assert!(view("range side HEAD").contains("+second"));
    assert!(view("compare side").contains("second"));
    assert!(view("branches si").contains("side"));
    assert!(view("tags").contains("v2"));
    assert!(review(&app, "show --output=bad").is_err());
    assert!(!p.join("bad").exists());
    assert!(git(p, &["status", "--porcelain"]).is_empty());
}
#[test]
fn branch_tag_stash_and_detached_operations_are_reviewed() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "first"]);
    let apply = |cmd: &str| {
        let plan = review(&app, cmd).unwrap();
        assert!(!plan.body.is_empty());
        execute(&app, &plan).unwrap();
    };
    for invalid in [
        "new --help",
        "new bad..name",
        "switch -",
        "delete main",
        "tag --force HEAD",
        "drop x",
    ] {
        assert!(review(&app, invalid).is_err(), "{invalid}")
    }
    apply("new topic HEAD");
    apply("switch topic");
    fs::write(p.join("n"), "work").unwrap();
    let plan = review(&app, "switch main").unwrap();
    assert!(plan.body.contains("carry"));
    apply("switch-stash main");
    assert!(!p.join("n").exists());
    assert!(review(&app, "stash-show 0").unwrap().body.contains("+work"));
    apply("restore-stash 0");
    assert!(p.join("n").exists());
    apply("drop 0");
    apply("rename topic updated");
    apply("delete updated");
    apply("tag v1 HEAD release candidate");
    assert_eq!(git(p, &["cat-file", "-t", "v1"]), b"tag\n");
    apply("detach v1");
    assert!(matches!(inspect(p).unwrap().1.branch, Branch::Detached(_)));
    apply("switch main");
    apply("untag v1");
    assert!(git(p, &["tag"]).is_empty());
}
#[test]
fn integration_preview_predicts_conflicts_and_supports_abort_and_continue() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    let write = |s: &str| {
        fs::write(p.join("f"), s).unwrap();
        git(p, &["add", "f"]);
        git(p, &["commit", "-m", s]);
    };
    write("base");
    git(p, &["switch", "-c", "topic"]);
    write("topic");
    git(p, &["switch", "main"]);
    write("main");
    let plan = review(&app, "merge topic").unwrap();
    assert!(plan.body.contains("conflict"));
    assert!(git(p, &["status", "--porcelain"]).is_empty());
    assert!(execute(&app, &plan).is_err());
    assert!(review(&app, "continue").is_err());
    let abort = review(&app, "abort").unwrap();
    assert!(abort.body.contains("merge"));
    execute(&app, &abort).unwrap();
    assert_eq!(fs::read(p.join("f")).unwrap(), b"main");
    assert!(execute(&app, &review(&app, "merge topic").unwrap()).is_err());
    app.update(github_desktop_tui::app::Action::Refresh(
        inspect(p).unwrap().1,
    ));
    let choice = review(&app, "resolve theirs").unwrap();
    assert!(choice.body.contains("topic"));
    execute(&app, &choice).unwrap();
    assert_eq!(fs::read(p.join("f")).unwrap(), b"topic");
    assert!(inspect(p).unwrap().1.files[0].conflict);
    fs::write(p.join("f"), "resolved").unwrap();
    git(p, &["add", "f"]);
    execute(&app, &review(&app, "continue").unwrap()).unwrap();
    assert_eq!(git(p, &["show", "HEAD:f"]), b"resolved");
    assert!(review(&app, "abort").is_err());
}
#[test]
fn reorder_requires_exact_linear_suffix_and_squash_uses_message() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    for name in ["base", "a", "b"] {
        fs::write(p.join(name), name).unwrap();
        git(p, &["add", name]);
        git(p, &["commit", "-m", name]);
    }
    assert!(review(&app, "reorder HEAD HEAD").is_err());
    let plan = review(&app, "reorder HEAD HEAD~1").unwrap();
    assert!(plan.body.contains(" b") && plan.body.contains(" a"));
    execute(&app, &plan).unwrap();
    assert_eq!(git(p, &["log", "--format=%s"]), b"a\nb\nbase\n");
    let tree = git(p, &["rev-parse", "HEAD^{tree}"]);
    let plan = review(&app, "squash 2 combined changes").unwrap();
    execute(&app, &plan).unwrap();
    assert_eq!(git(p, &["log", "--format=%s"]), b"combined changes\nbase\n");
    assert_eq!(git(p, &["rev-parse", "HEAD^{tree}"]), tree);
}
#[test]
fn pick_revert_reset_rebase_and_squash_merge_keep_expected_files() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "base"]);
    git(p, &["switch", "-c", "topic"]);
    for name in ["a", "b"] {
        fs::write(p.join(name), name).unwrap();
        git(p, &["add", name]);
        git(p, &["commit", "-m", name]);
    }
    git(p, &["switch", "main"]);
    let apply = |cmd: &str| {
        let plan = review(&app, cmd).unwrap();
        execute(&app, &plan).unwrap();
    };
    apply("pick topic~1 topic");
    assert!(p.join("a").exists() && p.join("b").exists());
    apply("revert HEAD");
    assert!(!p.join("b").exists());
    apply("reset HEAD~1");
    assert_eq!(git(p, &["status", "--porcelain"]), b" D b\n");
    git(p, &["restore", "b"]);
    git(p, &["switch", "-c", "other", "topic~2"]);
    fs::write(p.join("c"), "c").unwrap();
    git(p, &["add", "c"]);
    git(p, &["commit", "-m", "extra"]);
    apply("rebase topic");
    assert!(p.join("a").exists() && p.join("c").exists());
    git(p, &["switch", "-c", "empty", "topic~2"]);
    git(p, &["update-ref", "refs/remotes/upstream/main", "topic"]);
    git(
        p,
        &[
            "symbolic-ref",
            "refs/remotes/upstream/HEAD",
            "refs/remotes/upstream/main",
        ],
    );
    assert!(
        review(&app, "update")
            .unwrap()
            .body
            .contains("upstream/main")
    );
    apply("squash-merge topic combined");
    assert_eq!(git(p, &["log", "-1", "--format=%s"]), b"combined\n");
    assert_eq!(git(p, &["diff", "--name-only", "HEAD~", "HEAD"]), b"a\nb\n");
}
#[test]
fn linked_worktrees_block_dirty_removal_and_prune_missing_paths() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "root"]);
    let outside = tempfile::tempdir().unwrap();
    let a = outside.path().join("one dir");
    let b = outside.path().join("two");
    let apply = |cmd: &str| {
        let plan = review(&app, cmd).unwrap();
        execute(&app, &plan).unwrap();
    };
    apply(&format!("worktree-new dev {}", a.display()));
    assert_eq!(inspect(&a).unwrap().1.branch, Branch::Named("dev".into()));
    assert!(review(&app, &format!("worktree-add dev {}", b.display())).is_err());
    apply(&format!("worktree-move {} | {}", a.display(), b.display()));
    fs::write(b.join("new"), "content").unwrap();
    let remove = format!("worktree-remove {}", b.display());
    assert!(review(&app, &remove).is_err());
    fs::remove_file(b.join("new")).unwrap();
    apply(&remove);
    assert!(!b.exists());
    apply(&format!("worktree-add dev {}", a.display()));
    fs::remove_dir_all(&a).unwrap();
    let prune = review(&app, "worktree-prune").unwrap();
    assert!(prune.body.contains("one"));
    execute(&app, &prune).unwrap();
    assert!(!review(&app, "worktrees").unwrap().body.contains("one dir"));
}
#[test]
fn switching_repositories_preserves_palette_even_when_color_is_disabled() {
    use github_desktop_tui::app::{App, palette::Palette};
    let color = repo();
    let plain = repo();
    git(color.path(), &["config", "desktop.appearance", "color"]);
    git(plain.path(), &["config", "desktop.appearance", "plain"]);
    let mut app = App::default();
    app.palette.selected = Palette::Forest;
    app.palette.custom = Some([[12, 34, 56]; 8]);
    let original = app.palette;
    app.open_repository(plain.path()).unwrap();
    assert!(app.plain);
    assert_eq!(app.palette, original);
    app.open_repository(color.path()).unwrap();
    assert!(!app.plain);
    assert_eq!(app.palette, original);
}

#[test]
fn switching_worktrees_keeps_the_window_split_and_resets_file_scroll() {
    let first = repo();
    let second = repo();
    let mut app = github_desktop_tui::app::App::default();
    app.open_repository(first.path()).unwrap();
    app.sidebar = Some(57);
    app.commit_rows = Some(10);
    app.file_top = 4;
    app.open_repository(second.path()).unwrap();
    assert_eq!(app.sidebar_width(128), Some(57));
    assert_eq!(app.commit_rows, Some(10));
    assert_eq!(app.file_top, 0);
    app.sidebar = Some(41);
    app.open_repository(first.path()).unwrap();
    assert_eq!(app.sidebar_width(128), Some(41));
}

#[test]
fn repository_switch_restores_draft_and_resolves_aliases() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::app::App;
    let other = repo();
    let mut app = App::default();
    app.workspace(&format!("open {}", p.display())).unwrap();
    app.draft = "draft".into();
    app.workspace("alias home").unwrap();
    app.workspace("group GroupA").unwrap();
    app.workspace(&format!("open {}", other.path().display()))
        .unwrap();
    assert!(app.draft.is_empty());
    app.workspace("repos home").unwrap();
    let list = &app.review.as_ref().unwrap().body;
    assert!(list.contains("GroupA") && list.contains("home"));
    assert!(!list.contains(&other.path().display().to_string()));
    app.workspace("open home").unwrap();
    assert_eq!(app.draft, "draft");
    app.workspace("forget 2").unwrap();
    assert!(other.path().exists());
    assert!(app.workspace("open /nonexistent").is_err());
    assert_eq!(app.root, p);
}
#[test]
fn remote_previews_hide_credentials_and_fetch_local_tracking_refs() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    let other = repo();
    git(other.path(), &["commit", "--allow-empty", "-m", "remote"]);
    git(
        p,
        &["remote", "add", "origin", other.path().to_str().unwrap()],
    );
    git(
        p,
        &[
            "remote",
            "add",
            "private",
            "https://example:example@example.invalid/r?fake=1",
        ],
    );
    let list = review(&app, "remotes").unwrap();
    assert!(list.body.contains("origin"));
    assert!(!list.body.contains("example:example") && !list.body.contains("fake"));
    assert!(review(&app, "remote origin https://user@example.invalid/a").is_err());
    execute(&app, &review(&app, "fetch origin").unwrap()).unwrap();
    assert!(git(p, &["rev-parse", "origin/main"]).len() > 30);
    git(p, &["switch", "-C", "main", "origin/main"]);
    execute(&app, &review(&app, "track origin/main").unwrap()).unwrap();
    assert!(inspect(p).unwrap().1.tracking.contains("origin/main"));
    git(other.path(), &["commit", "--allow-empty", "-m", "second"]);
    execute(&app, &review(&app, "pull").unwrap()).unwrap();
    assert_eq!(git(p, &["log", "-1", "--format=%s"]), b"second\n");
    let push = review(&app, "push origin").unwrap();
    assert!(push.body.contains("refs/heads/main"));
    assert!(review(&app, "push --all").is_err());
    assert!(review(&app, "lease origin").is_err());
}
#[test]
fn github_actions_require_review_and_reject_option_injection() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "base"]);
    git(
        p,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/sample/repository.git",
        ],
    );
    for cmd in [
        "pr-checkout --force",
        "rerun --all",
        "publish owner/repo hidden test",
        "pr-open nope",
        "pr-new --help",
        "account bad",
    ] {
        assert!(review(&app, cmd).is_err(), "{cmd}")
    }
    for cmd in [
        "pr-checkout 7",
        "pr-open 7",
        "rerun 42",
        "publish owner/project private description",
        "issue-new",
        "github HEAD",
    ] {
        let plan = review(&app, cmd).unwrap();
        assert!(matches!(&plan.steps[0], Step::Gh(_)));
        assert!(!plan.body.is_empty());
    }
    let plan = review(&app, "account example.invalid/local").unwrap();
    execute(&app, &plan).unwrap();
    assert_eq!(
        git(p, &["config", "desktop.account"]),
        b"example.invalid/local\n"
    );
}
#[test]
fn local_completion_uses_history_and_preserves_existing_drafts() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::app::App;
    git(p, &["commit", "--allow-empty", "-m", "Fix #234 by @local"]);
    let mut app = App::default();
    app.root = p.into();
    for (prefix, expected) in [
        ("Issue #2", "Issue #234"),
        ("Work @lo", "Work @local"),
        ("Change :fi", "Change :fire:"),
    ] {
        app.draft = prefix.into();
        app.complete().unwrap();
        assert_eq!(app.draft, expected);
    }
    app.draft = "Do not overwrite".into();
    assert!(app.complete().is_err());
    assert_eq!(app.draft, "Do not overwrite");
}
#[test]
fn offline_suggestions_group_and_mark_files_without_staging() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::app::{Action, App};
    let mut app = App::default();
    app.root = p.into();
    for dir in ["src", "docs"] {
        fs::create_dir(p.join(dir)).unwrap();
        fs::write(p.join(dir).join("change"), "a").unwrap()
    }
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.suggest("groups").unwrap();
    assert!(app.review.as_ref().unwrap().body.contains("docs"));
    app.suggest("mark-group 1").unwrap();
    assert!(app.marked.contains(Path::new("docs/change")));
    assert_eq!(app.marked.len(), 1);
    assert!(git(p, &["ls-files"]).is_empty());
    git(p, &["add", "src"]);
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.suggest("suggest").unwrap();
    assert!(app.draft.contains("change") && app.composing);
    assert!(app.suggest("suggest").is_err());
}
#[test]
fn settings_limit_keys_and_diagnostics_omit_personal_data() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    assert!(review(&app, "set local core.hooksPath x").is_err());
    assert!(review(&app, "set local desktop.appearance bad").is_err());
    let settings = review(&app, "set local user.name Local User").unwrap();
    execute(&app, &settings).unwrap();
    assert_eq!(git(p, &["config", "user.name"]), b"Local User\n");
    assert!(
        review(&app, "settings")
            .unwrap()
            .body
            .contains("Local User")
    );
    let diag = review(&app, "diagnostics").unwrap();
    assert!(diag.body.contains("git version") && !diag.body.contains("Local User"));
    fs::write(p.join(".gitattributes"), "*.asset filter=lfs\n").unwrap();
    fs::write(p.join("test.asset"), "data").unwrap();
    assert!(review(&app, "lfs").unwrap().body.contains("test.asset"));
}
#[test]
fn twice_confirmation_disarms_on_navigation_and_escape() {
    let d = repo();
    let p = d.path();
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use github_desktop_tui::{
        app::App,
        input::{Workflow, workflow_key},
        workflow::review,
    };
    let mut app = App::default();
    app.root = p.into();
    for (k, v) in [
        ("desktop.confirm", "twice"),
        ("desktop.notify", "true"),
        ("desktop.appearance", "plain"),
        ("desktop.accessible", "true"),
    ] {
        git(p, &["config", k, v]);
    }
    app.preferences();
    assert!(app.plain && app.notify && app.accessible);
    app.review = Some(review(&app, "ignore *.tmp").unwrap());
    let yes = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert!(matches!(workflow_key(&mut app, yes), Workflow::Stay));
    workflow_key(&mut app, KeyEvent::from(KeyCode::Down));
    assert!(matches!(workflow_key(&mut app, yes), Workflow::Stay));
    assert!(matches!(workflow_key(&mut app, yes), Workflow::Confirm));
    workflow_key(&mut app, KeyEvent::from(KeyCode::Esc));
    assert!(!app.armed);
}
#[test]
fn external_actions_show_executable_and_copy_exact_ref() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "init"]);
    git(p, &["config", "desktop.editor", "/bin/true"]);
    fs::write(p.join("-file"), "content").unwrap();
    app.update(github_desktop_tui::app::Action::Refresh(
        inspect(p).unwrap().1,
    ));
    let plan = review(&app, "edit").unwrap();
    assert!(plan.body.contains("/bin/true") && plan.body.contains("-file"));
    let plan = review(&app, "copy sha HEAD").unwrap();
    assert!(
        matches!(&plan.steps[0],Step::Copy(v) if v==git(p,&["rev-parse","HEAD"]).strip_suffix(b"\n").unwrap())
    );
    assert!(review(&app, "login --foo").is_err());
    assert!(review(&app, "copy secret").is_err());
}
#[test]
fn background_fetch_is_opt_in_and_pauses_on_remote_change() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::app::App;
    let mut app = App::default();
    app.root = p.into();
    let other = repo();
    git(
        p,
        &["remote", "add", "origin", other.path().to_str().unwrap()],
    );
    assert!(app.watches.is_empty());
    let plan = github_desktop_tui::workflow::review(&app, "auto-fetch origin").unwrap();
    assert!(app.watches.is_empty());
    app.watch(&plan).unwrap();
    assert_eq!(app.watches.len(), 1);
    git(
        other.path(),
        &["commit", "--allow-empty", "-m", "background"],
    );
    let job = app.next_fetch().unwrap();
    assert!(app.next_fetch().is_none());
    assert!(job.join().unwrap().1.is_ok());
    assert!(git(p, &["rev-parse", "origin/main"]).len() > 30);
    git(p, &["remote", "set-url", "origin", "/nonexistent"]);
    assert!(app.watch(&plan).is_err());
    app.watches[0].due = std::time::Instant::now();
    assert!(app.next_fetch().unwrap().join().unwrap().1.is_err());
    let off = github_desktop_tui::workflow::review(&app, "auto-fetch off").unwrap();
    app.watch(&off).unwrap();
    assert!(app.watches.is_empty());
}
#[test]
fn remote_write_previews_pin_destinations_and_require_typed_lease() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "first"]);
    git(
        p,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/sample.git",
        ],
    );
    git(p, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(p, &["tag", "v1"]);
    let tip = String::from_utf8(git(p, &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_owned();
    for (cmd, last) in [
        ("publish-branch origin", "refs/heads/main:refs/heads/main"),
        ("push-tag origin v1", "refs/tags/v1:refs/tags/v1"),
        ("delete-remote origin main", ":refs/heads/main"),
    ] {
        let plan = review(&app, cmd).unwrap();
        assert!(
            matches!(&plan.steps[0],Step::Git(args,_) if args.last().unwrap()==last&&args.contains(&"--no-follow-tags".into()))
        );
    }
    assert!(review(&app, "push origin other").is_err());
    assert!(review(&app, "lease origin bad").is_err());
    let plan = review(&app, &format!("lease origin {tip}")).unwrap();
    assert!(plan.body.contains(&tip) && plan.body.contains("refs/heads/main"));
    assert!(
        matches!(&plan.steps[0],Step::Git(args,_) if args.contains(&format!("--force-with-lease=refs/heads/main:{tip}").into()))
    );
    git(p, &["config", "remote.origin.mirror", "true"]);
    assert!(review(&app, "push origin").is_err());
}
#[test]
fn commit_review_warns_only_about_staged_oversize_and_configured_restrictions() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::review,
    };
    git(p, &["switch", "-c", "release"]);
    git(p, &["config", "desktop.restrictedBranches", "prod,release"]);
    let file = fs::File::create(p.join("huge")).unwrap();
    file.set_len(50 << 20).unwrap();
    git(p, &["add", "huge"]);
    let mut app = App::default();
    app.root = p.into();
    app.draft = "test".into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "commit").unwrap();
    assert!(
        plan.body.contains("50 MiB")
            && plan.body.contains("restricted")
            && plan.body.contains("release")
    );
    git(p, &["commit", "-m", "large"]);
    fs::write(p.join("tiny"), "small").unwrap();
    git(p, &["add", "tiny"]);
    app.update(Action::Refresh(inspect(p).unwrap().1));
    assert!(!review(&app, "commit").unwrap().body.contains("50 MiB"));
}
#[test]
fn images_compare_exact_index_and_worktree_without_overwriting() {
    use github_desktop_tui::app::{Action, App};
    use image::{Rgb, RgbImage};
    let d = repo();
    let p = d.path();
    let path = p.join("image.png");
    RgbImage::from_pixel(4, 3, Rgb([255, 0, 0]))
        .save(&path)
        .unwrap();
    git(p, &["add", "image.png"]);
    RgbImage::from_pixel(5, 2, Rgb([0, 0, 255]))
        .save(&path)
        .unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let before = fs::read(&path).unwrap();
    app.compare_image().unwrap();
    let body = &app.review.as_ref().unwrap().body;
    assert!(body.contains("4×3") && body.contains("5×2"));
    assert_eq!(
        app.images[0][0].spans[0].style.fg,
        Some(ratatui::style::Color::Rgb(255, 0, 0))
    );
    assert_eq!(
        app.images[1][0].spans[0].style.fg,
        Some(ratatui::style::Color::Rgb(0, 0, 255))
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}
#[test]
fn submodule_pointer_patch_names_both_git_objects() {
    let d = repo();
    let p = d.path();
    use diff::*;
    let child = repo();
    let c = child.path();
    git(c, &["commit", "--allow-empty", "-m", "old"]);
    let old = String::from_utf8(git(c, &["rev-parse", "HEAD"])).unwrap();
    git(
        p,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            c.to_str().unwrap(),
            "child",
        ],
    );
    git(p, &["commit", "-m", "submodule"]);
    let work = p.join("child");
    git(
        &work,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "next",
        ],
    );
    let new = String::from_utf8(git(&work, &["rev-parse", "HEAD"])).unwrap();
    let status = inspect(p).unwrap().1;
    let raw = patch(p, &status.files[0], Kind::Unstaged, Options::default()).unwrap();
    assert!(
        raw.contains(&format!("-Subproject commit {}", old.trim()))
            && raw.contains(&format!("+Subproject commit {}", new.trim()))
    );
}
#[test]
fn pr_worktree_targets_new_directory_and_local_pr_form_uses_patch() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    git(p, &["commit", "--allow-empty", "-m", "base"]);
    git(p, &["switch", "-c", "work"]);
    fs::write(p.join("demo"), "local").unwrap();
    git(p, &["add", "demo"]);
    git(p, &["commit", "-m", "change"]);
    let create = review(&app, "pr-new main").unwrap();
    assert!(
        create.body.contains("+local")
            && create.body.contains("work")
            && create.body.contains("main")
    );
    let plan = review(&app, "worktree-pr 123 candidate").unwrap();
    assert!(plan.body.contains("pr-123"));
    assert_eq!(plan.steps.len(), 2);
    assert!(
        matches!(&plan.steps[1],Step::GhAt(dir,args) if dir.ends_with("candidate")&&args.contains(&"123".into()))
    );
    assert!(review(&app, "worktree-pr --bad .").is_err());
    assert!(review(&app, "worktree-pr 1 .").is_err());
}
#[test]
fn local_bare_transport_publishes_only_reviewed_refs_and_rejects_stale_leases() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{app::App, workflow::*};
    let mut app = App::default();
    app.root = p.into();
    let bare = tempfile::tempdir().unwrap();
    git(bare.path(), &["init", "--bare", "-b", "main"]);
    git(
        p,
        &["remote", "add", "sandbox", bare.path().to_str().unwrap()],
    );
    git(p, &["config", "protocol.allow", "never"]);
    git(p, &["config", "protocol.file.allow", "always"]);
    git(p, &["commit", "--allow-empty", "-m", "initial"]);
    git(p, &["tag", "keep-local"]);
    let apply = |cmd: &str| {
        let plan = review(&app, cmd).unwrap();
        execute(&app, &plan).unwrap();
    };
    apply("target sandbox");
    assert_eq!(git(p, &["config", "remote.pushDefault"]), b"sandbox\n");
    apply("publish-branch sandbox");
    assert!(inspect(p).unwrap().1.tracking.contains("sandbox/main"));
    assert!(git(bare.path(), &["tag"]).is_empty());
    git(p, &["tag", "release"]);
    apply("push-tag sandbox release");
    assert_eq!(git(bare.path(), &["tag"]), b"release\n");
    git(p, &["commit", "--allow-empty", "-m", "second"]);
    apply("push sandbox");
    let second = String::from_utf8(git(p, &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_string();
    assert_eq!(git(bare.path(), &["log", "-1", "--format=%s"]), b"second\n");
    git(p, &["commit", "--amend", "--allow-empty", "-m", "replace"]);
    let rejected = review(&app, "push sandbox").unwrap();
    let failure = execute(&app, &rejected).unwrap_err();
    assert!(failure.contains("upstream") && !failure.contains(&bare.path().display().to_string()));
    let lease = review(&app, &format!("lease sandbox {second}")).unwrap();
    git(bare.path(), &["update-ref", "refs/heads/main", "HEAD~1"]);
    assert!(execute(&app, &lease).is_err());
    git(bare.path(), &["update-ref", "refs/heads/main", &second]);
    execute(&app, &lease).unwrap();
    assert_eq!(
        git(bare.path(), &["log", "-1", "--format=%s"]),
        b"replace\n"
    );
    git(p, &["switch", "-c", "side"]);
    apply("publish-branch sandbox");
    apply("delete-remote sandbox side");
    assert_eq!(
        git(bare.path(), &["branch", "--format=%(refname:short)"]),
        b"main\n"
    );
    assert_eq!(git(p, &["branch", "--show-current"]), b"side\n");
}
#[test]
fn rejected_secrets_and_literal_no_index_avoid_misleading_success() {
    use std::os::unix::fs::PermissionsExt;
    let d = repo();
    let p = d.path();
    let result = run_git(p, &["config", "--get", "--", "--no-index"], None, 1024);
    assert!(result.is_err());
    let dir = tempfile::tempdir().unwrap();
    let hook = dir.path().join("pre-commit");
    fs::write(
        &hook,
        "#!/bin/sh\necho 'Push cannot contain secrets. PRIVATE_EXAMPLE' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        p,
        &["config", "core.hooksPath", dir.path().to_str().unwrap()],
    );
    let err = run_git(p, &["commit", "--allow-empty", "-m", "empty"], None, 1024).unwrap_err();
    assert!(!err.contains("PRIVATE_EXAMPLE") && err.contains("secret"));
}
#[test]
fn clone_progress_reports_counts_and_failure_recovery_without_raw_output() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::setup::clone_repo;
    git(p, &["commit", "--allow-empty", "-m", "base"]);
    let out = tempfile::tempdir().unwrap();
    let failed = clone_repo(
        out.path().join("missing").to_str().unwrap(),
        &out.path().join("bad"),
        || false,
    )
    .unwrap_err();
    assert!(failed.contains("Retry") && !failed.contains("missing"));
    let mut polls = 0;
    let cancelled = clone_repo(p.to_str().unwrap(), &out.path().join("stopped"), || {
        polls += 1;
        polls == 2
    })
    .unwrap_err();
    assert!(cancelled.contains("cancelled"));
    let result = Command::new(env!("CARGO_BIN_EXE_github-desktop-tui"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["--clone", &format!("file://{}", p.display())])
        .arg(out.path().join("complete"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&result.stderr).contains("100%"));
    assert!(result.status.success());
    assert_eq!(
        git(&out.path().join("complete"), &["log", "-1", "--format=%s"]),
        b"base\n"
    );
}
#[test]
fn account_switch_and_file_browsing_are_explicit() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    fs::write(p.join("--help"), "a").unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "github-file").unwrap();
    assert!(matches!(&plan.steps[0],Step::Gh(args) if args==&["browse","--","--help"]));
    let switch = review(&app, "switch-account enterprise.invalid/reader").unwrap();
    assert!(switch.body.contains("global") && switch.body.contains("enterprise.invalid"));
    assert!(
        matches!(&switch.steps[0],Step::Gh(args) if args==&["auth","switch","--hostname","enterprise.invalid","--user","reader"])
    );
    assert!(review(&app, "switch-account --bad/user").is_err());
}
#[test]
fn undo_initial_commit_keeps_index_and_never_overwrites_existing_draft() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    fs::write(p.join("a"), "first").unwrap();
    git(p, &["add", "a"]);
    git(p, &["commit", "-m", "initial", "-m", "description"]);
    fs::write(p.join("a"), "second").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.draft = "other".into();
    assert!(review(&app, "undo").is_err());
    app.draft.clear();
    let plan = review(&app, "undo").unwrap();
    assert!(plan.body.contains("refs/heads/main"));
    let recovered = execute(&app, &plan).unwrap();
    assert_eq!(recovered.as_deref(), Some("initial\n\ndescription"));
    let status = inspect(p).unwrap().1;
    assert_eq!(status.branch, Branch::Unborn("main".into()));
    assert_eq!(status.files[0].xy, *b"AM");
    assert_eq!(git(p, &["show", ":a"]), b"first");
    assert_eq!(fs::read(p.join("a")).unwrap(), b"second");
}
#[test]
fn partial_unstage_discard_and_hunks_touch_only_highlighted_region() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let file = p.join("changes");
    let old = (0..30).map(|i| format!("line{i}\n")).collect::<String>();
    fs::write(&file, &old).unwrap();
    git(p, &["add", "changes"]);
    git(p, &["commit", "-m", "many"]);
    let first = old.replace("line1\n", "line1\nextra\n");
    let both = first.replace("line25\n", "changed\n");
    fs::write(&file, &both).unwrap();
    git(p, &["add", "changes"]);
    fs::write(&file, format!("{both}work\n")).unwrap();
    let apply = |cmd: &str, needle: &str| {
        let mut app = App::default();
        app.root = p.into();
        let mut req = app.update(Action::Refresh(inspect(p).unwrap().1)).unwrap();
        if cmd.starts_with("unstage") && req.kind == diff::Kind::Unstaged {
            req = app.update(Action::Toggle).unwrap();
        }
        let raw = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
        app.update(Action::Loaded(req, Ok(raw)));
        app.scroll = app.rows.iter().position(|r| r.text == needle).unwrap();
        let plan = review(&app, cmd).unwrap();
        execute(&app, &plan).unwrap();
    };
    apply("unstage line", "+extra");
    assert_eq!(
        git(p, &["show", ":changes"]),
        both.replace("extra\n", "").as_bytes()
    );
    apply("discard line", "+work");
    assert_eq!(fs::read(&file).unwrap(), both.as_bytes());
    apply("unstage hunk", "+changed");
    assert_eq!(git(p, &["show", ":changes"]), old.as_bytes());
    apply("stage hunk", "+changed");
    assert_eq!(
        git(p, &["show", ":changes"]),
        both.replace("extra\n", "").as_bytes()
    );
    apply("discard hunk", "+extra");
    assert_eq!(
        fs::read(&file).unwrap(),
        both.replace("extra\n", "").as_bytes()
    );
}
#[test]
fn discard_untracked_does_not_expand_pathspecs_or_remove_staged_data() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    for name in ["-a*", "-another", ":(glob)*", "stage"] {
        fs::write(p.join(name), name).unwrap();
    }
    git(p, &["add", "stage"]);
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.marked.extend(["-a*".into(), ":(glob)*".into()]);
    let plan = review(&app, "discard").unwrap();
    execute(&app, &plan).unwrap();
    assert!(p.join("-another").exists());
    assert!(!p.join("-a*").exists() && !p.join(":(glob)*").exists());
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "discard all").unwrap();
    execute(&app, &plan).unwrap();
    assert!(!p.join("-another").exists());
    assert_eq!(fs::read(p.join("stage")).unwrap(), b"stage");
    assert_eq!(git(p, &["show", ":stage"]), b"stage");
}
#[test]
fn stage_one_line_of_an_untracked_text_file() {
    let d = repo();
    let p = d.path();
    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    fs::write(p.join("new file"), "one\ntwo\nthree\n").unwrap();
    let mut app = App::default();
    app.root = p.into();
    let req = app.update(Action::Refresh(inspect(p).unwrap().1)).unwrap();
    let raw = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
    app.update(Action::Loaded(req, Ok(raw)));
    app.scroll = app.rows.iter().position(|r| r.text == "+two").unwrap();
    execute(&app, &review(&app, "stage line").unwrap()).unwrap();
    assert_eq!(git(p, &["show", ":new file"]), b"two\n");
    assert_eq!(fs::read(p.join("new file")).unwrap(), b"one\ntwo\nthree\n");
}
#[test]
fn previews_checked_worktree_files_without_staging_or_leaking_blobs() {
    let d = repo();
    let p = d.path();

    use std::collections::BTreeSet;
    fs::write(p.join("tracked"), "initial\n").unwrap();
    git(p, &["add", "tracked"]);
    git(p, &["commit", "-m", "start"]);
    for name in ["tracked", "excluded"] {
        fs::write(p.join(name), "index version\n").unwrap();
    }
    git(p, &["add", "-A"]);
    fs::write(p.join("tracked"), "worktree version\n").unwrap();
    fs::write(p.join("-*\n"), "new text\n").unwrap();
    let before = fs::read(p.join(".git/index")).unwrap();
    let objects = git(p, &["count-objects", "-v"]);
    let status = inspect(p).unwrap().1;
    let mut marked = BTreeSet::new();
    assert!(selection::prepare(p, &status, &marked, true).is_err());
    marked.extend(["tracked".into(), "-*\n".into()]);
    let preview = selection::prepare(p, &status, &marked, true).unwrap();
    let patch = String::from_utf8_lossy(&preview.diff);
    assert!(
        patch.contains("-initial")
            && patch.contains("+worktree version")
            && patch.contains("+new text")
    );
    assert!(!patch.contains("excluded") && !patch.contains("index version"));
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), before);
    assert_eq!(objects, git(p, &["count-objects", "-v"]));
    marked.insert("nonexistent".into());
    assert!(selection::prepare(p, &status, &marked, true).is_err());
}
#[test]
fn checked_commit_keeps_unselected_index_and_rejects_stale_content() {
    let d = repo();
    let p = d.path();

    use std::collections::BTreeSet;
    fs::write(p.join("-*\n"), "first").unwrap();
    fs::write(p.join("later"), "staged").unwrap();
    git(p, &["add", "later"]);
    fs::write(p.join("later"), "unstaged").unwrap();
    let status = inspect(p).unwrap().1;
    let checked = BTreeSet::from(["-*\n".into()]);
    let preview = selection::prepare(p, &status, &checked, true).unwrap();
    let commit = || selection::commit(p, &status, &checked, &preview.entries, b"initial");
    fs::write(p.join("-*\n"), "changed").unwrap();
    assert!(commit().is_err());
    assert_eq!(git(p, &["ls-files", "-z"]), b"later\0");
    fs::write(p.join("-*\n"), "first").unwrap();
    commit().unwrap();
    assert_eq!(
        git(p, &["ls-tree", "-r", "-z", "--name-only", "HEAD"]),
        b"-*\n\0"
    );
    assert_eq!(git(p, &["show", ":later"]), b"staged");
    assert_eq!(fs::read(p.join("later")).unwrap(), b"unstaged");
    git(p, &["mv", "--", "-*\n", "renamed"]);
    fs::write(p.join("renamed"), "edited after staging").unwrap();
    let checked = BTreeSet::from(["renamed".into()]);
    let status = inspect(p).unwrap().1;
    let preview = selection::prepare(p, &status, &checked, true).unwrap();
    selection::commit(p, &status, &checked, &preview.entries, b"rename").unwrap();
    assert_eq!(git(p, &["show", "HEAD:renamed"]), b"edited after staging");
    assert_eq!(
        git(p, &["ls-tree", "-r", "-z", "--name-only", "HEAD"]),
        b"renamed\0"
    );
    assert_eq!(
        git(p, &["diff", "--cached", "--name-only", "-z"]),
        b"later\0"
    );
}
#[test]
fn partial_review_matches_only_picked_lines_and_rejects_stale_or_empty_picks() {
    use github_desktop_tui::{
        app::{Action, App},
        workflow::review,
    };
    let d = repo();
    let p = d.path();
    let file = p.join("notes");
    fs::write(&file, "one\ntwo\n").unwrap();
    git(p, &["add", "notes"]);
    git(p, &["commit", "-m", "base"]);
    fs::write(&file, "one\nTWO\nlater\n").unwrap();
    fs::write(p.join("other"), "whole\n").unwrap();
    let mut app = App::default();
    app.root = p.into();
    let req = app.update(Action::Refresh(inspect(p).unwrap().1)).unwrap();
    let patch = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
    let rows = patch
        .lines()
        .enumerate()
        .filter_map(|(i, l)| matches!(l, "-two" | "+TWO").then_some(i))
        .collect();
    app.checked = true;
    app.draft = "some lines".into();
    app.marked.extend(["notes".into(), "other".into()]);
    app.partial.insert(
        "notes".into(),
        selection::SelectedLines {
            kind: req.kind,
            patch,
            rows,
        },
    );
    let index = fs::read(p.join(".git/index")).unwrap();
    let objects = git(p, &["count-objects", "-v"]);
    let plan = review(&app, "commit").unwrap();
    assert!(
        plan.body.contains("+TWO") && plan.body.contains("-two") && plan.body.contains("+whole")
    );
    assert!(!plan.body.contains("+later") && !plan.body.contains("all working edits"));
    let ai = review(&app, "ai copilot").unwrap();
    assert!(ai.body.contains("+TWO") && ai.body.contains("+whole"));
    assert!(!ai.body.contains("+later") && !ai.body.contains("full working edits"));
    for command in ["stage", "discard"] {
        assert!(
            review(&app, command).is_err(),
            "{command} would include unchecked lines"
        );
    }
    assert_eq!(index, fs::read(p.join(".git/index")).unwrap());
    assert_eq!(objects, git(p, &["count-objects", "-v"]));
    fs::write(&file, "one\nDIFFERENT\nlater\n").unwrap();
    assert!(review(&app, "commit").is_err());
    assert!(github_desktop_tui::workflow::execute(&app, &plan).is_err());
    assert_eq!(index, fs::read(p.join(".git/index")).unwrap());
    fs::write(&file, "one\nTWO\nlater\n").unwrap();
    let rows = std::mem::take(&mut app.partial.get_mut(Path::new("notes")).unwrap().rows);
    assert!(review(&app, "commit").is_err());
    app.partial.get_mut(Path::new("notes")).unwrap().rows = rows;
    github_desktop_tui::workflow::execute(&app, &plan).unwrap();
    assert_eq!(git(p, &["show", "HEAD:notes"]), b"one\nTWO\n");
    assert_eq!(git(p, &["show", ":notes"]), b"one\nTWO\n");
    assert_eq!(git(p, &["show", "HEAD:other"]), b"whole\n");
    assert_eq!(fs::read(&file).unwrap(), b"one\nTWO\nlater\n");
}

#[test]
fn partial_commit_targets_the_right_repeated_lines_after_skipping_an_insertion() {
    use crossterm::event::KeyCode::Char;
    use github_desktop_tui::{
        app::{Action, App},
        input::workflow_key,
        workflow::{execute, review},
    };
    let d = repo();
    let p = d.path();
    let row = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
    let base = row.repeat(6);
    fs::write(p.join("repeat"), &base).unwrap();
    git(p, &["add", "repeat"]);
    git(p, &["commit", "-m", "start"]);
    let wanted = format!(
        "{}{}{}",
        row.repeat(2),
        row.replace("e\n", "change\n"),
        row.repeat(3)
    );
    let working = format!("{}{}", "extra\n".repeat(10), wanted);
    fs::write(p.join("repeat"), &working).unwrap();
    let mut app = App::default();
    let req = app.open_repository(p).unwrap().unwrap();
    let patch = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
    app.update(Action::Loaded(req, Ok(patch)));
    app.scroll = app.rows.iter().position(|r| r.text == "+change").unwrap();
    workflow_key(&mut app, Char('X').into());
    app.draft = "edit only the third copy".into();
    let plan = review(&app, "commit").unwrap();
    execute(&app, &plan).unwrap();
    assert_eq!(
        String::from_utf8(git(p, &["show", "HEAD:repeat"])).unwrap(),
        wanted
    );
    assert_eq!(fs::read_to_string(p.join("repeat")).unwrap(), working);
}

#[test]
fn partial_commit_leaves_the_rest_of_the_same_staged_file_and_other_paths_in_the_index() {
    use github_desktop_tui::{
        app::App,
        workflow::{execute, review},
    };
    let d = repo();
    let p = d.path();
    fs::write(p.join("data"), "one\ntwo\n").unwrap();
    git(p, &["add", "data"]);
    git(p, &["commit", "-m", "base"]);
    fs::write(p.join("data"), "one\ntwo\nthree\nfour\n").unwrap();
    fs::write(p.join("untouched"), "other\n").unwrap();
    git(p, &["add", "--all"]);
    fs::write(p.join("data"), "one\ntwo\nthree\nfour\nfive\n").unwrap();
    let mut app = App::default();
    let file = app.open_repository(p).unwrap().unwrap().file;
    app.draft = "third".into();
    app.marked.insert(file.path.clone());
    app.checked = true;
    let kind = diff::Kind::Staged;
    let patch = diff::patch(p, &file, kind, Default::default()).unwrap();
    let row = patch.lines().position(|l| l == "+three").unwrap();
    app.partial.insert(
        file.path,
        selection::SelectedLines {
            kind,
            patch,
            rows: [row].into(),
        },
    );
    let plan = review(&app, "commit").unwrap();
    assert!(
        plan.body.contains("+three")
            && !plan.body.contains("+four")
            && !plan.body.contains("+five")
    );
    assert!(review(&app, "unstage").is_err());
    let index = fs::read(p.join(".git/index")).unwrap();
    execute(&app, &plan).unwrap();
    assert_eq!(git(p, &["show", "HEAD:data"]), b"one\ntwo\nthree\n");
    assert_eq!(index, fs::read(p.join(".git/index")).unwrap());
    assert_eq!(git(p, &["show", ":data"]), b"one\ntwo\nthree\nfour\n");
    assert_eq!(
        git(p, &["diff", "--cached", "--name-only"]),
        b"data\nuntouched\n"
    );
    assert_eq!(
        fs::read(p.join("data")).unwrap(),
        b"one\ntwo\nthree\nfour\nfive\n"
    );
}
#[test]
fn review_commits_only_checked_files_and_detects_changed_worktree() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    fs::write(p.join("later"), "index contents").unwrap();
    git(p, &["add", "later"]);
    fs::write(p.join("now"), "first").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.draft = "selected files".into();
    app.checked = true;
    assert!(review(&app, "commit").is_err());
    app.marked.insert("now".into());
    app.update(Action::Filter("later".into()));
    assert!(review(&app, "amend").is_err());
    let plan = review(&app, "commit").unwrap();
    assert!(
        plan.body.contains("1 checked")
            && plan.body.contains("hidden")
            && plan.body.contains("+first")
            && !plan.body.contains("index contents")
    );
    fs::write(p.join("now"), "other").unwrap();
    assert!(execute(&app, &plan).is_err());
    assert_eq!(git(p, &["ls-files", "-z"]), b"later\0");
    execute(&app, &review(&app, "commit").unwrap()).unwrap();
    assert_eq!(git(p, &["show", "HEAD:now"]), b"other");
    assert_eq!(
        git(p, &["diff", "--cached", "--name-only", "-z"]),
        b"later\0"
    );
}
#[test]
fn opening_raw_directory_paths_preserves_per_repository_drafts() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::app::App;
    use std::os::unix::ffi::OsStrExt;
    let raw = p.join(std::ffi::OsStr::from_bytes(b"other \xff"));
    fs::create_dir(&raw).unwrap();
    git(&raw, &["init", "-q", "-b", "topic"]);
    let mut app = App::default();
    app.open_repository(p).unwrap();
    app.draft = "first".into();
    app.checked = true;
    app.open_repository(&raw).unwrap();
    assert_eq!(app.root, raw);
    assert!(app.draft.is_empty() && !app.checked);
    app.draft = "second".into();
    assert!(app.open_repository(&raw.join("missing")).is_err());
    assert_eq!(app.draft, "second");
    app.workspace("open 2").unwrap();
    assert_eq!(app.draft, "first");
    assert_eq!(app.recent.len(), 2);
    app.open_repository(&raw).unwrap();
    assert_eq!(app.draft, "second");
}

#[test]
fn a_saved_worktree_cannot_reopen_as_its_parent_or_a_symlink_target() {
    use github_desktop_tui::app::{App, read_recent};
    let parent = repo();
    let child = parent.path().join("nested");
    fs::create_dir(&child).unwrap();
    git(&child, &["init", "-q", "-b", "topic"]);
    let history = tempfile::tempdir().unwrap();
    let file = history.path().join("repositories");
    let mut app = App::default();
    app.open_repository(&child).unwrap();
    app.save_recent(&file).unwrap();

    let moved = parent.path().join("moved");
    fs::rename(&child, &moved).unwrap();
    fs::create_dir(&child).unwrap();
    let mut next = App::default();
    next.recent = read_recent(&file).unwrap();
    let saved = next.recent[0].path.clone();
    assert!(next.open_repository(&saved).is_err());
    assert!(next.status.is_none() && next.root.as_os_str().is_empty());
    assert_eq!(next.recent[0].path, saved);

    let subdir = parent.path().join("ordinary");
    fs::rename(&child, &subdir).unwrap();
    std::os::unix::fs::symlink(&moved, &child).unwrap();
    assert!(next.open_repository(&saved).is_err());
    assert!(next.status.is_none());
    next.open_repository(&subdir).unwrap();
    assert_eq!(next.root, parent.path().canonicalize().unwrap());
}

#[test]
fn checked_previews_keep_temporary_blobs_private() {
    let d = repo();
    let p = d.path();

    use std::os::unix::fs::PermissionsExt;
    fs::write(p.join("new"), "synthetic").unwrap();
    let status = inspect(p).unwrap().1;
    let selected = selection::prepare(p, &status, &["new".into()].into(), true).unwrap();
    assert_eq!(
        selected
            .directory
            .path()
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o077,
        0
    );
}
#[test]
fn ai_review_discloses_only_the_selected_patch_and_never_commits() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    let mut app = App::default();
    app.root = p.into();
    app.draft = "saved draft".into();
    fs::write(p.join("first"), "queued data\n").unwrap();
    git(p, &["add", "first"]);
    fs::write(p.join("first"), "working copy\n").unwrap();
    fs::write(p.join("second"), "selected data\n").unwrap();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let snapshot = fs::read(p.join(".git/index")).unwrap();
    let staged = review(&app, "ai copilot").unwrap();
    assert!(staged.body.contains("GitHub Copilot") && staged.body.contains("queued data"));
    assert!(!staged.body.contains("working copy") && !staged.body.contains("selected data"));
    assert!(execute(&app, &staged).is_err());
    app.checked = true;
    assert!(review(&app, "ai copilot").is_err());
    app.marked.insert("second".into());
    let local = review(&app, "ai ollama tiny:4b").unwrap();
    assert!(
        local.body.contains("127.0.0.1")
            && local.body.contains("tiny:4b")
            && local.body.contains("+selected data")
    );
    assert!(!local.body.contains("queued data") && !local.body.contains("working copy"));
    assert_eq!(app.draft, "saved draft");
    assert_eq!(snapshot, fs::read(p.join(".git/index")).unwrap());
    assert!(review(&app, "ai ollama --unsafe").is_err());
    fs::write(p.join("second"), "a".repeat(20 << 10)).unwrap();
    assert!(review(&app, "ai copilot").is_err());
    fs::write(p.join("second"), [0, 1, 2]).unwrap();
    assert!(review(&app, "ai copilot").is_err());
}
#[test]
fn ai_worker_refuses_edits_after_the_send_review() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        ai,
        app::{Action, App},
        workflow::review,
    };
    fs::write(p.join("new"), "draft input\n").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.checked = true;
    app.marked.insert("new".into());
    app.draft = "unfinished".into();
    let plan = review(&app, "ai ollama synthetic").unwrap();
    fs::write(p.join("new"), "different text\n").unwrap();
    assert!(ai::start(&app, plan).is_err());
    assert!(ai::start(&app, review(&app, "commit").unwrap()).is_err());
    assert_eq!(app.draft, "unfinished");
    assert!(!p.join(".git/index").exists());
}
#[test]
fn finished_ai_results_preserve_cancelled_or_stale_drafts_and_never_write_git() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        ai::Generation,
        app::{Action, App},
        workflow::review,
    };
    fs::write(p.join("new"), "draft input\n").unwrap();
    git(p, &["add", "new"]);
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.draft = "unfinished".into();
    let plan = review(&app, "ai ollama synthetic").unwrap();
    let result = |app: &mut App, cancel: bool| {
        app.generating = Some(Generation {
            reviewed: plan.clone(),
            cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(cancel)),
            worker: std::thread::spawn(|| Ok("Fix cart".into())),
        });
        while !app.generating.as_ref().unwrap().worker.is_finished() {
            std::thread::yield_now();
        }
        assert!(app.finish_generation());
        assert!(!app.finish_generation());
    };
    result(&mut app, true);
    assert_eq!(app.draft, "unfinished");
    result(&mut app, false);
    assert_eq!(app.draft, "Fix cart");
    assert_eq!(app.before_ai.as_deref(), Some("unfinished"));
    assert!(app.composing && inspect(p).unwrap().1.oid.is_none());
    fs::write(p.join("new"), "different\n").unwrap();
    git(p, &["add", "new"]);
    app.draft = "new draft".into();
    result(&mut app, false);
    assert_eq!(app.draft, "new draft");
    assert!(app.notice.contains("changed"));
}
#[test]
fn repository_switch_restores_checks_only_for_the_same_head() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::app::App;
    let other = repo();
    let mut app = App::default();
    fs::write(p.join("work"), "new\nlater\n").unwrap();
    let req = app.open_repository(p).unwrap().unwrap();
    let patch = diff::patch(p, &req.file, req.kind, req.opts).unwrap();
    let row = patch.lines().position(|l| l == "+new").unwrap();
    app.checked = true;
    app.marked.insert("work".into());
    app.partial.insert(
        "work".into(),
        selection::SelectedLines {
            kind: req.kind,
            patch,
            rows: [row].into(),
        },
    );
    app.draft = "AI draft".into();
    app.before_ai = Some("prior".into());
    app.open_repository(other.path()).unwrap();
    assert!(app.marked.is_empty() && !app.checked && app.before_ai.is_none());
    app.open_repository(p).unwrap();
    assert!(app.checked && app.marked.contains(Path::new("work")));
    let plan = github_desktop_tui::workflow::review(&app, "commit").unwrap();
    assert!(plan.body.contains("+new") && !plan.body.contains("+later"));
    assert_eq!(app.before_ai.as_deref(), Some("prior"));
    app.open_repository(other.path()).unwrap();
    git(p, &["commit", "--allow-empty", "-m", "moved"]);
    app.open_repository(p).unwrap();
    assert!(app.checked && app.marked.is_empty() && app.draft == "AI draft");
    assert!(app.partial.is_empty());
}
#[test]
fn empty_checkbox_selection_never_falls_back_to_highlight_for_writes() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::review,
    };
    fs::write(p.join("sample"), "one").unwrap();
    git(p, &["add", "sample"]);
    fs::write(p.join("sample"), "two").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.checked = true;
    for name in ["stage", "unstage", "discard"] {
        assert!(review(&app, name).is_err(), "{name}");
    }
    assert!(review(&app, "stage all").is_ok());
    app.checked = false;
    assert!(review(&app, "stage").is_ok());
}
#[test]
fn clone_worker_reports_progress_without_writing_over_existing_destinations() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::setup::{CloneSource, clone_with_progress};
    git(p, &["commit", "--allow-empty", "-m", "base"]);
    let base = tempfile::tempdir().unwrap();
    let dest = base.path().join("copy");
    let (tx, rx) = std::sync::mpsc::channel();
    clone_with_progress(
        CloneSource::Cli(p.to_str().unwrap()),
        &dest,
        || false,
        move |percent| {
            tx.send(percent).unwrap();
        },
    )
    .unwrap();
    assert_eq!(rx.iter().last(), Some(100));
    assert!(inspect(&dest).is_ok());
    assert!(
        clone_with_progress(
            CloneSource::Cli(p.to_str().unwrap()),
            &dest,
            || false,
            |_| {}
        )
        .is_err()
    );
}
#[test]
fn mixed_checks_cannot_erase_staged_data_when_a_working_file_matches_head() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::review,
    };
    fs::write(p.join("tracked"), "original\n").unwrap();
    git(p, &["add", "tracked"]);
    git(p, &["commit", "-m", "initial"]);
    fs::write(p.join("tracked"), "queued\n").unwrap();
    git(p, &["add", "tracked"]);
    fs::write(p.join("tracked"), "original\n").unwrap();
    fs::write(p.join("new"), "unrelated\n").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.draft = "work".into();
    app.checked = true;
    app.marked.extend(["tracked".into(), "new".into()]);
    app.update(Action::Refresh(inspect(p).unwrap().1));
    assert!(review(&app, "commit").is_err());
    assert!(review(&app, "ai copilot").is_err());
    assert_eq!(git(p, &["show", ":tracked"]), b"queued\n");
}
#[test]
fn checked_partial_files_warn_about_replacing_staged_content_and_survive_hook_failure() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::*,
    };
    use std::os::unix::fs::PermissionsExt;
    fs::write(p.join("one"), "queued\n").unwrap();
    git(p, &["add", "one"]);
    fs::write(p.join("one"), "working\n").unwrap();
    let hooks = p.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    git(p, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755)).unwrap();
    let before = fs::read(p.join(".git/index")).unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.draft = "title".into();
    app.checked = true;
    app.marked.insert("one".into());
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "commit").unwrap();
    assert!(plan.body.contains("replaces the staged version") && plan.body.contains("+working"));
    assert!(!plan.body.contains("1 checked files"));
    assert!(execute(&app, &plan).is_err());
    assert_eq!(app.draft, "title");
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), before);
    assert!(inspect(p).unwrap().1.oid.is_none());
}
#[test]
fn ai_review_warns_before_sending_hidden_or_partially_staged_paths() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::review,
    };
    fs::write(p.join("chosen"), "queued\n").unwrap();
    git(p, &["add", "chosen"]);
    fs::write(p.join("chosen"), "private working edits\n").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.update(Action::Filter("other".into()));
    let staged = review(&app, "ai copilot").unwrap();
    assert!(staged.body.contains("hidden") && !staged.body.contains("private working edits"));
    app.checked = true;
    app.marked.insert("chosen".into());
    let selected = review(&app, "ai copilot").unwrap();
    assert!(
        selected.body.contains("hidden")
            && selected.body.contains("working edits")
            && !selected.body.contains("1 checked files")
    );
}
#[test]
fn offline_suggestion_respects_checked_paths_instead_of_other_staged_names() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::app::{Action, App};
    fs::write(p.join("staged"), "first").unwrap();
    git(p, &["add", "staged"]);
    fs::write(p.join("receipt.txt"), "next").unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.checked = true;
    assert!(app.suggest("suggest").is_err());
    app.marked.insert("receipt.txt".into());
    app.suggest("suggest").unwrap();
    assert_eq!(app.draft, "Add receipt.txt");
    assert!(app.composing);
}
#[test]
fn repository_account_pins_accept_managed_logins_and_validate_hosts_consistently() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::App,
        workflow::{execute, review},
    };
    let mut app = App::default();
    app.root = p.into();
    let change = review(&app, "account enterprise.invalid/reader_team").unwrap();
    execute(&app, &change).unwrap();
    assert_eq!(
        git(p, &["config", "--local", "desktop.account"]),
        b"enterprise.invalid/reader_team\n"
    );
    assert!(review(&app, "account invalid..host/reader").is_err());
    assert!(review(&app, "account enterprise.invalid/user/more").is_err());
}
#[test]
fn enter_on_filtered_recent_repository_opens_the_saved_raw_path() {
    let d = repo();
    let p = d.path();

    use crossterm::event::{KeyCode, KeyEvent};
    use github_desktop_tui::{
        app::App,
        input::{Workflow, workflow_key},
    };
    let other = repo();
    let mut app = App::default();
    app.open_repository(p).unwrap();
    app.workspace("alias client").unwrap();
    app.open_repository(other.path()).unwrap();
    app.workspace("repos client").unwrap();
    let open = workflow_key(&mut app, KeyEvent::from(KeyCode::Enter));
    assert!(matches!(open,Workflow::Open(ref path) if path==p));
    assert!(app.review.is_none());
}
#[test]
fn checked_commit_does_not_reset_an_index_after_a_hook_switches_refs() {
    let d = repo();
    let p = d.path();

    use github_desktop_tui::{
        app::{Action, App},
        workflow::{execute, review},
    };
    use std::os::unix::fs::PermissionsExt;
    fs::write(p.join("one"), "start\n").unwrap();
    git(p, &["add", "one"]);
    git(p, &["commit", "-m", "start"]);
    git(p, &["branch", "other"]);
    fs::write(p.join("one"), "stage\n").unwrap();
    git(p, &["add", "one"]);
    fs::write(p.join("one"), "work\n").unwrap();
    let hooks = p.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    git(p, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    fs::write(
        hooks.join("post-commit"),
        "#!/bin/sh\ngit symbolic-ref HEAD refs/heads/other\n",
    )
    .unwrap();
    fs::set_permissions(hooks.join("post-commit"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut app = App::default();
    app.root = p.into();
    app.checked = true;
    app.marked.insert("one".into());
    app.draft = "checked".into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    let plan = review(&app, "commit").unwrap();
    assert!(execute(&app, &plan).unwrap_err().contains("Commit created"));
    assert_eq!(git(p, &["show", "main:one"]), b"work\n");
    assert_eq!(git(p, &["show", ":one"]), b"stage\n");
}

#[test]
fn model_preferences_keep_one_user_path_across_repository_switches() {
    use github_desktop_tui::app::App;
    let prefs = tempfile::tempdir().unwrap();
    let path = prefs.path().join("models.json");
    let mut app = App::default();
    app.models_file = path.clone();
    for tree in [repo(), repo()] {
        fs::write(tree.path().join("models.json"), "untrusted").unwrap();
        git(tree.path(), &["config", "desktop.models", "models.json"]);
        app.open_repository(tree.path()).unwrap();
        assert_eq!(app.models_file, path);
        assert!(!path.exists());
    }
}

#[test]
fn saved_model_reviews_pin_the_destination_key_variable_and_selected_patch() {
    use github_desktop_tui::{
        ai::{self, Provider},
        app::{Action, App},
        workflow::{Step, review},
    };
    let prefs = tempfile::tempdir().unwrap();
    let d = repo();
    let p = d.path();
    fs::write(p.join("a"), "other staged text\n").unwrap();
    git(p, &["add", "a"]);
    fs::write(p.join("b"), "selected working text\n").unwrap();
    let mut app = App::default();
    app.models_file = prefs.path().join("models.json");
    app.root = p.into();
    app.update(Action::Refresh(inspect(p).unwrap().1));
    app.checked = true;
    app.marked.insert("b".into());
    app.draft = "existing message".into();
    for command in [
        "ai saved 1",
        "ai saved 0",
        "ai saved -1",
        "ai saved 1 extra",
    ] {
        assert!(review(&app, command).is_err());
    }
    let config = r#"{"saved":[{"id":"org/reviewer","endpoint":"https://models.invalid/api/v1","key_env":"GDT_SAMPLE_KEY"},{"id":"tiny:4b"}]}"#;
    fs::write(&app.models_file, config).unwrap();
    let original = fs::read(p.join(".git/index")).unwrap();
    let request = review(&app, "ai saved 1").unwrap();
    for text in [
        "org/reviewer",
        "https://models.invalid/api/v1/chat/completions",
        "GDT_SAMPLE_KEY",
        "+selected working text",
    ] {
        assert!(request.body.contains(text));
    }
    assert!(
        !request.body.contains("other staged text") && !request.body.contains("existing message")
    );
    assert!(matches!(
        request.steps.as_slice(),
        [Step::Generate {
            provider: Provider::Chat(_),
            ..
        }]
    ));
    let local = review(&app, "ai saved 2").unwrap();
    assert!(local.body.contains("127.0.0.1:11434") && local.body.contains("tiny:4b"));
    assert!(matches!(
        local.steps.as_slice(),
        [Step::Generate {
            provider: Provider::Ollama(_),
            ..
        }]
    ));
    for changed in [
        config.replace("models.invalid", "other.invalid"),
        config.replace("GDT_SAMPLE_KEY", "OTHER_KEY"),
        config.replace("org/reviewer", "org/other"),
        "{}".into(),
    ] {
        fs::write(&app.models_file, changed).unwrap();
        let Err(error) = ai::start(&app, request.clone()) else {
            panic!("A changed model was allowed to send a patch");
        };
        assert!(error.to_lowercase().contains("model"), "{error}");
        assert!(!error.contains("other.invalid") && !error.contains("OTHER_KEY"));
    }
    assert_eq!(app.draft, "existing message");
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), original);
}

#[test]
fn changing_the_saved_model_while_waiting_keeps_the_previous_draft() {
    use github_desktop_tui::{ai::Generation, app::App, workflow::review};
    let d = repo();
    let prefs = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a"), "changed\n").unwrap();
    git(d.path(), &["add", "a"]);
    let mut app = App::default();
    app.models_file = prefs.path().join("models.json");
    app.open_repository(d.path()).unwrap();
    app.draft = "untouched".into();
    app.composing = true;
    fs::write(&app.models_file, r#"{"saved":[{"id":"first"}]}"#).unwrap();
    let request = review(&app, "ai saved 1").unwrap();
    let index = fs::read(d.path().join(".git/index")).unwrap();
    let (reply, result) = std::sync::mpsc::channel();
    app.generating = Some(Generation {
        reviewed: request,
        cancel: Default::default(),
        worker: std::thread::spawn(move || result.recv().unwrap()),
    });
    fs::write(&app.models_file, r#"{"saved":[{"id":"second"}]}"#).unwrap();
    reply.send(Ok("discard this".into())).unwrap();
    while !app.generating.as_ref().unwrap().worker.is_finished() {
        std::thread::yield_now();
    }
    assert!(app.finish_generation());
    assert!(app.composing && app.before_ai.is_none());
    assert_eq!(app.draft, "untouched");
    assert!(
        app.notice.to_lowercase().contains("model"),
        "{}",
        app.notice
    );
    assert_eq!(fs::read(d.path().join(".git/index")).unwrap(), index);
}
