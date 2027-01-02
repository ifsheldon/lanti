# Línea de comandos

Casi todo lo que la app hace con tu biblioteca lo puede hacer el comando `lanti` sin abrir una ventana. Para instalarlo, consulta [Trabajar con agentes de IA](/es/docs/agents/#setup), o [Primeros pasos](/es/docs/#cli-only) si quieres el comando sin la app.

Cada comando se explica a sí mismo, por ejemplo con `lanti lib add --help`. `lanti --help` los muestra todos.

## Crear un proyecto {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Los comandos que ejecutes en esta carpeta, o en cualquiera que esté dentro, usan a partir de ahora este proyecto, igual que con Git. Desde otro sitio, indícalo con `--project CARPETA`. `--global` se refiere a tu biblioteca principal.

## Tu biblioteca {#library}

| Comando | Qué hace |
|---|---|
| `lanti lib add QUÉ…` | Añade artículos: PDF, EPUB, DOI, identificadores de arXiv, ISBN, direcciones, archivos de referencias |
| `lanti lib list` | Muestra los artículos; si quieres, filtrados por colección, etiqueta, autor, publicación, fecha, estado de lectura y más |
| `lanti lib search PALABRAS…` | Busca en títulos, autores, editores, años, publicaciones, editoriales, etiquetas y claves de cita |
| `lanti lib show KEY` | Todo sobre un artículo |
| `lanti lib shelf` | El estante de lectura: lo que estás leyendo y lo nuevo |
| `lanti lib bib` | El BibTeX de todo el proyecto o solo de los artículos indicados; para otro formato, `--to ris`, `csl-json` o `endnote-xml`; `--without abstract` omite un campo |
| `lanti lib fetch` | Descarga los PDF que no están en este ordenador y los comprueba |
| `lanti lib complete KEY` | Vuelve a buscar los datos de un elemento por completar |
| `lanti lib rename ANTIGUA NUEVA` | Cambia una clave de cita |
| `lanti lib move KEY… --collection RUTA` | Mueve a otra colección o proyecto |
| `lanti lib copy KEY… --collection RUTA` | Hace una copia independiente |
| `lanti lib link KEY… --collection RUTA` | Añade un enlace en otra colección |
| `lanti lib unlink KEY… --collection RUTA` | Quita de una colección sin eliminar |
| `lanti lib delete KEY…` | Traslada artículos o colecciones a la papelera |
| `lanti lib tag add TAG KEY…` | Etiqueta varios artículos; `tag rename` y `tag remove` cambian una etiqueta |
| `lanti lib relate KEY KEY…` | Relaciona artículos entre sí; `unrelate` lo deshace |
| `lanti lib merge KEY KEY…` | Combina las copias de un mismo artículo |
| `lanti lib collection rename RUTA NOMBRE` | Renombra una colección; los enlaces que llevan a ella se actualizan |
| `lanti lib relocate KEY` | Vuelve a ubicar las anotaciones cuando ha cambiado el PDF |
| `lanti lib export KEY --pdf -o ARCHIVO` | Exporta el PDF con sus anotaciones |
| `lanti lib import zotero` | Importa desde Zotero |
| `lanti lib import folder CARPETA` | Copia todos los PDF y EPUB de una carpeta; las carpetas de dentro pasan a ser colecciones |
| `lanti lib connector` | Recibe artículos de la extensión del navegador sin la app |
| `lanti lib check` | Comprueba si el proyecto tiene problemas |

Con `lib search`, escribe varias palabras sin comillas: `lanti lib search attention vaswani`.

Una clave de cita se puede escribir `KEY` o `@KEY`.

Algunos ejemplos:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Archivos de referencias {#ref-files}

Un archivo `.bib`, RIS u otro archivo de referencias por sí solo, sin proyecto.

| Comando | Qué hace |
|---|---|
| `lanti lib file show ARCHIVO` | Qué contiene |
| `lanti lib file convert ARCHIVO -o SALIDA.ris` | Lo escribe como BibTeX, RIS, CSL JSON o EndNote XML, y dice qué se pierde |
| `lanti lib file rekey ARCHIVO.bib` | Da a sus entradas claves de cita como las de Lanti; `--dry-run` solo las muestra |
| `lanti lib file edit ARCHIVO.bib KEY --set year=2017` | Cambia un campo y nada más en el archivo |
| `lanti lib file duplicates ARCHIVO` | Los artículos que aparecen más de una vez |
| `lanti default-app` | Qué app abre los PDF y los archivos de referencias; `--set bib,ris` pone Lanti (en Windows abre la configuración, donde eliges tú) |

## Citas y bibliografías {#cite}

Artículos de tu biblioteca, escritos en un [estilo de cita](/es/docs/styles/).

| Comando | Qué hace |
|---|---|
| `lanti lib cite KEY…` | La cita, como `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | La bibliografía de estos artículos; sin claves, la de todo el proyecto |
| `lanti lib cite --collection RUTA` | La bibliografía de una colección |
| `lanti lib style search PALABRAS…` | Busca un estilo por su nombre; `--kind numeric` y `--field biology` acotan la búsqueda |
| `lanti lib style set ESTILO` | Pone un estilo para todo el proyecto; `--locale` elige el idioma, `--copy` pone también su archivo en el proyecto |
| `lanti lib style unset` | Quita el estilo del proyecto |
| `lanti lib style list` | Los estilos que has añadido |
| `lanti lib style add ARCHIVO` | Añade un estilo desde un archivo `.csl` o una dirección web |
| `lanti lib style remove ID` | Traslada a la papelera un estilo que has añadido |
| `lanti lib style check ARCHIVO` | Dice qué errores hay en un archivo `.csl` y en qué línea |

Sin `--style` se usa el estilo del proyecto o, si no tiene, APA. `--locale es-ES` elige el idioma.

Con un solo artículo, `--locator "p. 5"` indica el lugar, `--prefix` y `--suffix` añaden palabras antes y después, y `--suppress-author` omite los autores.

`-o` escribe un archivo: `.rtf`, `.html`, `.md` o `.txt`. Sin archivo, el formato se elige con `--format`. Los artículos con números de página no llevan dirección web, salvo que añadas `--urls`.

## Dentro de un artículo {#pdf}

Donde un comando pida un PDF, `@KEY` se refiere a un artículo de tu biblioteca. También sirve la ruta de un archivo.

| Comando | Qué hace |
|---|---|
| `lanti text @KEY --pages 3-5` | Extrae el texto |
| `lanti search @KEY "palabras"` | Busca en un artículo |
| `lanti grep "palabras" "refs/**/*.pdf"` | Busca en el texto de muchos PDF |
| `lanti outline @KEY` | El índice |
| `lanti render @KEY --pages 1 -o page.png` | Convierte una página en imagen |
| `lanti annotate @KEY --quote "texto"` | [Resalta una frase](/es/docs/agents/#annotate) |
| `lanti annotations @KEY` | Muestra la lista de anotaciones |
| `lanti annotate edit @KEY --id ID --text "…"` | Cambia el comentario de una anotación, o su color con `--color` |
| `lanti annotate delete @KEY --id ID` | Elimina una anotación |
| `lanti annotate export @KEY -o ARCHIVO.xfdf` | Exporta las anotaciones |
| `lanti annotate import ARCHIVO --to @KEY` | Importa anotaciones |
| `lanti takeoff @KEY --csv ARCHIVO.csv` | Escribe las medidas en una tabla |
| `lanti ocr @KEY` | Reconoce el texto de un documento escaneado. En Linux, abre antes uno en la app para que se descarguen los modelos. En Windows, hacerlo mejora la precisión |

Hay decenas de comandos más para PDF en general: combinar, dividir, girar, comprimir, cifrar, firmar, rellenar formularios, comparar dos versiones, etc. Consulta `lanti --help`. Nunca cambian un PDF de tu biblioteca ni sobrescriben los archivos que Lanti guarda junto a él: usa `-o` para escribir en otro archivo.

## Ajustes y registros {#paths}

`lanti paths` muestra dónde están el archivo de ajustes, los registros y la lista de tus proyectos, y a qué proyecto pertenece la carpeta actual. Añade un nombre para obtener una sola ruta, útil en un script:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Actualizar {#update}

El comando que viene con la app se actualiza con ella. Si instalaste solo el comando, `lanti update` lo reemplaza por la última versión, y `lanti update --check` solo te dice si hay una.

## En scripts {#scripts}

- `--json` devuelve JSON. En ese caso los errores, incluidos los de opciones incorrectas, llegan como JSON por la salida de error estándar, con un código y a menudo una pista.
- Los comandos que cambian tu biblioteca aceptan `--dry-run`, que dice qué pasaría y no cambia nada.
- `lanti schema lib-list` describe la salida de `lanti lib list`, y lo mismo con los demás. `lanti commands --json` enumera todos los comandos y opciones, y todos los códigos de error.
- `lanti batch` lee muchas tareas de la entrada estándar y las ejecuta a la vez.
- Los comandos nunca se detienen a preguntar.

| Código de salida | Significado |
|---|---|
| 0 | Ha funcionado |
| 1 | Se ejecutó, pero la respuesta es no: el artículo ya está o no se puede identificar, `grep` o `lib style search` no encontró nada, `lib cite` no tenía nada que citar, `lib check` o `lib style check` encontró errores, una conversión con `--strict` perdería datos, o se renombró, movió o eliminó algo, pero no se pudo corregir un enlace que llevaba a ello |
| 2 | Opciones incorrectas, o no existe ese proyecto, elemento o colección |
| 3 | No se pudo leer o escribir un archivo, u otro programa no dejaba de modificar el proyecto |
| 4 | Un archivo está dañado o no tiene sentido |
| 5 | Se necesita una contraseña |
| 6 | Otro fallo |
| 7 | Un problema con el escáner |
| 8 | Falló la red o un servicio en línea |
