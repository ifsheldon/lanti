# Pasar de Zotero a Lanti

Lanti puede copiar toda tu biblioteca de Zotero: elementos, colecciones, etiquetas, notas, archivos y las anotaciones de tus PDF. En Zotero no cambia nada, y puedes seguir usando los dos.

## Importar {#import}

1. La primera vez que abres Lanti, te lo ofrece si tienes Zotero. Más adelante, elige «Importar desde Zotero…» en el menú Archivo, o haz clic en esa misma opción en una biblioteca vacía.
2. Lanti encuentra por sí mismo tu biblioteca de Zotero. Si no lo hace, elige la carpeta que contiene `zotero.sqlite`.
3. Elige qué importar. Además de «Mi biblioteca», puedes marcar bibliotecas de grupo; cada una va a una colección con su mismo nombre.
4. Haz clic en «Importar».

Zotero puede seguir abierto. Sirven las bibliotecas de Zotero 5 y posteriores. Si lo detienes a medias, vuelve a importar y Lanti traerá el resto.

También funciona desde la línea de comandos. Haz antes una simulación para ver qué se importaría:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## En qué se convierte cada cosa {#mapping}

| En Zotero | En Lanti |
|---|---|
| Colecciones | Colecciones, que son carpetas. Las vacías también se importan |
| Un elemento en varias colecciones | Va a una de ellas, con un [enlace](/es/docs/library/#links) en cada una de las demás |
| Elementos | BibTeX en `ref.bib` |
| Claves de cita | Las de Zotero o Better BibTeX se conservan cuando es posible. Las demás se crean de nuevo, y el resultado las enumera |
| Etiquetas que añadiste tú | Etiquetas |
| Etiquetas automáticas | El campo `keywords` de BibTeX |
| Elementos relacionados | [Artículos relacionados](/es/docs/library/#related) |
| El PDF o EPUB del artículo | `KEY.pdf`, `KEY.epub` |
| Otros PDF, EPUB y documentos | Los adjuntos del elemento |
| Vídeos, grabaciones, imágenes e instantáneas web | La carpeta `assets/` del elemento |
| Archivos enlazados | Se copian dentro |
| Notas | Archivos Markdown en `assets/` |
| Resaltados, subrayados, notas, dibujos y áreas en los PDF y EPUB | Anotaciones de Lanti, en el mismo sitio y con el mismo color |
| La página en la que estabas | Sigues desde ahí |

## Lo que no se importa {#left-out}

- Los elementos de la papelera de Zotero y los canales RSS.
- Los estilos de cita que añadiste tú a Zotero. Lanti incluye [más de 11 000](/es/docs/styles/). Para añadir otro, arrastra su archivo `.csl` a la ventana donde se elige el estilo.
- Los archivos que no se encuentran. El elemento se importa igualmente y el resultado indica qué falta. Puedes [añadirlos más tarde](#again).
- Los artículos que ya están en tu biblioteca, según su DOI o identificador de arXiv y, en el caso de los libros, su ISBN. En la línea de comandos, `--force` los importa de todos modos.

## Si añades más artículos en Zotero {#again}

Vuelve a importar. Lo que ya habías traído se queda como lo tienes en Lanti. Los cambios que hagas en Zotero en elementos ya importados no se traen. Un elemento que hayas eliminado en Lanti sí vuelve si sigue en Zotero, así que elimínalo también allí.

Los archivos que no se encontraron la última vez se añaden si ahora están. Sus anotaciones y notas ya están en Lanti. Si en el resultado ves que falta un archivo, devuélvelo a su sitio en Zotero y vuelve a importar.
