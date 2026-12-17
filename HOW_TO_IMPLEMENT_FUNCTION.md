# How to implement a function

**Make one local Git commit per completed function or method.** Commit as soon
as the checks pass, before starting the next function. Do this automatically
unless the user gives different instructions.

## Local commits and GitHub access

- Use Git for local work, including review, staging, and commits.
- **Keep every commit local until the user explicitly says to push.** Completing
  a function, finishing a milestone, or being asked to commit never authorizes a push.
- Use **GitHub CLI (`gh`) only** for GitHub operations. This includes reading
  GitHub repositories and any explicitly authorized publishing. Never use
  `git push` or a different client as a fallback.
- If `gh` is unavailable, unauthenticated, or cannot perform a requested GitHub
  operation, keep the commits local and report the blocker. Do not create a
  remote commit, branch, or pull request to work around the push rule.

This workflow applies to development in `github-desktop-tui`. It never authorizes
the TUI to commit changes in a repository the user opens.

## 1. Define one function

Run `git status --short --branch`, `git diff`, and `git diff --cached` to identify
existing work. Pick one function and describe its inputs, expected result, and
failure cases. When functions depend on each other, start with the dependency
so each commit can build and pass tests on its own.

## 2. Implement and verify

1. Write a focused test for the expected behavior. Confirm it fails for the
   intended reason, then implement the function and cover relevant edge cases.
2. Include the function's tests, required wiring, and directly related documentation
   in its commit. Give each additional production function its own commit.
3. Run the focused tests and the [Rust checks](TECHSTACK.md#development-checks).
   Fix failures and rerun the checks before committing. If blocked, report the
   failing check and leave the function uncommitted.

## 3. Review and commit immediately

Stage only changes for this function. Use `git add -p -- <path>` for tracked
files with mixed edits. Avoid `git add .`, `git add -A`, and `git commit -a`.

For example, if the index started empty and all edits in `src/git/status.rs`
belong to `parse_status` and its tests, stage and review them with these commands.

```sh
git add -- src/git/status.rs
git diff --cached --check
git diff --cached
```

Once the staged diff contains exactly the intended changes, commit with a short
message describing the behavior.

```sh
git commit -m "feat(git): parse staged and unstaged file status"
```

If unrelated work is already staged, preserve it. When **all edits in the named
files** belong to this function, preview with `git commit --dry-run --only -- <paths>`
and use `git commit --only -m "<message>" -- <paths>`. This includes unstaged
edits in those files. Never use it for files with unrelated edits. If you cannot
isolate the function safely, report the conflict and leave the user's work intact.

## 4. Confirm the commit

If a hook fails, fix the cause and repeat the checks without bypassing the hook.
After a successful commit, run `git show --oneline --stat HEAD` and
`git status --short --branch`. Verify the intended files landed and unrelated
work remains intact.

Record the short hash and subject for the final report. Repeat the workflow
for the next function. Two completed functions should produce two commits,
even when both are part of the same feature.
