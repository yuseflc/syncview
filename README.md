# SyncView

App de Windows para ver vídeos a la vez que otras personas. La voz va aparte, por ejemplo en Discord. El vídeo se abre en una ventana de mpv y la app es el panel de control: sala, miembros, chat y permisos.

Se puede ver:

- un enlace directo (MP4, MKV, m3u8) o de una web compatible con yt-dlp, sin DRM;
- un archivo local del que cada uno tiene su copia;
- un archivo local que solo tiene uno y que los demás ven desde su equipo, sin descargarlo entero.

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
| `RUST_LOG` | Detalle del registro | `info` |

También hay un `Dockerfile`. El servidor habla HTTP: fuera de casa hay que ponerlo detrás de algo que añada `https`, como un túnel de Cloudflare. Las salas viven en memoria y se pierden al reiniciarlo.

## Instalador

```powershell
cd app; pnpm tauri build
```

El resultado queda en `target\release\bundle\nsis\`. Para que la app use otro servidor de fábrica, define `SYNCVIEW_SERVER` antes de compilar.

### Actualizaciones de la app

Están preparadas pero apagadas: hace falta una clave que firme las versiones y una dirección `https` donde publicarlas.

1. Crea la clave. La privada no se sube a ningún sitio; si se pierde, las apps instaladas no podrán actualizarse.

   ```powershell
   cd app; pnpm tauri signer generate -w $HOME\.tauri\syncview.key
   ```

2. En `app/src-tauri/tauri.conf.json`, pon la clave pública en `plugins.updater.pubkey`, la dirección de `latest.json` en `plugins.updater.endpoints` y `"createUpdaterArtifacts": true` en `bundle`.

3. En cada versión, sube el número de `version`, define `TAURI_SIGNING_PRIVATE_KEY` con la clave privada, compila y publica el instalador junto a un `latest.json`:

   ```json
   {
     "version": "0.2.0",
     "platforms": {
       "windows-x86_64": {
         "url": "https://…/SyncView_0.2.0_x64-setup.exe",
         "signature": "contenido del archivo .sig"
       }
     }
   }
   ```

yt-dlp se actualiza por su cuenta, una vez al día, en la carpeta del usuario.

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

`pnpm --dir app dev` abre la interfaz en el navegador con datos de ejemplo, sin servidor ni mpv. Cada estado tiene su dirección, como `http://localhost:5173/#reproduciendo`; la lista está en `app/src/preview.ts`.

| Qué | Dónde |
| --- | --- |
| Colores y piezas comunes de la app | `app/src/app.css` |
| Fondo con las caras enormes | `app/src/Backdrop.svelte` |
| Textos | `app/src/texts.ts` |
| Caras | `app/src/faces.ts` y, para el reproductor, `crates/player/interface/syncview.lua` |
| Controles, avisos y chat sobre el vídeo | `crates/player/interface/syncview.lua` |
| Cristal de los paneles del vídeo | `crates/player/interface/glass.glsl` |
| Logo | `app/icon.svg`; `app/icon-small.svg` es la versión para 16 a 40 px |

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

Quien envía un archivo y quien lo recibe se conectan directamente, así que cada uno conoce la dirección IP del otro. Si no hay camino directo, los datos pasan cifrados por los servidores públicos de iroh. El servidor de salas nunca recibe vídeo.

## Licencias

El instalador incluye mpv, yt-dlp y QuickJS-ng, además de la letra Figtree y los iconos de Lucide. Sus licencias están en `app/src-tauri/licenses`.

Varias piezas de la interfaz parten de ideas de componentes publicados en 21st.dev, escritas de nuevo en Svelte y Lua: los controles del reproductor (limeplay y Mohammad Shehadeh), el chat con caras (alain00), el selector segmentado (Mohammad Shehadeh), el interruptor (sona-ui y ReUI), el botón de copiar (Chánh Đại) y el texto de espera (ibelick).
