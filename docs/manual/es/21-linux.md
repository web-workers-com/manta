# Manta en Linux {#linux}

Manta también funciona en Linux (compilado y comprobado para Linux Mint 22 y Ubuntu 24.04 con X11, Intel/AMD de 64 bits). Este capítulo explica cómo iniciarlo y qué cambia respecto al Mac. Los demás capítulos siguen siendo válidos; donde nombran una tecla o un término del Mac, ayuda la [tabla de teclas](#tasten-linux).

> [!NOTE]
> La versión para Linux es una adaptación independiente y no procede del autor de Manta. No informes de sus errores al proyecto original.

## Instalar e iniciar {#installieren-linux}

Manta para Linux es un solo archivo, una **AppImage**.

1. Coloca `Manta-…-x86_64.AppImage` en una carpeta tuya, por ejemplo `~/Aplicaciones`.
2. Haz el archivo ejecutable: clic derecho → **Propiedades** → **Permisos** → permitir ejecutar el archivo como un programa, o `chmod +x Manta-*.AppImage` en un terminal.
3. Haz doble clic en él.

Manta acepta carpetas y archivos como argumentos: `./Manta-….AppImage ~/Documentos` abre la carpeta; un archivo se muestra en su carpeta.

Manta no necesita nada más que lo que ya trae un escritorio (X11, OpenGL, un tipo de letra). Algunas funciones usan programas del sistema si están presentes; consulta [Lo que Manta usa del sistema](#voraussetzungen-linux).

## Estilo de símbolos: Estándar o Apple {#symbolstil}

En Linux, Manta muestra los atajos con nombres de teclas (**Ctrl+Mayús+P**) y términos neutros («gestor de archivos», «Este equipo», «almacén de contraseñas»). Ese es el estilo de símbolos **Estándar**.

Si prefieres verlo como en el Mac, cambia a **Apple**: entonces aparecen ⌘ ⇧ ⌥ ⌃ y términos como «Finder» y «Llavero».

- **Ajustes** → **Estilo de símbolos**, o
- paleta de comandos → **Estilo de símbolos: Estándar** / **Estilo de símbolos: Apple**.

El cambio se aplica al instante y se conserva tras reiniciar. Solo cambia lo que se muestra: en Linux los atajos están en **Ctrl** en ambos estilos.

## Teclas {#tasten-linux}

Este manual escribe los atajos con los símbolos del Mac. En Linux:

| En el manual | En Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Mayús |
| ⌥ | Alt |
| ⇧⌘P (paleta de comandos) | Ctrl+Mayús+P |
| ⌃⌘T (añadir a favoritos) | Ctrl+Alt+B |

⌘ y ⌃ son la misma tecla en Linux. Por eso añadir a favoritos tiene un atajo propio; de lo contrario habría tapado la pestaña nueva.

## Lo que funciona de otra manera {#anders}

| En el Mac | En Linux |
|---|---|
| Papelera del Finder | La papelera del escritorio (la misma que en Nemo o Nautilus). Nuevo: **Sacar de la papelera** devuelve un ítem a su lugar anterior. Si el lugar está ocupado, se queda en la papelera. |
| Llavero | El almacén de contraseñas del escritorio (GNOME Keyring, KWallet, KeePassXC). Si no hay ninguno, Manta pide la contraseña en cada conexión y no guarda nada. |
| Quick Look | La vista rápida propia de Manta. De PDF, vídeos y documentos muestra la primera página o un fotograma; para hojear o reproducir, Intro abre el programa por omisión. |
| Volúmenes en `/Volumes` | Unidades montadas, particiones de datos y recursos de red en **Dispositivos**, con **Expulsar** para medios extraíbles. |
| **Abrir con** | Los programas que el escritorio conoce para ese tipo de archivo. |
| SMB mediante `/Volumes` | SMB mediante GVfs, como en el gestor de archivos del escritorio. Manta también usa los recursos montados allí. |
| Spotlight («Este Mac») | **Este equipo** consulta la base de datos de `locate`: solo nombres, con un día de antigüedad como máximo. Sin `locate`, Manta busca en la carpeta personal. |
| Zona protegida de macOS para plugins | bubblewrap (`bwrap`). Sin él, los plugins se ejecutan sin zona protegida, y los ajustes lo indican. |
| Arrastrar a otros programas | Funciona en X11: copiar, o mover manteniendo Mayús. |
| OneDrive, Dropbox, Google Drive | Manta muestra las carpetas de los programas de sincronización configurados en tu equipo (Dropbox, `onedrive`, Nextcloud, un Google Drive montado por el escritorio). |
| Carga del sistema | CPU y memoria; no hay carga de GPU. |

## Lo que no existe en Linux {#fehlt}

Estas funciones dependen de macOS y están ocultas en Linux:

- etiquetas del Finder, iCloud Drive y Box
- **Bloqueado**, **Invisible** y el comentario de Spotlight en la ventana de información
- el estado de sincronización de cada archivo en la nube («solo en la nube») y la descarga inmediata
- el plugin de herramientas de imagen (las acciones rápidas redimensionan y convierten con ImageMagick)
- el envío de errores e ideas (los formularios pertenecen al proyecto original)
- los iconos de archivo de macOS

## Actualizaciones {#updates-linux}

También en Linux, Manta recibe sus actualizaciones de manta-filemanager.com: descarga la nueva AppImage, comprueba su tamaño, su suma de comprobación y su firma, y sustituye el archivo desde el que se inició. Solo funciona si Manta se ejecuta como AppImage y puede escribir en su carpeta. Nunca se descarga una actualización para el Mac.

Si compilas Manta tú mismo, puedes indicar una fuente propia en `~/.config/Manta/update-feed.json`; sustituye entonces a la integrada:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Cómo ofrecer una fuente así se describe en `docs/updates.md` en el código fuente.

## Lo que Manta usa del sistema {#voraussetzungen-linux}

Si falta uno de estos programas, solo falta la función indicada; Manta dice entonces qué falta.

| Programa | Para qué |
|---|---|
| `gio`, `gvfs-backends`, `gvfs-fuse` | recursos SMB, expulsar, papelera desde los plugins |
| un Secret Service (p. ej. `gnome-keyring`) | guardar contraseñas |
| `pdftoppm` (poppler-utils), `ffmpegthumbnailer` | miniaturas de PDF y vídeo |
| `bwrap` (bubblewrap) | zona protegida para plugins |
| `locate` (plocate) | la búsqueda **Este equipo** |
| `docker`, `kubectl` | contenedores y pods en la barra lateral |
| ImageMagick, `zip`, `unzip`, `xclip` | las acciones rápidas incluidas |

La mayoría ya están instalados en Linux Mint.
