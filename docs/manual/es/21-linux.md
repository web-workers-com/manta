# Manta en Linux {#linux}

Manta también está disponible para Linux: como AppImage para equipos con procesador Intel/AMD de 64 bits (x86_64) y glibc 2.36 o posterior, compilada y comprobada para Linux Mint 22 y Ubuntu 24.04 con X11. Este capítulo explica cómo iniciar Manta allí y qué cambia respecto al Mac. Los demás capítulos siguen siendo válidos; donde nombran una tecla o un término del Mac, ayuda la [tabla de teclas](#tasten-linux).

## Instalar e iniciar {#installieren-linux}

Hay dos maneras: como **paquete** desde la fuente de paquetes de Manta, y entonces las versiones nuevas llegan con las actualizaciones del sistema; o como **AppImage**, un solo archivo que se actualiza por sí mismo.

### Como paquete {#paket-linux}

Debian 12 o posterior, Ubuntu 24.04 o posterior, Linux Mint 22 o posterior:

```sh
sudo wget -O /etc/apt/sources.list.d/manta-filemanager.sources https://manta-filemanager.com/packages/manta-filemanager.sources
sudo apt update
sudo apt install manta-filemanager
```

Fedora:

```sh
sudo curl -fsSLo /etc/yum.repos.d/manta-filemanager.repo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo dnf install manta-filemanager
```

openSUSE Tumbleweed:

```sh
sudo zypper addrepo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo zypper install manta-filemanager
```

Después, Manta aparece en el menú de aplicaciones. En un terminal, el comando es `manta-filemanager`; acepta carpetas y archivos como argumentos. La fuente de paquetes está firmada y el sistema comprueba la firma en cada instalación y actualización. openSUSE pregunta la primera vez si debe confiar en la clave.

### Como AppImage {#appimage-linux}

La AppImage es un solo archivo. No se instala nada.

1. Coloca `Manta-<versión>-x86_64.AppImage` en una carpeta tuya, por ejemplo `~/Applications`.
2. Haz el archivo ejecutable: en el gestor de archivos, desde las propiedades del archivo (permisos), o con `chmod +x Manta-*.AppImage` en un terminal.
3. Haz doble clic en él.

Manta acepta carpetas y archivos como argumentos: `./Manta-<versión>-x86_64.AppImage ~/Documentos` abre la carpeta; un archivo se muestra en su carpeta.

La AppImage no incluye bibliotecas: Manta carga X11, xkbcommon y OpenGL del sistema, como cualquier programa de escritorio. No funciona en sistemas con una glibc anterior a la 2.36 (por ejemplo, Ubuntu 22.04). Algunas funciones usan programas del sistema si están presentes; consulta [Lo que Manta usa del sistema](#voraussetzungen-linux).

> [!IMPORTANT]
> Deja la AppImage en una carpeta en la que puedas escribir. Solo así Manta puede actualizarse por sí mismo ([Actualizaciones](#updates-linux)).

## Estilo de símbolos: Estándar o Apple {#symbolstil}

En Linux, Manta muestra los atajos con nombres de teclas (**Ctrl+Mayús+P**) y términos neutros («gestor de archivos», «Este ordenador», «almacén de contraseñas»). Ese es el estilo de símbolos **Estándar**.

Si prefieres verlo como en el Mac, cambia a **Apple**: entonces aparecen ⌘ ⇧ ⌥ ⌃ y términos como «Finder» y «Llavero».

- **Ajustes** → **Estilo de símbolos**, o
- paleta de comandos → **Estilo de símbolos: Estándar** / **Estilo de símbolos: Apple**.

El cambio se aplica al instante y se conserva tras reiniciar. Solo cambia lo que se muestra: en Linux los atajos están en **Ctrl** en ambos estilos.

## Teclas {#tasten-linux}

Los símbolos del Mac corresponden a estas teclas en Linux:

| En el Mac | En Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Mayús |
| ⌥ | Alt |
| ⇧⌘P (paleta de comandos) | Ctrl+Mayús+P |
| ⌃⌘T (**Añadir carpeta a Favoritos**) | Ctrl+Alt+B |

⌘ y ⌃ son la misma tecla en Linux. Por eso **Añadir carpeta a Favoritos** tiene un atajo propio; de lo contrario habría tapado **Nueva pestaña**.

En Linux, Manta no tiene barra de menús. Los comandos que este manual nombra en un menú (por ejemplo **Ayuda** → **Informar de un problema…** o **Manta** → **Buscar actualizaciones…**) están en la paleta de comandos (**Ctrl+Mayús+P**).

## Lo que funciona de otra manera {#anders}

| En el Mac | En Linux |
|---|---|
| Papelera del Finder | La papelera del escritorio, la misma que en Nemo, Nautilus, Dolphin o Thunar: lo que Manta pone en ella se puede recuperar allí, y a la inversa. En la papelera, **Sacar de la papelera** devuelve un ítem a su lugar anterior; si el lugar está ocupado, se queda en la papelera y no se reemplaza nada. La barra lateral muestra la papelera de tu carpeta de inicio; las papeleras de otras unidades las vacía el gestor de archivos del escritorio. |
| Llavero | El almacén de contraseñas del escritorio mediante el Secret Service (por ejemplo, GNOME Keyring o KWallet). Si no hay ninguno en marcha, Manta no guarda nada y pide la contraseña en cada conexión. |
| Vista Rápida (Quick Look) | La vista previa integrada de Manta. De los PDF, vídeos y documentos locales muestra la imagen que genera el miniaturizador del escritorio (la primera página o un fotograma), si hay uno. No permite hojear ni reproducir; para eso, Intro abre el programa por omisión. |
| Volúmenes en `/Volumes` | En **Dispositivos** aparecen los recursos de red, todo lo que esté montado en `/media`, `/run/media` y `/mnt`, y otras particiones. Los medios extraíbles tienen **Expulsar**. |
| **Abrir con** | Los programas que el escritorio conoce para ese tipo de archivo (entradas de escritorio, consultadas mediante `gio`). |
| SMB mediante `/Volumes` | SMB mediante GVfs (`gio mount`), como en el gestor de archivos del escritorio. Manta usa un recurso que ya esté montado allí; un recurso que montó Manta se desmonta de nuevo al desconectarte. |
| Spotlight («Este Mac») | **Este ordenador** consulta la base de datos de `locate` (plocate o mlocate): solo nombres, sin contenido, y tan al día como esté esa base de datos. Sin `locate`, Manta busca en la carpeta de inicio. |
| Etiquetas | Las etiquetas se guardan con el archivo, en el mismo atributo extendido que en el Mac (en Linux, en el espacio de nombres `user.`). Los sistemas de archivos sin atributos extendidos (FAT, exFAT) no conservan etiquetas. La barra lateral muestra las etiquetas que Manta ha visto en archivos. La búsqueda de una etiqueta en **Este ordenador** recorre la carpeta de inicio. Consulta [Etiquetas](05-dateien.md#tags). |
| Copiar y pegar archivos (⌘C, ⌘V) | Entre Manta y otros programas, los archivos viajan como texto: Manta pone sus rutas en el portapapeles, y el texto que nombra archivos existentes (rutas o direcciones `file://`) se pega como esos archivos. |
| Arrastrar a otros programas | Funciona en X11, con archivos y carpetas locales: copiar, o mover manteniendo Mayús. En una sesión de Wayland, el arrastre se queda dentro de la ventana de Manta. |
| Zona protegida de macOS para plugins | bubblewrap (`bwrap`). Si falta o no funciona, los plugins se ejecutan sin zona protegida, y los ajustes lo indican. |
| El diálogo de contraseña de macOS de **Abrir como administrador** | polkit: el escritorio pide la contraseña en su propio diálogo (`pkexec`). Si falta polkit, Manta lo indica. Consulta [Abrir como administrador](04-navigation.md#administrator). |
| iCloud Drive, Google Drive, OneDrive, Dropbox | En **Nube**, Manta muestra las carpetas de los programas de sincronización configurados en tu equipo: Dropbox (el cliente oficial), OneDrive (el cliente libre `onedrive`), Nextcloud y un Google Drive que el escritorio haya montado mediante sus cuentas en línea. |
| Carga del sistema | CPU y memoria; no hay carga de GPU. |
| Registro e informes de fallo en `~/Library/Logs/Manta` | `~/.local/share/Manta/logs` |
| Ajustes en `~/Library/Application Support/Manta` | `~/.config/Manta` |

## Lo que no existe en Linux {#fehlt}

Estas funciones dependen de macOS o aún no se han hecho para Linux:

- iCloud Drive y Box (no hay cliente de Box para Linux)
- el estado de sincronización de cada archivo en la nube (las insignias, «solo en la nube»), **Descargar ahora** y **Eliminar descarga**
- Vista Rápida de Apple y, con ella, el ajuste de lo que abre la barra espaciadora; la vista previa integrada no hojea los PDF ni reproduce vídeos
- en la ventana de información: **Bloqueado**, **Oculto** y el comentario de Spotlight
- el plugin **Herramientas de imagen** (las acciones rápidas incluidas redimensionan y convierten con ImageMagick)
- los iconos de archivo del sistema: los archivos muestran los símbolos propios de Manta
- el ajuste **Gestor de archivos predeterminado** y la pregunta correspondiente al iniciar
- la carga de GPU en Carga del sistema
- un portapapeles de archivos en los formatos de los gestores de archivos (hoy las rutas viajan como texto)
- arrastrar archivos de un servidor fuera de la ventana a otros programas
- una barra de menús

## Actualizaciones {#updates-linux}

Si instalaste Manta como [paquete](#paket-linux), las versiones nuevas llegan con las actualizaciones del sistema y Manta no las busca por sí mismo. El resto de este apartado se refiere a la AppImage.

También en Linux, Manta recibe sus actualizaciones de manta-filemanager.com, de una lista propia para Linux. Cómo te enteras de una actualización y cómo la instalas se explica en [Actualizaciones](17-updates.md). Al instalar, Manta descarga la nueva AppImage, comprueba su tamaño, su suma de comprobación y su firma, y sustituye el archivo desde el que se inició. El archivo antiguo lo pone en la papelera (o lo elimina si no es posible). Después se reinicia.

Solo funciona si Manta se ejecuta como AppImage y puede escribir en la carpeta del archivo; Manta nunca pide una contraseña para ello. Si la AppImage está en una carpeta de solo lectura, colócala en una carpeta tuya (por ejemplo `~/Applications`) e iníciala desde allí. Nunca se instala una actualización para otro sistema.

Si compilas Manta tú mismo, puedes indicar una fuente propia con su clave pública en `~/.config/Manta/update-feed.json`; sustituye entonces a la integrada:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Cómo ofrecer una fuente así se describe en `docs/updates.md` en el código fuente.

## Lo que Manta usa del sistema {#voraussetzungen-linux}

Si falta uno de estos programas, solo falta la función indicada.

| Programa | Para qué |
|---|---|
| `gio` y GVfs con sus partes SMB y FUSE (`gvfs-backends`, `gvfs-fuse`) | recursos SMB, **Abrir con**, la papelera desde los plugins y para la AppImage antigua tras una actualización |
| `udisksctl` (UDisks); si no, `gio` o `umount` | expulsar |
| un Secret Service (p. ej. `gnome-keyring`) | guardar contraseñas |
| los miniaturizadores del escritorio; si no, `pdftoppm` (poppler-utils) y `ffmpegthumbnailer` | miniaturas y vista previa integrada de PDF y vídeo |
| `bwrap` (bubblewrap) | zona protegida para plugins |
| `pkexec` (polkit) y el diálogo de contraseña del escritorio (un agente de polkit) | **Abrir como administrador** |
| `locate` (plocate o mlocate) | la búsqueda **Este ordenador** |
| `docker`, `kubectl` | contenedores y pods en la barra lateral |
| ImageMagick, `zip`, `unzip`, `xclip` (en Wayland, `wl-copy`) | las acciones rápidas incluidas |
