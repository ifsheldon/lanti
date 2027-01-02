# Añadir artículos

Arrástralo, pégalo o haz un clic en el navegador. Lanti busca los datos por ti.

## Arrastrar PDF {#pdf}

Arrastra uno o varios PDF sobre la ventana. Antes de soltarlos, verás dónde van a quedar:

- Sobre la lista de artículos: en la colección actual.
- Sobre una colección de la izquierda: en esa colección.
- Sobre otro proyecto de la izquierda: en ese proyecto.
- Sobre un elemento sin PDF: como su adjunto.
- Sobre «Solo abrir», a la derecha: se abre sin añadirse a la biblioteca.

![Un PDF que se arrastra: la ventana muestra dónde se añadirá](/pics/en-drag-light.webp)

Lanti copia el PDF y deja el original donde está.

Después averigua qué artículo es y busca sus datos. Los PDF de arXiv llevan su número impreso en la primera página, así que se usa directamente. Los demás se envían al servicio de reconocimiento de Zotero, que recibe el contenido de las 5 primeras páginas. Puedes [desactivarlo](/es/docs/privacy/). Si sueltas muchos PDF a la vez, se procesan uno tras otro. Si sales antes de que terminen, Lanti te pregunta primero y puede cerrarse por sí mismo en cuanto acaben.

## Añadir un libro {#books}

Arrastra un EPUB de la misma manera. Lanti lee lo que el libro dice de sí mismo y, si incluye un ISBN o un DOI, busca el resto. No se envía nada del texto del libro.

Un elemento puede tener un PDF y un EPUB. Al hacer doble clic se abre el PDF.

Los libros con protección anticopia (DRM) se pueden añadir, pero Lanti no puede abrirlos.

## Añadir una carpeta entera {#folder}

Elige «Archivo › Importar una carpeta de PDF o EPUB…» o arrastra la carpeta sobre la ventana. Lanti te dice primero cuántos archivos ha encontrado. Cuando confirmas, los copia en el proyecto actual, y las carpetas que haya dentro se convierten en colecciones.

La carpeta original se queda como está y no se convierte en un proyecto. Para usar una carpeta donde está, [añádela como proyecto](/es/docs/library/#projects). Si más adelante vuelves a importar la misma carpeta, solo se añade lo nuevo.

## Pegar un identificador o una dirección {#identifiers}

Pégalo en la biblioteca, o haz clic en «Añadir…» y escríbelo. Lanti entiende:

- DOI, como `10.1109/CVPR.2016.90`
- Identificadores de arXiv, como `1706.03762`, o de una versión concreta: `1706.03762v7`
- ISBN
- Direcciones de DOI y de artículos de arXiv
- La dirección de un PDF o un EPUB

Con un identificador de arXiv llega también el PDF. Con un DOI solo llegan los datos: arrastra tú el PDF sobre el elemento.

## Importar archivos de referencias {#files}

Arrastra un archivo exportado de otro programa o de una base de datos, o pega su contenido. Lanti mira lo que hay dentro, así que da igual si la extensión del archivo no es la correcta.

- **Formatos habituales:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Catálogos de bibliotecas:** MARC, MARCXML, MAB2, MODS, METS
- **Otros:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON de DataCite y OpenAlex, marcadores exportados de un navegador

Las claves de cita del BibTeX se conservan cuando es posible. Los archivos tienen que estar en UTF-8 o UTF-16. Al añadir desde un archivo de referencias, Lanti no se conecta a internet ni descarga PDF. Si un archivo tiene campos que no caben en la biblioteca, Lanti te dice cuáles ha dejado fuera.

## Abrir sin añadir {#open-file}

Un archivo `.bib`, RIS o similar también se puede abrir por separado, sin añadirlo a la biblioteca: suéltalo sobre «Solo abrir», a la derecha, o usa «Archivo › Abrir…». Entonces puedes:

- Cambiar campos y claves de cita, y guardar con ⌘S (Ctrl+S). En un `.bib` solo se reescribe lo que has cambiado, así que los comentarios y el formato se mantienen. Los demás formatos se guardan como un `.bib` nuevo.
- Convertirlo a BibTeX, RIS, CSL JSON o EndNote XML. Si algo no cabe, ves una lista antes de guardar.
- Buscar duplicados y dar a las entradas claves de cita que sigan una misma regla.
- Añadir a tu biblioteca algunas entradas o todas.

Para abrir estos archivos con doble clic, marca los tipos que quieras en «Ajustes › General». Una app que hayas compilado tú no ofrece esta opción.

## Empezar con un elemento vacío {#blank}

Elige un tipo en «Archivo › Nuevo elemento», como artículo de revista, libro o tesis doctoral, y rellena los datos a la derecha. Tab te lleva al campo siguiente. En cuanto hay un título o un autor, Lanti te propone una clave de cita adecuada.

## Elementos por completar {#incomplete}

Si un PDF no se reconoce, o no tienes conexión cuando lo añades, se añade igualmente y queda marcado como «Por completar». Selecciónalo y luego:

- haz clic en «Volver a intentarlo» para volver a buscarlo,
- busca su DOI, escríbelo en el campo DOI y haz clic en «Volver a intentarlo», o
- rellena tú los datos.

Un DOI, un identificador de arXiv o un ISBN necesitan conexión. Si no la tienes, no se añade nada, y puedes hacer clic en «Volver a intentarlo» más tarde.

También puedes soltar o pegar algo que no sea una referencia, como una imagen o un documento de Word. Lanti pregunta antes y luego crea con ello un elemento por completar.

Después, la clave de cita no cambia sola. Lanti te pregunta si quieres la nueva.

## Artículos que ya tienes {#duplicates}

- **El mismo artículo.** Si coincide el archivo, el DOI o el identificador de arXiv, o el ISBN si es un libro, no se añade otra vez y Lanti te lleva al que ya tienes. Si de verdad quieres dos, haz clic en «Añadir de todos modos».
- **Quizá el mismo artículo.** Si coinciden el título, el primer autor y el año, se añade y Lanti te dice a cuál se parece.
- **Otra versión de un artículo de arXiv.** Lanti te pregunta si quieres reemplazar el PDF o conservar ambos. Si lo reemplazas, tus anotaciones se mueven a donde está ahora su texto. Aquellas cuyo texto no se encuentra quedan marcadas como «Sin ubicar».
