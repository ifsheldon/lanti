# Primeros pasos

Lanti te ayuda a reunir, leer y citar artículos. En esta página lo instalas, añades un primer artículo, resaltas una frase y citas el artículo en tu propio texto.

## Instalar {#install}

Descárgalo de la [página de descargas](/es/download/).

- **macOS:** abre el `.dmg` y arrastra Lanti a Aplicaciones. Necesitas un Mac con chip de Apple y macOS 13 o posterior.
- **Windows:** ejecuta el instalador. Aún no está firmado, así que Windows muestra una advertencia: haz clic en «Más información» y luego en «Ejecutar de todas formas». Una vez instalado, el Explorador muestra la primera página de los PDF y su vista previa.
- **Linux:** ejecuta el comando de abajo, o descarga un paquete e instálalo con `sudo apt install ./FILE.deb` o `sudo dnf install ./FILE.rpm`. Necesitas Ubuntu 22.04, Debian 12, Fedora 35 o posterior.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

En macOS, en Windows y si lo instalas con este comando, Lanti se actualiza solo. Con un paquete de Linux, te avisa cuando hay una versión nueva y la descargas tú.

En Windows también puedes instalarlo ejecutando esto en PowerShell:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Si antes quieres echarle un vistazo, [pruébalo en el navegador](/try/), sin instalar nada. La versión de prueba trae un cuento y un artículo, no permite añadir los tuyos y necesita un navegador con WebGPU.

## Solo la línea de comandos {#cli-only}

La app incluye el comando `lanti`. Donde no necesites la app, por ejemplo en un servidor, puedes instalar solo el comando.

En macOS y Linux, ejecuta esto en un terminal:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

En Windows, ejecuta esto en PowerShell:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

No hace falta ser administrador. En Mac se necesita un chip de Apple; en Linux sirve cualquier distribución. Para actualizarlo más adelante, ejecuta `lanti update`.

En macOS y Linux, el comando se instala en `~/.local/bin`. Si el terminal no encuentra `lanti`, añade esa carpeta a tu `PATH`.

## Compilarlo tú {#build}

Instala Rust con [rustup](https://rustup.rs) y, en Linux, también `libxkbcommon-dev`. Después ejecuta:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

La última línea abre la app. El comando es `lanti`, en la misma carpeta.

## La primera vez que lo abres {#first-launch}

Lanti te pregunta unas pocas cosas. Puedes ir pulsando Intro hasta el final y cambiar lo que quieras más tarde en Ajustes:

1. **Cómo te llamas.** Tu nombre aparece en las anotaciones que añades, para distinguirlas de las de un agente. Puedes dejarlo vacío.
2. **Qué aspecto tiene.** Idioma, claro u oscuro, y un color.
3. **Dónde va tu biblioteca.** En una carpeta `Lanti` dentro de Documentos, si no eliges otra. Si la carpeta que eliges ya contiene una biblioteca, Lanti usa esa. También te pregunta si quieres reconocer los PDF automáticamente, lo que [envía sus primeras páginas al servicio de Zotero](/es/docs/privacy/).
4. **Tu biblioteca de Zotero**, si hay una en este ordenador: [cópiala en Lanti](/es/docs/zotero/) ahora, o sáltate este paso y hazlo más tarde desde el menú Archivo.
5. **Cómo se integra en tu ordenador.** Si quieres abrir con Lanti los PDF y los archivos `.bib` y `.ris`, instalar el comando `lanti` y las instrucciones para agentes y, en macOS, dejarlo en segundo plano.

## Añade tu primer artículo {#first-paper}

Sirve cualquiera de estas formas:

- Arrastra un PDF a la ventana.
- Copia un DOI, un identificador de arXiv o la dirección de un artículo y pégalo en la biblioteca.
- Haz clic en «Añadir…» en la barra de herramientas y escríbelo.

Lanti busca por ti el título, los autores, el año y demás datos. Los artículos añadidos desde arXiv llegan con su PDF.

¿No tienes ningún artículo a mano? Una biblioteca vacía te ofrece «Probar con un artículo de ejemplo».

![La biblioteca: colecciones y etiquetas a la izquierda, los artículos en el centro y los detalles del artículo seleccionado a la derecha](/pics/en-lib-light.webp)

## Leer y resaltar {#read}

Haz doble clic en un artículo para abrirlo. Selecciona una frase y haz clic en «Resaltar» en la barra de herramientas. Se guarda al momento y el PDF en sí no cambia.

Cuando vuelvas a abrir el artículo, estarás donde lo dejaste. Los artículos que estás leyendo están en el [estante de lectura](/es/docs/read/#shelf).

## Citar {#cite}

De vuelta en la biblioteca, selecciona el artículo, haz clic en «Copiar BibTeX» o en «Copiar clave de cita» en los detalles de la derecha y pégalo donde estés escribiendo. Para Word, haz clic derecho en el artículo y elige «Copiar como › Bibliografía»: lo que pegas es una referencia ya con su formato. Para obtener todo el proyecto de una vez, elige «Archivo › Exportar BibTeX…». Hay más información en [Citar](/es/docs/cite/) y en [Estilos de cita](/es/docs/styles/).

## Y ahora, qué {#next}

- Si vienes de Zotero: [Pasar de Zotero a Lanti](/es/docs/zotero/)
- Para guardar artículos con un clic: [Guardar desde el navegador](/es/docs/browser/)
- Para que te ayuden Codex o Claude: [Trabajar con agentes de IA](/es/docs/agents/)
- Si usas varios ordenadores: [Sincronización y copias de seguridad](/es/docs/sync/)
