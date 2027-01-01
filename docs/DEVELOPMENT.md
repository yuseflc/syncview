# Building SyncView

For building SyncView, changing it or running your own server. To just use it, [download the installer](../README.md#getting-started). The rules for contributing are in [CONTRIBUTING.md](../CONTRIBUTING.md).

## Trying it on a single computer

You need Rust, Node and pnpm. The external programs go in `tools/`, which isn’t in the repository: `tools/mpv/` (mpv 0.42.0, with its `vulkan-1.dll`) and `tools/yt-dlp/` (`yt-dlp.exe` and `qjs.exe`, from QuickJS-ng).

1. Start the server:

   ```powershell
   cargo run --release -p server
   ```

2. Open the installed app or `target\release\syncview.exe`, create a room and copy the link.

3. Windows only allows one SyncView at a time. To stand in for a second person, build a copy with another identifier, save it under another name and build the normal one again:

   ```powershell
   cd app; pnpm install; pnpm tauri build --no-bundle --config src-tauri/tauri.second.conf.json
   ```

   ```powershell
   Copy-Item ..\target\release\syncview.exe ..\target\release\syncview-b.exe
   ```

## Trying it with someone else

The server only listens on this computer. To make it public for a while, with no domain or account:

```powershell
cloudflared tunnel --url http://127.0.0.1:8080
```

It prints an address like `https://….trycloudflare.com`. Type it into the app, next to “Server”, under “Change”, and create the room: the invitation already carries the address, and the other person only has to confirm it. The address changes every time you open the tunnel.

## Server

| Variable | What it’s for | Default |
| --- | --- | --- |
| `SYNCVIEW_ADDRESS` | Address and port | `127.0.0.1:8080` |
| `SYNCVIEW_DOWNLOAD_URL` | Where the invitation page sends people to download the app (`https`) | none |
| `SYNCVIEW_IP_HEADER` | Header where the proxy in front writes the client’s IP | `CF-Connecting-IP` on Render; none anywhere else |
| `RUST_LOG` | Log detail | `info` |

The invitation page is in Spanish if the browser prefers it to English, and in English otherwise.

There’s also a `Dockerfile`. The server speaks HTTP: outside your home, put it behind something that adds `https`, such as a Cloudflare tunnel. Rooms live in memory and are lost when it restarts.

### Limits per network

So that no single person can take over the server, each IP address can have up to 60 connections open and 20 rooms created at a time. The limits are generous because a home, a dorm or a mobile network shares one address. Another 60 connections are set aside for people returning to their seat after a dropout. The numbers are in `crates/server/src/networks.rs`.

- On IPv6, each /56 block counts as one, which is what a home usually gets, and each /48 gets four times as much.
- The IP comes from the connection. Behind a proxy that’s the proxy’s own, so you have to say which header carries the real one. It must be a header the client can’t write: Cloudflare rejects requests that already carry `CF-Connecting-IP`, but it keeps whatever anyone puts in `X-Forwarded-For`.
- Without a proxy, don’t set `SYNCVIEW_IP_HEADER`: anyone could make up their IP.

## Installer

```powershell
cd app; pnpm tauri build
```

You’ll find it in `target\release\bundle\nsis\`. It’s meant for testing: it uses the server on this computer, unless you set `SYNCVIEW_SERVER` before building, and it doesn’t check for updates. It speaks the language of Windows if that’s English or Spanish, and English otherwise.

## Releasing a version

```powershell
pnpm --dir app release 0.2.0
```

It changes the version number, builds the app with the real server, asks for the password of the signing key and checks with you before publishing it to [this repository’s releases](https://github.com/yuseflc/syncview/releases). Installed apps offer it the next time they’re opened.

The repository has to be public: otherwise the apps can’t download anything, and the script refuses to publish. There can’t be uncommitted changes either. Publishing creates the `chore(release)` commit with the version number and pushes its tag; the commit still has to reach `staging` like any other. If something fails, you can run it again with the same number.

The latest installer is always at `https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe`. That’s the address for `SYNCVIEW_DOWNLOAD_URL`.

yt-dlp updates itself once a day, in the user’s folder.

### The first time

1. Create the key that signs the releases, with a password:

   ```powershell
   pnpm --dir app tauri signer generate -w $HOME\.tauri\syncview.key
   ```

   Keep a copy of `syncview.key` and the password somewhere other than this computer. The private key is never uploaded anywhere, and if it’s lost, installed apps won’t be able to update.

2. Copy the contents of `syncview.key.pub`, the public key, into `pubkey` in `app/src-tauri/tauri.release.conf.json`.

## Changing the design

It’s all ink and paper: only black, white and grays, with a light mode and a dark one. Each person has a face that comes from their name, and its expression says how they’re doing: happy if they’re ready, looking from side to side if their video is loading, asleep if they’ve lost the connection.

The panels are made of glass: they blur what’s behind them. In the player that’s the video itself, which the graphics card blurs only while a panel is showing. With Windows transparency effects turned off, the app’s panels are opaque.

`pnpm --dir app dev` opens the interface in the browser with sample data, with no server or mpv. Each state has its own address, such as `http://localhost:5173/#reproduciendo`; the list is in `app/src/preview.ts`. For Spanish, add `?es` before the hash: `http://localhost:5173/?es#reproduciendo`.

| What | Where |
| --- | --- |
| The app’s colors and shared pieces | `app/src/app.css` |
| Text in the app | `app/src/locales/en.ts` and `es.ts`; `app/src/texts.ts` picks which one fits each state |
| Text over the video | `TEXTS` in `crates/player/interface/syncview.lua`, and `crates/client/src/texts.rs` |
| Text on the invitation page | `crates/server/src/invitation.rs` |
| Faces | `app/src/faces.ts` and, for the player, `crates/player/interface/syncview.lua` |
| Controls, notices and chat over the video | `crates/player/interface/syncview.lua` |
| Glass of the panels over the video | `crates/player/interface/glass.glsl` |
| Logo | `app/icon.svg` |

Every text exists in English and Spanish. If one is missing in the app, `pnpm --dir app check` fails; if it’s missing in the player, `cargo test` does.

The icons in `app/src-tauri/icons` all come from `app/icon.svg` through `pnpm tauri icon`. `icon.ico` holds 16, 20, 24, 32, 40, 48, 64 and 256 px.

## Code

| Folder | Contents |
| --- | --- |
| `crates/protocol` | Messages between client and server, with their limits |
| `crates/sync-core` | Room rules and sync calculations, with no network or clock |
| `crates/server` | Room server |
| `crates/player` | Control of mpv and, in `interface`, what’s drawn over the video |
| `crates/transfer` | Sending files between members with iroh |
| `crates/client` | A whole session, without an interface |
| `app/src-tauri` | The app’s window |
| `app/src` | Interface |

Checks:

```powershell
cargo fmt --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace
```

```powershell
pnpm --dir app check; pnpm --dir app test
```

`cargo run --release -p client --example measure -- --help` measures the sync with two real copies of mpv.

Code comments are in Spanish and commit messages are in English.

## Credits

Several pieces of the interface start from ideas in components published on 21st.dev, written again in Svelte and Lua: the player controls (limeplay and Mohammad Shehadeh), the chat with faces (alain00), the segmented control (Mohammad Shehadeh), the switch (sona-ui and ReUI), the copy button (Chánh Đại), the waiting text (ibelick) and the shimmer while something loads (Wensity). The circle that reveals the new mode comes from Magic UI’s Animated Theme Toggler.
