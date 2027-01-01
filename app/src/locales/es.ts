import type { Dictionary } from './en';

const gone = 'alguien que ya no está';

export const es: Dictionary = {
  language: 'Idioma',
  theme: { toLight: 'Cambiar al modo claro', toDark: 'Cambiar al modo oscuro' },
  window: { minimize: 'Minimizar', maximize: 'Maximizar', restore: 'Restaurar', close: 'Cerrar' },
  cancel: 'Cancelar',
  someoneGone: gone,

  home: {
    name: 'Tu nombre',
    namePlaceholder: '¿Cómo te llamas?',
    create: 'Crear sala',
    or: 'o',
    invitation: 'Código o enlace que te han pasado',
    invitationPlaceholder: 'Código o enlace',
    join: 'Entrar',
    waking: 'Despertando el servidor…',
    wakingDetail: 'Hacía rato que nadie lo usaba. Puede tardar alrededor de un minuto.',
    connecting: 'Conectando con el servidor…',
    installing: (version) =>
      `Descargando la versión ${version}. La app se cerrará y volverá a abrirse…`,
    newVersion: (version) => `Hay una versión nueva, la ${version}.`,
    update: 'Actualizar',
    server: 'Servidor:',
    serverAddress: 'Dirección del servidor',
    change: 'Cambiar',
    save: 'Guardar',
    log: 'Registro de errores',
  },

  invitation: {
    another: 'Tienes otra invitación',
    switch: 'Cambiar de sala',
    leaves: (code) => `Si entras en la sala ${code}, sales de esta.`,
    elsewhere: 'Esta sala está en otro servidor',
    join: 'Entrar',
    warning: {
      before: 'Está en',
      after:
        ', que no es tu servidor habitual. Quien lo lleva verá tu nombre, tu dirección IP y lo que escribáis. Entra solo si te fías de quien te ha invitado.',
    },
  },

  room: {
    code: 'Código de la sala',
    copy: 'Copiar enlace para invitar',
    copied: 'Enlace copiado',
    leave: 'Salir',
    offline: 'Sin conexión con el servidor. El vídeo sigue mientras se recupera…',
    label: 'Quién está en la sala',
    you: 'tú',
    host: 'lleva la sala',
    youHost: 'tú, llevas la sala',
    behind: 'detrás',
    together: 'a la vez',
    ahead: 'delante',
  },

  waiting: {
    moment: 'Un momento…',
    yours: 'Tu vídeo está cargando. Los demás esperan.',
    you: 'ti',
    others: (names) => `Esperando a ${names}`,
  },

  member: {
    offline: 'Sin conexión',
    failed: 'No se le abre el vídeo',
    different: 'Tiene un archivo distinto',
    slow: 'Le llega demasiado lento',
    loading: 'Cargando',
    noFile: 'Le falta el archivo',
    closed: 'Tiene el reproductor cerrado',
    checking: (percent) => `Comprobando, ${percent} %`,
    ready: 'Listo',
    present: 'En la sala',
  },

  video: {
    label: 'Vídeo',
    opening: 'Abriendo el vídeo…',
    yours: (site) => (site === null ? 'Lo has puesto tú' : `Lo has puesto tú, de ${site}`),
    addedBy: (owner, site) =>
      site === null ? `Lo ha puesto ${owner}` : `Lo ha puesto ${owner}, de ${site}`,
    change: 'Cambiar vídeo',
    choose: '¿Qué vais a ver?',
    none: 'Todavía no hay vídeo',
    hostChooses: (host) => `Lo elige ${host}, que lleva la sala.`,
    link: 'Enlace del vídeo',
    linkPlaceholder: 'Enlace de YouTube, Twitch, un MP4…',
    open: 'Poner',
    chooseFile: 'Elegir un archivo',
    offered: (size, owner) =>
      `Es un archivo de ${size}. Elige tu copia o míralo desde el equipo de ${owner ?? gone}, sin descargarlo entero. Cada uno sabrá la dirección IP del otro.`,
    missing: (size, owner) =>
      `Es un archivo de ${size}. Elige tu copia o pide a ${owner} que te lo envíe desde su app.`,
    chooseCopy: 'Elegir mi copia',
    receive: 'Verlo desde su equipo',
    noConnection: (owner, detail) => `No se ha podido conectar con ${owner}. ${detail}`,
    closed: 'Has cerrado el reproductor.',
    reopen: 'Volver a abrirlo',
    failed: 'No se ha podido abrir el vídeo.',
    updating: 'Actualizando…',
    updateAndRetry: 'Actualizar yt-dlp y reintentar',
    retry: 'Volver a intentarlo',
    different: (owner) =>
      `Tu archivo no es igual que el de ${owner ?? gone}. Si es otra versión, puede que no veáis lo mismo a la vez.`,
    chooseAnother: 'Elegir otro',
    checking: (percent) => `Comprobando que todos tenéis el mismo archivo: ${percent} %`,
    same: 'Tu archivo es idéntico.',
  },

  transfer: {
    slow: 'El archivo llega más despacio de lo que pide el vídeo, así que habrá parones. Si puedes, consigue tu propia copia.',
    receiving: (owner) => `Lo estás viendo desde el equipo de ${owner ?? gone}.`,
    haveCopy: 'Ya tengo mi copia',
    slowFor: (names) =>
      `A ${names} le llega demasiado despacio: tu subida no da para este vídeo.`,
    sending: 'Quien no tenga el archivo puede verlo desde tu equipo.',
    stop: 'Dejar de enviarlo',
    offer:
      '¿A alguien le falta el archivo? Puede verlo desde tu equipo. Os conectáis directamente, así que cada uno sabrá la dirección IP del otro.',
    starting: 'Preparando…',
    start: 'Enviarlo',
    failed: (detail) => `No se ha podido preparar el envío. ${detail}`,
  },

  controls: {
    label: 'Reproducción',
    play: 'Reproducir',
    pause: 'Pausar',
    space: 'espacio',
    position: 'Posición',
    arrows: 'Flechas: 5 segundos o 1 minuto',
    back: 'Retroceder 5 segundos',
    forward: 'Avanzar 5 segundos',
    ready: 'Estoy listo',
  },

  rules: {
    label: 'Normas de la sala',
    control: 'Pueden pausar y saltar',
    everyone: 'Todos',
    onlyMe: 'Solo yo',
    wait: 'Parar si a alguien se le queda cargando',
    summary: (host, wait) =>
      `${host === null ? 'Todos pueden' : `Solo ${host} puede`} pausar y saltar. La sala ${wait ? 'para' : 'no para'} si a alguien se le queda cargando.`,
  },

  chat: {
    label: 'Chat',
    empty: 'Lo que escribáis aquí también sale encima del vídeo.',
    message: 'Mensaje',
    placeholder: 'Escribe a la sala',
    send: 'Enviar',
  },

  ended: {
    unreachable:
      'No se puede conectar con el servidor. Comprueba tu conexión y la dirección del servidor.',
    tooManyRooms:
      'Desde tu red ya hay demasiadas salas abiertas. Entra en una de ellas o prueba dentro de un rato.',
    tooManyConnections:
      'Desde tu red ya hay demasiada gente conectada. Prueba dentro de un rato.',
    notFound: 'Esa sala ya no existe. Se cierra cuando salen todos: pide un enlace nuevo.',
    full: 'La sala está llena. Caben 10 personas.',
    busy: 'El servidor no admite más salas ahora mismo. Prueba dentro de un rato.',
    version: 'Tu versión de SyncView no es la misma que la del servidor. Actualiza la app.',
  },

  problem: {
    name: 'Escribe un nombre de hasta 24 letras.',
    server: 'Esa dirección no vale. Debe parecerse a sync.ejemplo.com.',
    insecureServer:
      'Ese servidor no va cifrado. Fuera de tu red, la dirección tiene que empezar por https.',
    invitation: 'Eso no es un código ni un enlace de sala. Un código se parece a K7M2P-9XQ4T.',
    url: 'Eso no es un enlace. Cópialo entero, empezando por https.',
    privateUrl: 'Ese enlace lleva a una red privada y los demás no podrían abrirlo.',
    file: (detail) => `No se puede leer el archivo. ${detail}`,
    update: (detail) =>
      `No se ha podido actualizar. Comprueba tu conexión y prueba otra vez. ${detail}`,
    installation: (detail) =>
      `La instalación está incompleta. Vuelve a instalar SyncView. ${detail}`,
    noRoom: 'Ya no estás en ninguna sala.',
    unknown: (detail) => `Algo ha fallado en la app: ${detail}`,
  },
};
