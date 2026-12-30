# Working on Babawus with Claude

## Start here

Read [projectmgt/Now.md](projectmgt/Now.md) first: it is where the project stands, and the only list of open work and open questions. Read `projectmgt/history/` and `research_and_discussions/` only when a task needs them.

## Where things are written

- **Now.md:** where things stand, the next release's scope, its tasks and the open issues. Current state only.
- **[Roadmap.md](projectmgt/Roadmap.md):** later releases and ideas, highest priority first.
- **[Requirements.md](projectmgt/Requirements.md):** how Babawus behaves. It changes in the same pull request as the behaviour.
- **[design_architecture.md](design_and_architecture/design_architecture.md):** how Babawus is built: its layers, and the rules every change is reviewed against. A change to the design is decided under an issue first, and the document changes in the same pull request.
- **`projectmgt/history/<version>.md`:** the tasks done and issues resolved for that release, moved there from Now.md as soon as they are finished.
- **Numbers:** tasks are `T-n`, issues `I-n`; numbers never change or get reused. The next free one is the highest in `projectmgt/` plus one, on a fresh `origin/main`: `grep -rohE 'T-[0-9]+' projectmgt | sort -t- -k2 -n | tail -1` (likewise `I-`). Numbers up to T-194 and issue 197 are in the old files, at the tag `before-simplification` under `projectmgt/`.
- **To-dos in the code** name their task: `// TODO(T-012): …`.
- **A decision** is written under its issue as "**Decided (date):**" before anything is built.

## Keep it lean

- A task is one line, with what "done" means. Details go in its issue or its pull request.
- Now.md stays under about 150 lines. A finished task or resolved issue leaves it at once, cut to a few lines.
- Ask before adding any new process document, tracking file or script.

## A task, step by step

1. `git fetch`, and branch from `origin/main` as `t-NNN-short-name`.
2. Ask the open design questions one at a time, as "Question n of N", recommended option first.
3. Build the logic in `babawus-core` with unit tests, what touches the system in `babawus-linux`, and the window in `babawus-gtk`. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
   - To find where a Rust symbol is defined, used or implemented, use the LSP tool (rust-analyzer); use grep for text. It first needs some seconds to index the project, and answers "no symbols found" until then.
4. For a change the user can see, try it on the test VMs: `containers/package.sh deb && vms/smoke.py mint-22.3 ubuntu-26.04`, then drive the window (below).
5. Update Requirements.md and the user documents where the change shows, and move the task to `history/<next version>.md`.
6. Ask "Shall I commit, push and open the pull request?" and wait for a yes. Then do all three, and set it to merge by itself once CI passes: `gh pr merge <n> --auto --squash`. The title names each task it finishes, one by one: "Let the eject tests retry while the volume monitor holds a new mount (T-235)", so `git log --grep "T-235\b"` finds it.
7. When it has merged, say so, and wait for the user before carrying on.

## Pull requests and CI

- After the work is done and ready for a PR, run a /code-review on the changes. The /code-review should not only focus on the correctness of the PR particulars but evaluate the changes against the over-all design, including the rules in [design_architecture.md](design_and_architecture/design_architecture.md)
- Before pushing to an existing pull request, check it is still open: `gh pr view <n> --json state`.
- If CI fails, first turn off auto-merge (`gh pr merge <n> --disable-auto`), say what failed, and ask before pushing a fix.
- A branch stacked on one that was squash-merged is carried over with `git rebase --onto origin/main <old base> <branch>`. Ask before a force-push.
- Change a pull request's description with `gh api -X PATCH repos/ziggymax/babawus/pulls/<n> -F body=@<file>`; `gh pr edit` fails here.

## The test VMs

- The guests are `mint-22.3` (Cinnamon, X11, `.deb`) and `ubuntu-26.04` (GNOME, Wayland, `.deb`), driven with `vms/driver.py` (see [TestSetup.md](TestSetup.md)).
- A change the user can see is checked on both. Say which guests were checked.
- Before calling something a bug, rule out the driver: take screenshots a second or more after an action, and move the pointer away before a click.
- Formatting a real stick, or changing one in any other way that can't be undone, needs a fresh yes each time.
- Claude never types a password into a guest. The scripts in `vms/` type the test passwords, and the user runs them or does what needs hands.

## Releases

A release follows "How to make a release" at the top of [ReleaseChecklist.md](projectmgt/ReleaseChecklist.md), the only place that says how; `vms/checklist.py` runs its release test on each test VM. The user reviews the release notes before it is made.
