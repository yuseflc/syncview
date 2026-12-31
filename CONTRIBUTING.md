# Working on SyncView

When you clone the repository, turn on the hooks that check these rules. Git doesn’t do it by itself:

```powershell
git config core.hooksPath .githooks
```

Don’t skip them with `--no-verify`. How to build and try the app is in the [README](README.md).

## Branches

| Branch | What it is |
| --- | --- |
| `main` | What’s been released. The Render server comes from here |
| `staging` | The next version. Everything goes here first |
| `dev-<user>` | Each person’s work, with their GitHub username |

`staging` and `main` have a **linear history**, with no merge commits. Work goes on top of `staging` with a rebase, never with `git merge` or a plain `git pull`. Nobody rewrites or deletes `staging` or `main`.

## Commits

```text
[Tipo] Asunto en infinitivo

Por qué hacía falta, si el asunto no lo deja claro.
```

- In Spanish, like the comments in the code. The subject is an infinitive (“Añadir…”, “Quitar…”), starts with a capital letter, has no final period and takes up 72 characters at most, type included. The body, if there is one, says why the change was needed.
- A commit is a single logical change. If the subject needs an “and”, it may be two.
- No AI attribution: no `Co-Authored-By` from an assistant and no “Generated with…”. Whoever makes the commit answers for the code.

| Type | For |
| --- | --- |
| `[Feature]` | Something new that people can do |
| `[Fix]` | A bug |
| `[HotFix]` | A serious bug in the released version that can’t wait |
| `[Backend]` | What works behind the scenes: server, sync, network, file transfers |
| `[Design]` | How it looks: interface, player, icons, text |
| `[Refactor]` | Code that changes without changing what it does |
| `[Perf]` | Less memory, processor or traffic |
| `[Docs]` | Documentation |
| `[Test]` | Tests |
| `[Build]` | Dependencies, building, installer and `Dockerfile` |
| `[CI]` | Automatic checks on GitHub |
| `[Chore]` | Upkeep that doesn’t fit any other type |
| `[Revert]` | Undoing a commit. The body says which one and why |
| `[Release]` | A new version number |

If two fit, go by what the commit does and not where it does it: a bug in the server is a `[Fix]`.

## Pushing a change

1. Put your work on top of the latest:

   ```powershell
   git fetch origin
   git rebase origin/staging
   ```

2. Run the checks in the “Code” section of the README. All of them have to pass.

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
