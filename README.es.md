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

Creas una sala, pasas el enlace y ponéis un vídeo. Si alguien pausa o salta, pasa en todos los equipos. Si a alguien se le queda cargando, la sala puede esperarle.

- **Sin cuentas.** Solo un nombre, que se queda en tu equipo.
- **Enlaces de YouTube, Twitch y otras webs**, o directos a un MP4, MKV o m3u8. No funciona con vídeos con DRM, como los de Netflix.
- **Tus propios archivos.** Los demás pueden usar su copia o verlo desde tu equipo, sin descargarlo entero.
- **Chat encima del vídeo.** La voz va aparte, por ejemplo en Discord.
- **Tú decides** si pueden pausar y saltar todos o solo tú.
- **Hasta 10 personas** por sala.

## Empezar

1. Descarga el instalador y ábrelo. Hace falta Windows 10 u 11 de 64 bits. El instalador aún no está firmado, así que Windows puede avisar de que no conoce la app: para seguir, pulsa «Más información» y «Ejecutar de todas formas».
2. La app empieza en inglés: pulsa el globo, arriba a la derecha, y elige «Español».
3. Escribe tu nombre, pulsa «Crear sala» y pasa el enlace a tus amigos. También necesitan la app.
4. Pega el enlace de un vídeo o elige un archivo.

Si hace rato que nadie usa el servidor, la primera conexión puede tardar alrededor de un minuto en despertarlo.

¿Algo no va bien? [Cuéntalo aquí](https://github.com/yuseflc/syncview/issues).

---

Lo que sigue es para compilar SyncView, cambiarla o montar tu propio servidor. Las reglas para proponer cambios están en [CONTRIBUTING.md](CONTRIBUTING.md).

## Probarlo en un solo equipo

Hacen falta Rust, Node y pnpm. Los programas externos van en `tools/`, que no se sube al repositorio: `tools/mpv/` (mpv 0.42.0, con su `vulkan-1.dll`) y `tools/yt-dlp/` (`yt-dlp.exe` y `qjs.exe`, de QuickJS-ng).

1. Arranca el servidor:

   ```powershell
   cargo run --release -p server
   ```

2. Abre la app instalada o `target\release\syncview.exe`, crea una sala y copia el enlace.

3. Windows solo permite una SyncView abierta. Para simular a otra persona, compila una copia con otro identificador, guárdala con otro nombre y vuelve a compilar la normal:

   ```powershell
   cd app; pnpm install; pnpm tauri build --no-bundle --config src-tauri/tauri.second.conf.json
   ```

   ```powershell
   Copy-Item ..\target\release\syncview.exe ..\target\release\syncview-b.exe
   ```

## Probarlo con otra persona

El servidor escucha solo en este equipo. Para publicarlo un rato sin dominio ni cuenta:

```powershell
cloudflared tunnel --url http://127.0.0.1:8080
```

Muestra una dirección `https://….trycloudflare.com`. Escríbela en la app, en «Servidor: Cambiar», y crea la sala: la invitación ya lleva la dirección, y a la otra persona solo se le pide que la confirme. La dirección cambia cada vez que se abre el túnel.

## Servidor

| Variable | Para qué | Por defecto |
| --- | --- | --- |
| `SYNCVIEW_ADDRESS` | Dirección y puerto | `127.0.0.1:8080` |
| `SYNCVIEW_DOWNLOAD_URL` | Descarga de la app en la página de invitación (`https`) | ninguna |
| `SYNCVIEW_IP_HEADER` | Cabecera en la que el proxy de delante escribe la IP del cliente | `CF-Connecting-IP` en Render; ninguna en los demás sitios |
| `RUST_LOG` | Detalle del registro | `info` |

La página de invitación sale en español si el navegador lo prefiere al inglés, y si no, en inglés.

También hay un `Dockerfile`. El servidor habla HTTP: fuera de casa hay que ponerlo detrás de algo que añada `https`, como un túnel de Cloudflare. Las salas viven en memoria y se pierden al reiniciarlo.

### Límites por red

Para que una sola persona no ocupe el servidor, desde cada dirección IP se admiten a la vez 60 conexiones y 20 salas creadas. Son holgados porque una casa, una residencia o una red móvil comparten dirección. Hay otras 60 conexiones reservadas a quien vuelve a su sitio tras un corte. Los números están en `crates/server/src/networks.rs`.

- En IPv6 se cuenta cada bloque /56, que es lo que suele tener una casa, y cada /48 con el cuádruple de margen.
- La IP sale de la conexión. Detrás de un proxy esa es la del proxy, y hay que decir en qué cabecera viene la buena. Solo vale una que el cliente no pueda escribir: Cloudflare rechaza las peticiones que ya traen `CF-Connecting-IP`, pero en `X-Forwarded-For` conserva lo que haya puesto cualquiera.
- Sin proxy no hay que definir `SYNCVIEW_IP_HEADER`: cualquiera podría inventarse su IP.

## Instalador

```powershell
cd app; pnpm tauri build
```

El resultado queda en `target\release\bundle\nsis\`. Sirve para probar: usa el servidor de este equipo, salvo que definas `SYNCVIEW_SERVER` antes de compilar, y no busca actualizaciones. Habla en el idioma de Windows si es inglés o español, y si no, en inglés.

## Publicar una versión

```powershell
pnpm --dir app release 0.2.0
```

Cambia el número, compila la app con el servidor de verdad, pide la contraseña de la clave para firmarla y pregunta antes de publicarla en las [versiones de este repositorio](https://github.com/yuseflc/syncview/releases). Las apps instaladas la ofrecen la próxima vez que se abren.

El repositorio tiene que ser público: si no, las apps no pueden descargar nada y el guion se niega a publicar. Tampoco puede haber cambios sin commit. Al publicar se crea el commit `[Release]` con el número y se sube su etiqueta; el commit hay que llevarlo a `staging` como cualquier otro. Si algo falla, se puede repetir con el mismo número.

El instalador más reciente está siempre en `https://github.com/yuseflc/syncview/releases/latest/download/SyncView-setup.exe`. Es la dirección para `SYNCVIEW_DOWNLOAD_URL`.

yt-dlp se actualiza por su cuenta, una vez al día, en la carpeta del usuario.

### La primera vez

1. Crea la clave que firma las versiones, con contraseña:

   ```powershell
   pnpm --dir app tauri signer generate -w $HOME\.tauri\syncview.key
   ```

   Guarda una copia de `syncview.key` y de la contraseña fuera de este equipo. La clave privada no se sube a ningún sitio, y si se pierde, las apps instaladas no podrán actualizarse.

2. Copia el contenido de `syncview.key.pub`, que es la clave pública, en `pubkey`, dentro de `app/src-tauri/tauri.release.conf.json`.

## Atajos

| Tecla | Acción |
| --- | --- |
| Espacio | Reproducir o pausar |
| ← → | Retroceder o avanzar 5 s |
| ↓ ↑ | Retroceder o avanzar 1 min |
| Intro | Escribir en el chat |

En la ventana del vídeo valen los de mpv: Espacio pausa, ← → saltan 5 s, F pone la pantalla completa y M quita el sonido. Con el ratón, la rueda cambia el volumen y el doble clic pone la pantalla completa.

## Cambiar el diseño

Todo es tinta y papel: solo negro, blanco y grises, con un modo claro y otro oscuro. Cada persona tiene una cara que sale de su nombre, y su gesto dice cómo está: contenta si está lista, mirando a los lados si carga, dormida si ha perdido la conexión.

Los paneles son de cristal: difuminan lo que tienen detrás. En la app eso son las caras de la sala, enormes; en el reproductor es el propio vídeo, que difumina la tarjeta gráfica solo mientras hay algún panel a la vista. Con los efectos de transparencia de Windows desactivados, los de la app son opacos.

`pnpm --dir app dev` abre la interfaz en el navegador con datos de ejemplo, sin servidor ni mpv. Cada estado tiene su dirección, como `http://localhost:5173/#reproduciendo`; la lista está en `app/src/preview.ts`. En español son iguales con `?es` delante: `http://localhost:5173/?es#reproduciendo`.

| Qué | Dónde |
| --- | --- |
| Colores y piezas comunes de la app | `app/src/app.css` |
| Fondo con las caras enormes | `app/src/Backdrop.svelte` |
| Textos de la app | `app/src/locales/en.ts` y `es.ts`; cuál toca según el estado lo decide `app/src/texts.ts` |
| Textos sobre el vídeo | `TEXTS`, en `crates/player/interface/syncview.lua`, y `crates/client/src/texts.rs` |
| Textos de la página de invitación | `crates/server/src/invitation.rs` |
| Caras | `app/src/faces.ts` y, para el reproductor, `crates/player/interface/syncview.lua` |
| Controles, avisos y chat sobre el vídeo | `crates/player/interface/syncview.lua` |
| Cristal de los paneles del vídeo | `crates/player/interface/glass.glsl` |
| Logo | `app/icon.svg`; `app/icon-small.svg` es la versión para 16 a 40 px |

Cada texto va en inglés y en español. Si en la app falta uno, `pnpm --dir app check` falla; si falta en el reproductor, falla `cargo test`.

Los iconos de `app/src-tauri/icons` salen de los dos SVG con `pnpm tauri icon`. `icon.ico` lleva el pequeño hasta 40 px y el normal desde 48.

## Código

| Carpeta | Contenido |
| --- | --- |
| `crates/protocol` | Mensajes entre cliente y servidor, con sus límites |
| `crates/sync-core` | Reglas de la sala y cálculo de la sincronización, sin red ni reloj |
| `crates/server` | Servidor de salas |
| `crates/player` | Control de mpv y, en `interface`, lo que se dibuja sobre el vídeo |
| `crates/transfer` | Envío de archivos entre miembros con iroh |
| `crates/client` | Una sesión completa, sin interfaz |
| `app/src-tauri` | Ventana de la app |
| `app/src` | Interfaz |

Comprobaciones:

```powershell
cargo fmt --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace
```

```powershell
pnpm --dir app check; pnpm --dir app test
```

`cargo run --release -p client --example measure -- --help` mide la sincronización con dos mpv de verdad.

## Privacidad

Quien envía un archivo y quien lo recibe se conectan directamente, así que cada uno conoce la dirección IP del otro. Si no hay camino directo, los datos pasan cifrados por los servidores públicos de iroh. El servidor de salas nunca recibe vídeo. Cuenta cuántas conexiones y salas tiene abiertas cada dirección IP, solo en memoria: no la guarda en disco ni la escribe en el registro.

## Licencias

Copyright © 2026 Yusef Laroussi. SyncView es software libre con licencia [GNU GPL, versión 3](LICENSE): puedes usarla, modificarla y repartirla, pero si repartes una versión tuya tienes que publicar también su código con la misma licencia. No tiene garantía.

El instalador incluye mpv, yt-dlp y QuickJS-ng, además de la letra Figtree, los iconos de Lucide y morphicons, que anima uno de ellos. Sus licencias están en `app/src-tauri/licenses`.

Varias piezas de la interfaz parten de ideas de componentes publicados en 21st.dev, escritas de nuevo en Svelte y Lua: los controles del reproductor (limeplay y Mohammad Shehadeh), el chat con caras (alain00), el selector segmentado (Mohammad Shehadeh), el interruptor (sona-ui y ReUI), el botón de copiar (Chánh Đại), el texto de espera (ibelick) y el brillo de lo que está cargando (Wensity).
