<div align="center">

**English** · [Español](README.es.md)

<img src="app/icon.svg" width="96" alt="">

# SyncView

**Watch videos in sync with your friends, each from your own home.**

[**Download for Windows**](https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/room-dark.png">
  <img src="docs/room-light.png" width="800" alt="A room with three people: the video they’re watching, how far ahead or behind each one is, and the chat">
</picture>

</div>

> [!WARNING]
> **SyncView is in beta.** It’s brand new, so expect errors and things that change from one version to the next. If something goes wrong, [tell us about it](#reporting-a-problem): it helps a lot.

Create a room, share the link and put on a video. When someone pauses or skips, it happens on every computer. When someone’s video is loading, the room can wait for them.

- **No accounts.** Just a name, which stays on your computer.
- **Links from YouTube, Twitch and other sites**, or straight to an MP4, MKV or m3u8. Videos with DRM, like Netflix’s, don’t work.
- **Your own files.** Everyone else can use their own copy or watch it from your computer, without downloading all of it.
- **Chat on top of the video.** Voice goes elsewhere, on Discord for example.
- **You decide** whether everyone can pause and skip, or only you.
- **Up to 10 people** per room.
- **In English and Spanish.**

## Getting started

1. Download [`SyncView-setup.exe`](https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe) from [GitHub Releases](https://github.com/yuseflc/syncview/releases/latest) and open it. You need 64-bit Windows 10 or 11.
2. Type your name, press “Create room” and send the link to your friends. They need the app too.
3. Paste a video link or choose a file.

The installer isn’t signed yet, so Windows may warn you that it doesn’t recognize the app. To go ahead, choose “More info” and then “Run anyway”. From then on, the app tells you when there’s a new version.

If nobody has used the server for a while, the first connection can take about a minute to wake it up.

## Reporting a problem

Look through the [list of issues](https://github.com/yuseflc/syncview/issues) in case someone has already reported it. If not, [open a new one](https://github.com/yuseflc/syncview/issues/new) with:

- What you were doing, what you expected and what happened instead.
- Your version of SyncView, which is in Windows Settings, under “Apps”, and whether you have Windows 10 or 11.
- The link of the video, if it only happens with that one.
- What the error log says. “Error log”, at the bottom of the home screen, opens its folder.

You need a GitHub account, and anyone can read what you write. Before pasting the log, remove anything you don’t want to share, such as names, links or folders. Ideas are welcome there too.

## Shortcuts

| Key | Action |
| --- | --- |
| Space | Play or pause |
| ← → | Back or forward 5 s |
| ↓ ↑ | Back or forward 1 min |
| Enter | Write in the chat |

The video window uses mpv’s own: Space pauses, ← → skip 5 s, F toggles full screen and M mutes. With the mouse, the wheel changes the volume and a double click toggles full screen.

## Privacy

Whoever sends a file and whoever receives it connect directly, so each one learns the other’s IP address. If there’s no direct path, the data goes encrypted through iroh’s public servers. The room server never receives any video. It counts how many connections and rooms each IP address has open, only in memory: it doesn’t save the address to disk or write it to the log.

## Contributing

How to build SyncView, run your own server and release a version is in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md), and the rules are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licenses

Copyright © 2026 Yusef Laroussi. SyncView is free software under the [GNU GPL, version 3](LICENSE): you can use it, change it and share it, but if you share a version of your own you also have to publish its code under the same license. It comes with no warranty.

The installer includes mpv, yt-dlp and QuickJS-ng, among others. Their licenses are in `app/src-tauri/licenses`.
