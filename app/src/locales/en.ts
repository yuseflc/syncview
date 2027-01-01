// Inglés, el idioma de base. De aquí sale el tipo que deben cumplir los demás: si a uno le falta un
// texto o le sobra, `pnpm check` falla.

const computer = (owner: string | null) =>
  owner === null ? 'the computer of someone who has left' : `${owner}’s computer`;

export const en = {
  language: 'Language',
  theme: { toLight: 'Switch to light mode', toDark: 'Switch to dark mode' },
  window: { minimize: 'Minimize', maximize: 'Maximize', restore: 'Restore', close: 'Close' },
  cancel: 'Cancel',
  /** Alguien cuyo nombre ya no se conoce. */
  someoneGone: 'someone who has left',

  home: {
    name: 'Your name',
    namePlaceholder: 'What’s your name?',
    create: 'Create room',
    or: 'or',
    invitation: 'Code or link you were sent',
    invitationPlaceholder: 'Code or link',
    join: 'Join',
    waking: 'Waking up the server…',
    wakingDetail: 'Nobody had used it for a while. It can take about a minute.',
    connecting: 'Connecting to the server…',
    installing: (version: string) =>
      `Downloading version ${version}. The app will close and open again…`,
    newVersion: (version: string) => `Version ${version} is available.`,
    update: 'Update',
    server: 'Server:',
    serverAddress: 'Server address',
    change: 'Change',
    save: 'Save',
    log: 'Error log',
  },

  invitation: {
    another: 'You have another invitation',
    switch: 'Switch rooms',
    leaves: (code: string) => `If you join room ${code}, you’ll leave this one.`,
    elsewhere: 'This room is on another server',
    join: 'Join',
    /** Lo que va antes y después de la dirección del servidor. */
    warning: {
      before: 'It’s on',
      after:
        ', which isn’t your usual server. Whoever runs it will see your name, your IP address and what everyone writes. Only join if you trust the person who invited you.',
    },
  },

  room: {
    code: 'Room code',
    copy: 'Copy invite link',
    copied: 'Link copied',
    leave: 'Leave',
    offline: 'Connection lost. The video keeps playing while we reconnect…',
    label: 'Who’s in the room',
    you: 'you',
    host: 'host',
    youHost: 'you, hosting',
    behind: 'behind',
    together: 'in sync',
    ahead: 'ahead',
  },

  waiting: {
    moment: 'One moment…',
    yours: 'Your video is loading. Everyone else is waiting.',
    you: 'you',
    others: (names: string) => `Waiting for ${names}`,
  },

  member: {
    offline: 'Disconnected',
    failed: 'Can’t open the video',
    different: 'Has a different file',
    slow: 'Receiving it too slowly',
    loading: 'Loading',
    noFile: 'Doesn’t have the file',
    closed: 'Player closed',
    checking: (percent: number) => `Checking, ${percent}%`,
    ready: 'Ready',
    present: 'In the room',
  },

  video: {
    label: 'Video',
    opening: 'Opening the video…',
    yours: (site: string | null) => (site === null ? 'Added by you' : `Added by you, from ${site}`),
    addedBy: (owner: string, site: string | null) =>
      site === null ? `Added by ${owner}` : `Added by ${owner}, from ${site}`,
    change: 'Change video',
    choose: 'What are you watching?',
    none: 'No video yet',
    hostChooses: (host: string) => `${host} is hosting and picks the video.`,
    link: 'Video link',
    linkPlaceholder: 'YouTube, Twitch or MP4 link…',
    open: 'Open',
    chooseFile: 'Choose a file',
    offered: (size: string, owner: string | null) =>
      `It’s a ${size} file. Choose your own copy, or watch it from ${computer(owner)} without downloading all of it. You’ll each see the other’s IP address.`,
    missing: (size: string, owner: string) =>
      `It’s a ${size} file. Choose your own copy, or ask ${owner} to share it from the app.`,
    chooseCopy: 'Choose my copy',
    receive: 'Watch theirs',
    noConnection: (owner: string, detail: string) => `Couldn’t connect to ${owner}. ${detail}`,
    closed: 'You closed the player.',
    reopen: 'Open it again',
    failed: 'Couldn’t open the video.',
    updating: 'Updating…',
    updateAndRetry: 'Update yt-dlp and retry',
    retry: 'Try again',
    different: (owner: string | null) =>
      `Your file isn’t the same as ${owner === null ? 'the one in the room' : `${owner}’s`}. If it’s a different version, you may not all be seeing the same thing.`,
    chooseAnother: 'Choose another',
    checking: (percent: number) => `Checking that everyone has the same file: ${percent}%`,
    same: 'Your file is identical.',
  },

  transfer: {
    slow: 'The file is arriving more slowly than the video needs, so it will keep stopping. If you can, get your own copy.',
    receiving: (owner: string | null) => `You’re watching it from ${computer(owner)}.`,
    haveCopy: 'I have my own copy',
    slowFor: (names: string) =>
      `It’s reaching ${names} too slowly: your upload speed isn’t enough for this video.`,
    sending: 'Anyone without the file can watch it from your computer.',
    stop: 'Stop sharing',
    offer:
      'Is anyone missing the file? They can watch it from your computer. You connect directly, so you’ll each see the other’s IP address.',
    starting: 'Getting ready…',
    start: 'Share it',
    failed: (detail: string) => `Couldn’t start sharing. ${detail}`,
  },

  controls: {
    label: 'Playback',
    play: 'Play',
    pause: 'Pause',
    space: 'space',
    position: 'Position',
    arrows: 'Arrow keys: 5 seconds or 1 minute',
    back: 'Back 5 seconds',
    forward: 'Forward 5 seconds',
    ready: 'I’m ready',
  },

  rules: {
    label: 'Room rules',
    control: 'Who can pause and skip',
    everyone: 'Everyone',
    onlyMe: 'Only me',
    wait: 'Stop while someone’s video is loading',
    /** Lo que lee quien no lleva la sala. `host` es `null` si pueden todos. */
    summary: (host: string | null, wait: boolean) =>
      `${host === null ? 'Everyone' : `Only ${host}`} can pause and skip. The room ${wait ? 'stops' : 'doesn’t stop'} while someone’s video is loading.`,
  },

  chat: {
    label: 'Chat',
    empty: 'What you write here also appears over the video.',
    message: 'Message',
    placeholder: 'Message the room',
    send: 'Send',
  },

  ended: {
    unreachable: 'Can’t connect to the server. Check your connection and the server address.',
    tooManyRooms:
      'There are already too many rooms open from your network. Join one of them or try again in a while.',
    tooManyConnections:
      'There are already too many people connected from your network. Try again in a while.',
    notFound: 'That room no longer exists. Rooms close when everyone leaves: ask for a new link.',
    full: 'The room is full. It holds 10 people.',
    busy: 'The server can’t take any more rooms right now. Try again in a while.',
    version: 'Your version of SyncView doesn’t match the server’s. Update the app.',
  },

  problem: {
    name: 'Enter a name of up to 24 characters.',
    server: 'That address isn’t valid. It should look like sync.example.com.',
    insecureServer:
      'That server isn’t encrypted. Outside your own network, the address has to start with https.',
    invitation: 'That isn’t a room code or link. A code looks like K7M2P-9XQ4T.',
    url: 'That isn’t a link. Copy all of it, starting with https.',
    privateUrl: 'That link points to a private network, so nobody else could open it.',
    file: (detail: string) => `Can’t read the file. ${detail}`,
    update: (detail: string) => `Couldn’t update. Check your connection and try again. ${detail}`,
    installation: (detail: string) =>
      `The installation is incomplete. Install SyncView again. ${detail}`,
    noRoom: 'You’re no longer in a room.',
    unknown: (detail: string) => `Something went wrong in the app: ${detail}`,
  },
};

export type Dictionary = typeof en;
