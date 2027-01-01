# Working on SyncView

When you clone the repository, turn on the hooks that check these rules. Git doesn’t do it by itself:

```powershell
git config core.hooksPath .githooks
```

Don’t skip them with `--no-verify`. How to build and try the app is in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Branches

| Branch | What it is |
| --- | --- |
| `main` | What’s been released. The Render server comes from here |
| `staging` | The next version. Everything goes here first |
| `dev-<user>` | Each person’s work, with their GitHub username |

`staging` and `main` have a **linear history**, with no merge commits. Work goes on top of `staging` with a rebase, never with `git merge` or a plain `git pull`. Nobody rewrites or deletes `staging` or `main`.

## Commits

```text
type(scope): subject in the imperative

Why it was needed, if the subject doesn’t make it clear.
```

They follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). For example: `fix(player): keep the buttons visible in small windows`.

- In English, so that anyone can read them. Commits from before January 2027 are in Spanish, with another format, and stay that way.
- The subject is in the imperative (“add…”, “remove…”), starts with a lowercase letter and has no final period. The whole first line takes up 72 characters at most. The body, if there is one, says why the change was needed.
- A commit is a single logical change. If the subject needs an “and”, it may be two.
- No AI attribution: no `Co-Authored-By` from an assistant and no “Generated with…”. Whoever makes the commit answers for the code.

| Type | For |
| --- | --- |
| `feat` | Something new that people can do or see |
| `fix` | A bug, also in how something looks |
| `perf` | Less memory, processor or traffic |
| `refactor` | Code that changes without changing what it does |
| `style` | Code formatting only. A change in how the app looks is a `feat` or a `fix` |
| `docs` | Documentation |
| `test` | Tests |
| `build` | Dependencies, building, installer and `Dockerfile` |
| `ci` | Automatic checks on GitHub |
| `chore` | Upkeep that doesn’t fit any other type |
| `revert` | Undoing a commit. The body says which one and why |

If two fit, go by what the commit does and not where it does it: a bug in the server is a `fix(server)`.

The scope is optional. Leave it out if the change doesn’t belong to a single one:

| Scope | For |
| --- | --- |
| `app` | The app’s window and interface: `app` |
| `player` | `crates/player` |
| `server` | `crates/server`, with the invitation page |
| `client` | `crates/client` |
| `sync` | `crates/sync-core` |
| `transfer` | `crates/transfer` |
| `protocol` | `crates/protocol` |
| `release` | A new version number: `chore(release): 0.2.0`. The release script writes it |

If a change stops working with earlier versions, put a `!` before the colon, as in `feat(protocol)!: change the join message`, and explain it at the end of the body in a line that starts with `BREAKING CHANGE: `.

## Pushing a change

1. Put your work on top of the latest:

   ```powershell
   git fetch origin
   git rebase origin/staging
   ```

2. Run the checks in the “Code” section of [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#code). All of them have to pass.

3. Push your branch and move `staging` forward:

   ```powershell
   git push --force-with-lease origin dev-<user>
   git push origin dev-<user>:staging
   ```

   If the second one is rejected, someone pushed something first: go back to step 1. Forcing is only fine on your own branch.

## Releasing

When what’s in `staging` is ready, `main` moves up to it, also without a merge:

```powershell
git fetch origin
git push origin origin/staging:refs/heads/main
```

The server doesn’t update by itself: it has to be deployed by hand on Render, and that closes any open rooms.
