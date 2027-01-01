# Manta en Windows {#windows}

Manta también está disponible para Windows: para Windows 10 y Windows 11 en equipos con procesador Intel/AMD de 64 bits (x64). Este capítulo explica cómo instalar Manta allí y qué cambia respecto al Mac. Los demás capítulos siguen siendo válidos; donde nombran una tecla o un término del Mac, ayuda la [tabla de teclas](#tasten-windows).

> [!NOTE]
> La versión para Windows es una primera versión. Lo que aún le falta está en [Lo que no existe en Windows](#fehlt-windows).

## Instalar e iniciar {#installieren-windows}

Manta para Windows llega como un instalador, `Manta-<versión>-x64-setup.exe`.

1. Haz doble clic en el instalador.
2. El instalador no está firmado. Por eso Windows SmartScreen puede avisar: «Windows protegió su PC». Haz clic en **Más información** y después en **Ejecutar de todas formas**.
3. Sigue los pasos del instalador. Instala Manta solo para tu cuenta de usuario (en `%LOCALAPPDATA%\Programs\Manta`), así que no pide un administrador. Solo crea un acceso directo en el escritorio si marcas la casilla.
4. Inicia Manta desde el menú Inicio, o deja marcada en la última página la casilla para iniciar Manta.

El instalador está disponible en inglés, alemán, español, francés, italiano y ruso. Manta habla los siete idiomas ([Ajustes](16-einstellungen.md#sprache)).

Para quitar Manta, usa la configuración de Windows, en las aplicaciones instaladas (entrada «Manta»). Tus ajustes en `%APPDATA%\Manta` se conservan.

> [!IMPORTANT]
> Solo un Manta instalado con el instalador puede actualizarse por sí mismo ([Actualizaciones](#updates-windows)). Una carpeta del programa copiada no puede.

## Estilo de símbolos: Estándar o Apple {#symbolstil-windows}

En Windows, Manta muestra los atajos con nombres de teclas (**Ctrl+Mayús+P**) y términos neutros («gestor de archivos», «Este ordenador», «almacén de contraseñas»). Ese es el estilo de símbolos **Estándar**.

Si prefieres verlo como en el Mac, cambia a **Apple**: entonces aparecen ⌘ ⇧ ⌥ ⌃ y términos como «Finder» y «Llavero».

- **Ajustes** → **Estilo de símbolos**, o
- paleta de comandos → **Estilo de símbolos: Estándar** / **Estilo de símbolos: Apple**.

El cambio se aplica al instante y se conserva tras reiniciar. Solo cambia lo que se muestra: en Windows los atajos están en **Ctrl** en ambos estilos.

## Teclas {#tasten-windows}

Los símbolos del Mac corresponden a estas teclas en Windows:

| En el Mac | En Windows |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Mayús |
| ⌥ | Alt |
| ⇧⌘P (paleta de comandos) | Ctrl+Mayús+P |
| ⌃⌘T (**Añadir carpeta a Favoritos**) | Ctrl+Alt+B |

⌘ y ⌃ son la misma tecla en Windows. Por eso **Añadir carpeta a Favoritos** tiene un atajo propio; de lo contrario habría tapado **Nueva pestaña**.

En Windows, Manta no tiene barra de menús. Los comandos que este manual nombra en un menú (por ejemplo **Ayuda** → **Informar de un problema…** o **Manta** → **Buscar actualizaciones…**) están en la paleta de comandos (**Ctrl+Mayús+P**).

## Rutas {#pfade-windows}

En los paneles, Manta escribe las rutas con barras inclinadas en todos los sistemas: `C:\Users\anna` aparece allí como `/C:/Users/anna`. El nivel superior `/` muestra las unidades de este PC.

**Ir a la ruta…** acepta las dos formas, así que también `C:\Users\anna`, como la escriben el Explorador de archivos y el terminal.

## Lo que funciona de otra manera {#anders-windows}

| En el Mac | En Windows |
|---|---|
| Papelera del Finder | La Papelera de reciclaje de Windows, la misma que en el Explorador de archivos: lo que Manta pone en ella se puede restaurar allí, y a la inversa. En la **Papelera** de Manta, **Sacar de la papelera** devuelve un ítem a su lugar anterior; si el lugar está ocupado, se queda en la papelera y no se reemplaza nada. **Papelera** en la barra lateral muestra la Papelera de reciclaje de la unidad del sistema; las de otras unidades se vacían en el Explorador. Las unidades de red no tienen Papelera de reciclaje: allí Manta ofrece eliminar en su lugar, como en un servidor. |
| Llavero | El Administrador de credenciales de Windows. Las entradas de Manta aparecen en el Panel de control, en «Credenciales de Windows». |
| Vista Rápida (Quick Look) | La vista previa integrada de Manta: muestra archivos de texto e imágenes. De otros archivos (PDF, vídeos) dice qué son; Intro abre el programa por omisión. Consulta [Vista previa integrada](06-schnellansicht.md#integrierte-vorschau). |
| Miniaturas e iconos de archivo | Vienen de Windows y son los mismos que en el Explorador. Los PDF, vídeos y documentos tienen miniatura si hay instalado un programa que se la proporcione a Windows para ese tipo. |
| Volúmenes en `/Volumes` | En **Dispositivos** aparece cada unidad con su letra, con el nombre que tiene en el Explorador, por ejemplo `Datos (D:)`; también las unidades de red. Las memorias USB, las tarjetas de memoria y los discos tienen **Expulsar**; en una unidad de red, el mismo botón la desconecta. Windows se niega a expulsar mientras un programa tenga abierto un archivo en la unidad. |
| **Abrir con** | Los programas que ofrece el «Abrir con» del propio Explorador para el archivo, incluidas las apps de Microsoft Store. |
| SMB mediante `/Volumes` | En Windows, Manta todavía no conecta por sí mismo los recursos SMB. Conecta el recurso como unidad de red en el Explorador; aparece entonces en **Dispositivos**. |
| Spotlight («Este Mac») | **Este ordenador** consulta el índice de Windows Search, el mismo en el que buscan el menú Inicio y el Explorador: solo nombres, sin contenido. Si no se puede consultar el índice (el servicio está desactivado), Manta busca en la carpeta de inicio. |
| Etiquetas | Las etiquetas se guardan con el archivo, con el mismo contenido que en el Mac, en una secuencia de datos con nombre de NTFS. Las unidades sin esas secuencias (FAT, exFAT) no conservan etiquetas. La barra lateral muestra las etiquetas que Manta ha visto en archivos. La búsqueda de una etiqueta en **Este ordenador** recorre la carpeta de inicio. Consulta [Etiquetas](05-dateien.md#tags). |
| Copiar y pegar archivos (⌘C, ⌘X, ⌘V) | Manta comparte el portapapeles con el Explorador: lo que copias o cortas en Manta se puede pegar en el Explorador, y a la inversa. |
| Arrastrar a otros programas | Funciona con archivos y carpetas locales: al Explorador, al escritorio o a una ventana de correo. Si se copia o se mueve lo decide el destino, como al arrastrar desde el Explorador: mover en la misma unidad, copiar a otra; Ctrl y Mayús lo cambian. |
| iCloud Drive, Google Drive, OneDrive, Dropbox | En **Nube**, Manta muestra las carpetas de los programas de sincronización configurados en tu equipo: OneDrive (personal y de empresa), Dropbox, Google Drive para ordenadores (su unidad con el nombre «Google Drive»), iCloud para Windows (la carpeta `iCloudDrive` de tu carpeta de usuario), Box Drive (la carpeta `Box` del mismo lugar) y Nextcloud. |
| Terminal con tu shell de inicio de sesión | PowerShell: PowerShell 7 (`pwsh`) si está instalado; si no, el Windows PowerShell que trae todo Windows. |
| Acciones rápidas con `/bin/sh` | Las acciones rápidas se ejecutan con Windows PowerShell. Las acciones incluidas usan lo que trae Windows; tus propios comandos en `actions.json` se escriben para PowerShell. Consulta [Acciones rápidas](14-plugins.md#schnellaktionen). |
| Zona protegida de macOS para plugins | Una protección propia con los medios de Windows; consulta [La zona protegida de los plugins en Windows](#sandbox-windows). |
| El diálogo de contraseña de macOS de **Abrir como administrador** | El Control de cuentas de usuario de Windows pregunta si Manta puede hacer cambios en el dispositivo. Con una cuenta sin derechos de administrador pide las credenciales de un administrador. Consulta [Abrir como administrador](04-navigation.md#administrator). |
| Carga del sistema | CPU y memoria; no hay carga de GPU. |
| Registro e informes de fallo en `~/Library/Logs/Manta` | `%LOCALAPPDATA%\Manta\logs` |
| Ajustes en `~/Library/Application Support/Manta` | `%APPDATA%\Manta` |

## La zona protegida de los plugins en Windows {#sandbox-windows}

Los plugins externos también se ejecutan con restricciones en Windows, pero de otra manera que en el Mac y en Linux (consulta [Seguridad](15-eigene-plugins.md#sicherheit)):

- **Siempre:** el plugin se ejecuta en un trabajo (job) propio. Termina cuando termina Manta y no alcanza el portapapeles, el escritorio ni las ventanas de otros programas.
- **Sin el permiso para modificar archivos:** el plugin se ejecuta con nivel de integridad bajo. Windows le deniega entonces toda escritura en tus archivos y ajustes; solo puede escribir en su propia carpeta de datos.
- **Sin el permiso para ejecutar otros programas:** el trabajo admite un solo proceso; el plugin no puede iniciar ningún otro programa.

> [!WARNING]
> Hay dos cosas que Windows no puede impedirle a un plugin: aun sin el permiso para leer tus archivos, un plugin puede leer todos los archivos que tú puedes leer. Y aun sin el permiso para usar la red, llega a la red. Los ajustes y el registro del plugin lo indican. En Windows, con más razón, instala solo plugins en los que confíes.

Los plugins para Node y Python y los scripts para el símbolo del sistema se ejecutan así. Windows PowerShell no se inicia ni con nivel de integridad bajo ni con un solo proceso: un plugin escrito en él tiene que declarar los permisos `write_files` y `run_programs`.

## Lo que no existe en Windows {#fehlt-windows}

Estas funciones dependen de macOS o aún no se han hecho para Windows:

- Vista Rápida de Apple y, con ella, el ajuste de lo que abre la barra espaciadora; la vista previa integrada no hojea los PDF ni reproduce vídeos
- conectar recursos SMB en Manta, tampoco mediante una ruta UNC como `\\servidor\recurso`
- el estado de sincronización de cada archivo en la nube (las insignias, «solo en la nube»), **Descargar ahora** y **Eliminar descarga**
- en la ventana de información: **Bloqueado**, **Oculto** y el comentario de Spotlight
- el plugin **Herramientas de imagen** (las acciones rápidas incluidas redimensionan y convierten)
- el ajuste **Gestor de archivos predeterminado** y la pregunta correspondiente al iniciar
- la carga de GPU en Carga del sistema
- en el plugin **Tamaños de carpeta**: el tamaño ocupado en el disco y contar los enlaces duros una sola vez
- **Expulsar** para discos duros externos
- en el terminal con PowerShell: mostrar las acciones de archivo ([Acciones de archivo en el terminal](11-terminal.md#dateiaktionen)) y conservar una shell mientras el panel está en otro lugar
- arrastrar archivos de un servidor fuera de la ventana a otros programas
- una barra de menús
- una firma de código del instalador (de ahí el aviso de SmartScreen)

## Actualizaciones {#updates-windows}

También en Windows, Manta recibe sus actualizaciones de manta-filemanager.com, de una lista propia para Windows. Cómo te enteras de una actualización y cómo la instalas se explica en [Actualizaciones](17-updates.md). Al instalar, Manta descarga el nuevo instalador y comprueba su tamaño, su suma de comprobación y su firma. Después se cierra; el instalador se ejecuta sin ventanas, sustituye los archivos de la carpeta de instalación y vuelve a iniciar Manta. No pide un administrador. Al terminar, el instalador descargado se elimina.

Si el instalador falla, vuelve a iniciarse el Manta que sigue instalado. Nunca se instala una actualización para otro sistema.

Solo funciona con un Manta instalado con el instalador. Una carpeta del programa copiada o un Manta compilado por ti no se actualizan: descarga entonces el instalador del sitio web.

## Lo que Manta usa del sistema {#system-windows}

| Parte de Windows o programa | Para qué |
|---|---|
| Windows PowerShell (parte de Windows) | el terminal, las acciones rápidas, la búsqueda **Este ordenador**, instalar actualizaciones |
| Windows Search (el servicio de indexación) | la búsqueda **Este ordenador** |
| Administrador de credenciales | guardar contraseñas |
| Control de cuentas de usuario | **Abrir como administrador** |
| Papelera de reciclaje | **Trasladar a la papelera**, **Sacar de la papelera**, **Vaciar papelera…** |
| el shell de Windows (como en el Explorador) | miniaturas, iconos de archivo, **Abrir con**, arrastrar a otros programas |
| `docker`, `kubectl` | contenedores y pods en la barra lateral |
