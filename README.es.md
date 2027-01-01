<div align="center">

[English](README.md) · **Español**

<img src="app/icon.svg" width="96" alt="">

# SyncView

**Ve vídeos a la vez que tus amigos, cada uno en su casa.**

[**Descargar para Windows**](https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/sala-oscura.png">
  <img src="docs/sala-clara.png" width="800" alt="Una sala con tres personas: el vídeo que ven, cuánto se adelanta o se retrasa cada una y el chat">
</picture>

</div>

> [!WARNING]
> **SyncView está en beta.** Está recién hecha, así que puede dar errores y cambiar de una versión a otra. Si algo falla, [cuéntanoslo](#informar-de-un-problema): ayuda mucho.

Creas una sala, pasas el enlace y ponéis un vídeo. Si alguien pausa o salta, pasa en todos los equipos. Si a alguien se le queda cargando, la sala puede esperarle.

- **Sin cuentas.** Solo un nombre, que se queda en tu equipo.
- **Enlaces de YouTube, Twitch y otras webs**, o directos a un MP4, MKV o m3u8. No funciona con vídeos con DRM, como los de Netflix.
- **Tus propios archivos.** Los demás pueden usar su copia o verlo desde tu equipo, sin descargarlo entero.
- **Chat encima del vídeo.** La voz va aparte, por ejemplo en Discord.
- **Tú decides** si pueden pausar y saltar todos o solo tú.
- **Hasta 10 personas** por sala.

## Empezar

1. Descarga [`SyncView-setup.exe`](https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe) desde [GitHub Releases](https://github.com/yuseflc/syncview/releases/latest) y ábrelo. Hace falta Windows 10 u 11 de 64 bits.
2. La app empieza en inglés: pulsa el globo, arriba a la derecha, y elige «Español».
3. Escribe tu nombre, pulsa «Crear sala» y pasa el enlace a tus amigos. También necesitan la app.
4. Pega el enlace de un vídeo o elige un archivo.

El instalador aún no está firmado, así que Windows puede avisar de que no conoce la app. Para seguir, pulsa «Más información» y «Ejecutar de todas formas». A partir de ahí, la app avisa cuando hay una versión nueva.

Si hace rato que nadie usa el servidor, la primera conexión puede tardar alrededor de un minuto en despertarlo.

## Informar de un problema

Mira en la [lista de problemas](https://github.com/yuseflc/syncview/issues) por si alguien ya lo ha contado. Si no está, [abre uno nuevo](https://github.com/yuseflc/syncview/issues/new) con:

- Qué estabas haciendo, qué esperabas y qué ha pasado.
- Tu versión de SyncView, que está en la Configuración de Windows, en «Aplicaciones», y si tienes Windows 10 u 11.
- El enlace del vídeo, si solo pasa con ese.
- Lo que dice el registro de errores. «Registro de errores», abajo en la pantalla de inicio, abre su carpeta.

Hace falta una cuenta de GitHub, y cualquiera puede leer lo que escribas. Antes de pegar el registro, quita lo que no quieras compartir, como nombres, enlaces o carpetas. También puedes proponer ideas.

## Atajos

| Tecla | Acción |
| --- | --- |
| Espacio | Reproducir o pausar |
| ← → | Retroceder o avanzar 5 s |
| ↓ ↑ | Retroceder o avanzar 1 min |
| Intro | Escribir en el chat |

En la ventana del vídeo valen los de mpv: Espacio pausa, ← → saltan 5 s, F pone la pantalla completa y M quita el sonido. Con el ratón, la rueda cambia el volumen y el doble clic pone la pantalla completa.

## Privacidad

Quien envía un archivo y quien lo recibe se conectan directamente, así que cada uno conoce la dirección IP del otro. Si no hay camino directo, los datos pasan cifrados por los servidores públicos de iroh. El servidor de salas nunca recibe vídeo. Cuenta cuántas conexiones y salas tiene abiertas cada dirección IP, solo en memoria: no la guarda en disco ni la escribe en el registro.

## Contribuir

Cómo compilar SyncView, montar tu propio servidor y publicar una versión está en [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md), y las reglas en [CONTRIBUTING.md](CONTRIBUTING.md). Los dos están en inglés.

## Licencias

Copyright © 2026 Yusef Laroussi. SyncView es software libre con licencia [GNU GPL, versión 3](LICENSE): puedes usarla, modificarla y repartirla, pero si repartes una versión tuya tienes que publicar también su código con la misma licencia. No tiene garantía.

El instalador incluye mpv, yt-dlp y QuickJS-ng, entre otros. Sus licencias están en `app/src-tauri/licenses`.
