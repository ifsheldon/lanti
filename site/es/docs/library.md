# Organizar la biblioteca

La biblioteca tiene tres partes: las colecciones y etiquetas a la izquierda, la lista de artículos en el centro y los detalles del artículo seleccionado a la derecha.

## Colecciones {#collections}

Las colecciones son carpetas y pueden ir unas dentro de otras.

- **Crear una:** pulsa + junto a «Colecciones», a la izquierda. Para crearla dentro de otra, haz clic derecho en esa otra y elige «Nueva colección».
- **Poner artículos en ella:** arrástralos desde la lista hasta la colección, o córtalos y pégalos.
- **Sacar artículos:** haz clic derecho en un artículo y elige «Quitar de “…”». Sigue en la biblioteca, solo que ya no en esa colección.

El nombre no puede tener `/ \ : * ? " < > |`, para que la carpeta funcione en todos los sistemas.

## Un artículo en varias colecciones {#links}

Usa un enlace. Haz clic derecho en el artículo, elige «Añadir enlace a» y luego una colección. O mantén pulsada la tecla Alt (Option en un Mac) al soltar el artículo sobre una colección.

Un enlace es el mismo artículo. Lo abras desde la colección que lo abras, tus resaltados y cambios están en todas.

**Una copia es otra cosa.** Es un elemento distinto, con su propia clave de cita y, a partir de ahí, cada uno sigue su camino.

Si pulsas Supr sobre un enlace en una colección, solo se quita el enlace. El artículo se queda.

## Etiquetas {#tags}

Añade y quita etiquetas en los detalles, a la derecha. Haz clic en una etiqueta de la izquierda para ver solo los artículos que la tienen.

Para etiquetar varios artículos a la vez, selecciónalos y elige «Etiquetas…». Haz clic derecho en una etiqueta de la izquierda para cambiarle el nombre o eliminarla en todo el proyecto. Si le das el nombre de otra, las dos se convierten en una.

## Buscar {#search}

Pulsa ⌘F (Ctrl+F en Windows y Linux) y escribe: la lista se va reduciendo a medida que tecleas. Se busca en títulos, autores, editores, años, publicaciones, editoriales, etiquetas y claves de cita. Si escribes varias palabras, tienen que coincidir todas. No importan las mayúsculas ni las tildes.

Los artículos en chino se pueden encontrar por pinyin. Para 《深度学习综述》 sirve cualquiera de estas formas:

- sílabas completas: `shendu xuexi`, `shenduxuexi`
- iniciales: `sdxx`

La búsqueda abarca los datos de los artículos, no su texto. Para buscar en el texto de muchos PDF, usa [`lanti grep`](/es/docs/cli/#pdf) en la línea de comandos.

## Filtros {#filters}

Pulsa el botón que hay junto al campo de búsqueda y elige por qué filtrar: etiquetas, autores, publicación, tipo de elemento, estado de lectura, si hay PDF o anotaciones, idioma, editorial o un intervalo de fechas. También puedes hacer clic derecho en el encabezado de una columna.

- Marca tantos valores como quieras. El número de al lado indica cuántos artículos verías. Si la lista es larga, escribe para encontrar un valor.
- Los artículos a los que les falta algo están en «(vacío)»: así encuentras los que no tienen autores o publicación.
- En las etiquetas, elige si basta con alguna o hacen falta todas.
- En las fechas, escribe un año, un mes o un día en cada extremo, por ejemplo, de 2020 a 2023.

Los filtros quedan a la vista encima de la lista. Pulsa uno para cambiarlo, o su × para borrarlo.

## Qué contiene un artículo {#contents}

El icono que hay delante del título indica qué es: un artículo de revista, un preprint, un libro, una página web, etc. Deja el puntero encima para leer el tipo. Un clip al final de la fila significa que hay un PDF o un EPUB. Si se ve tenue, el archivo no está en este ordenador.

Haz clic en la flecha que hay delante de un artículo para ver debajo sus PDF, notas y otros archivos, y en la que hay delante de un PDF para ver tus anotaciones. Selecciona uno para ver sus detalles a la derecha, o haz doble clic en él para abrirlo.

## Columnas {#columns}

Haz clic derecho en el encabezado de una columna para:

- elegir qué columnas se muestran; las menos habituales están en «Más columnas»
- ajustar el ancho a su contenido
- filtrar por su contenido

Haz clic en un encabezado para ordenar, y arrástralo para mover la columna.

## Detalles {#details}

Haz clic en cualquier campo para cambiarlo, también en el resumen. Escribes texto normal, y Lanti se encarga del BibTeX. Se guarda en cuanto terminas. Haz clic derecho en el nombre de un campo para elegir cuáles se muestran. La referencia de arriba también se puede ocultar.

Debajo de los campos están sus archivos, notas y anotaciones. Haz clic en una anotación para ir a su página.

Con varios artículos seleccionados (clic con Shift, o con ⌘/Ctrl), puedes copiar a la vez su BibTeX, sus claves de cita o su bibliografía, exportarlos, etiquetarlos o marcarlos como leídos.

## Artículos relacionados {#related}

Selecciona dos o más artículos y elige «Relacionar elementos», en el menú del clic derecho o en los detalles. Cada uno muestra entonces los demás en «Relacionados». Haz clic en uno para ir a él, o en su × para deshacer la relación.

## El mismo artículo repetido {#merge}

Selecciona las copias, cinco como mucho, haz clic derecho y elige «Combinar 2 elementos…». Aparecen una junto a otra, con el artículo combinado a la derecha. Haz clic en un valor para usarlo o escribe el tuyo.

Se conservan todos los PDF, notas, anotaciones y etiquetas, y los originales van a la papelera. Tienes unos segundos para deshacerlo. Las claves de cita que no elegiste quedan en el campo `ids`, donde biblatex las sigue encontrando.

## Varios proyectos {#projects}

Un proyecto es una carpeta con sus propios artículos y colecciones. Puedes tener tus lecturas generales en uno y lo que usas para un artículo en la carpeta de ese mismo artículo.

- **Añadir uno:** elige «Añadir un proyecto…» en el menú de proyectos, arriba a la izquierda, y luego cualquier carpeta. Si ya es un proyecto, Lanti lo usa. Si no, crea en ella una carpeta `refs` y un archivo de proyecto, y no toca tus demás archivos. Los PDF que ya haya en la carpeta no se añaden así: [impórtalos](/es/docs/add/#folder).
- **Cambiar de proyecto:** en el mismo menú.
- **Mover o copiar artículos:** córtalos o cópialos, cambia al otro proyecto y pégalos. Sus datos, PDF y anotaciones van con ellos. Si el otro proyecto ya tiene un artículo, no se vuelve a añadir.

Un enlace también puede llevar a un artículo de otro proyecto. Si después compartes solo este proyecto, ese artículo no irá incluido, y Lanti te lo recuerda.

## Eliminar {#delete}

Pulsa Supr y el artículo desaparece de la lista. Tienes 6 segundos para deshacerlo. Después, toda su carpeta va a la papelera (la Papelera de reciclaje en Windows), de donde aún puedes recuperarla. Si sales o cambias de proyecto, va allí de inmediato.

Al eliminar una colección se eliminan también los artículos que contiene, salvo los que además están enlazados en otra colección.
