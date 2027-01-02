# Leer y anotar

Haz doble clic en un artículo para abrirlo. Lo que añades se guarda al momento, y el PDF en sí nunca cambia.

## El estante de lectura {#shelf}

El estante es la segunda pestaña. En él están los artículos que estás leyendo, con la página por la que vas, y después los nuevos que aún no has abierto. Cada proyecto tiene una fila, y los PDF que no están en ningún proyecto tienen la suya, arriba del todo. Haz clic en un artículo para volver a donde lo dejaste.

![El estante de lectura: una fila por proyecto, con la página en la que se dejó cada artículo](/pics/en-shelf-light.webp)

Un artículo pasa a estar en lectura en cuanto lo abres. Cuando lo termines, haz clic derecho en él y elige «Marcar como leído»: saldrá del estante.

## Anotar {#annotate}

Selecciona un texto y haz clic en «Resaltar» en la barra de herramientas. O elige primero la herramienta y marca después el texto.

- **En el texto:** resaltado, subrayado, subrayado ondulado, tachado
- **En la página:** nota, dibujo, rectángulo, elipse, línea, flecha, cuadro de texto
- **Medidas:** longitud, perímetro, área, recuento. Si la página está dibujada a escala, elige antes «Establecer escala…»

Haz clic en una anotación para cambiar su color, escribir un comentario o eliminarla. Con «Otro color…» puedes crear el tuyo. Arrastra un extremo de un resaltado para abarcar más o menos texto, o la esquina de una forma para cambiar su tamaño. ⌘Z (Ctrl+Z) deshace.

![Un artículo abierto para leer, con una frase resaltada](/pics/en-read1-light.webp)

«Visualización › Barra lateral › Notas» abre a la derecha una lista de todas las anotaciones por página, incluidas las que han añadido los agentes. Si hay más de un nombre, puedes mostrar solo las de uno.

«Visualización › Barra lateral › Marcas» las muestra en una tabla debajo de la página, con los valores de las medidas. Puedes ordenarla, filtrarla, marcar cada una como aceptada o rechazada, y exportarlo todo como CSV o PDF.

Las anotaciones se guardan junto al artículo, en `annotation.jsonc`. Su formato se describe en [La carpeta del proyecto](/es/docs/files/#annotations).

## Libros {#books}

Los libros EPUB se abren en la misma ventana, con el mismo estante de lectura, la misma barra lateral y la misma búsqueda. Haz clic en «Aa» en la barra de herramientas para ajustar el tamaño del texto, la tipografía y los márgenes.

Puedes resaltar, subrayar, tachar y añadir notas. Tus anotaciones siguen junto a sus palabras cuando cambian las páginas. «Archivo › Exportar › PDF con anotaciones…» guarda el libro como PDF, con tus anotaciones en las páginas.

Dibujar y medir solo se puede en los PDF. El texto vertical todavía no es compatible, y las fórmulas se escriben en una línea.

## Anotaciones que ya trae un PDF {#own}

Lo que otras personas marcaron en un PDF se ve con normalidad, pero no se puede cambiar. Para trabajar con ello, pulsa ⇧⌘P (Ctrl+Shift+P) para abrir «Todos los comandos» y ejecuta «Copiar las anotaciones del propio PDF a la biblioteca».

## Intercambiar anotaciones con otros programas de PDF {#exchange}

- **Para otras personas:** «Archivo › Exportar › PDF con anotaciones…» crea un PDF nuevo con tus anotaciones dibujadas en las páginas. Cualquier lector las muestra.
- **Para otros programas:** «Archivo › Exportar › Anotaciones (XFDF)…». XFDF es un formato estándar de anotaciones que muchos programas de PDF pueden importar.
- **Para traerlas a Lanti:** «Archivo › Importar anotaciones…» y luego un archivo XFDF o un PDF. También puedes soltar un archivo `.xfdf` sobre un artículo.

Las anotaciones que ya tienes se omiten, nunca se duplican, y tus propios cambios se conservan.

## Ver una referencia sin salir de la página {#preview}

Deja el puntero sobre una cita, o sobre un enlace a una figura, tabla, ecuación o sección, y Lanti te la muestra ahí mismo. En el caso de una cita, muestra su entrada en la lista de referencias. Haz clic en el enlace para ir hasta allí.

Funciona en los PDF y EPUB que tienen esos enlaces. Si un artículo no los tiene, no aparece nada.

## Vista dividida y ventanas {#windows}

- Arrastra una pestaña al lado izquierdo o derecho de la página para ver dos artículos a la vez.
- Para ver un mismo artículo en los dos lados, pulsa ⌥⌘N (Alt+Shift+N) y elige «Este documento». Haz clic derecho en una cita o en un enlace a una figura y elige «Abrir en vista dividida» para verla en el otro lado.
- Arrastra una pestaña fuera de la ventana para que tenga la suya propia. Un artículo abierto en dos ventanas muestra las mismas anotaciones en ambas. También puedes hacer clic derecho en la pestaña y elegir «Mover a una ventana nueva».
- Las pestañas pueden estar arriba, abajo, a la izquierda o a la derecha, y la barra de herramientas, encima o debajo de la página. Haz clic derecho en una zona vacía de cualquiera de las dos para elegir.
- Si tienes muchas pestañas abiertas, pulsa ⇧⌘A (Ctrl+Shift+O) para buscar entre ellas.

## Colores de página {#colours}

«Visualización», en la barra de herramientas, cambia los colores del papel y del texto: original, oscuro, negro, nieve, sepia o los tuyos. Con «Seguir la app», las páginas son oscuras mientras lo sea la app. Es solo para leer. El archivo se queda como está, y al imprimir y exportar se usan los colores originales.

Las fotos conservan sus colores en las páginas oscuras. Para oscurecerlas también, desactiva «Conservar los colores de las imágenes en páginas oscuras» en «Ajustes › Lector».

«Visualización › Modo lectura» recompone el texto en una sola columna, algo muy cómodo en ventanas estrechas.

## Artículos escaneados {#ocr}

Cuando abres un documento escaneado, Lanti reconoce su texto por sí solo para que puedas seleccionarlo, buscar en él y resaltarlo. Todo ocurre en tu ordenador. En Windows y Linux, la primera vez se descarga un modelo de 31 MB.

Si el artículo está en tu biblioteca, el texto se guarda en su carpeta, así que no hay que volver a reconocerlo, ni en este ordenador ni en otro con el que sincronices.

Si prefieres decidir cuándo se reconoce el texto, desactiva «Reconocimiento automático de texto» en Ajustes y usa «Herramientas › Reconocer todas las páginas». «Archivo › Guardar PDF con búsqueda…» guarda una copia que lleva el texto, para que otras apps también puedan buscar en ella.

## Editar PDF {#edit}

Lanti es también un editor de PDF completo: cambia texto y tablas, añade imágenes, firma, rellena formularios, borra datos confidenciales («Censurar»), recorta, y añade o quita páginas.

- **Artículos de tu biblioteca:** haz clic en «Editar» en la barra de herramientas. Tus cambios se guardan en una copia, en la carpeta `assets/` del artículo si no eliges otro lugar. El PDF original no cambia.
- **Otros PDF:** edítalos y guárdalos directamente.
- **Una versión más reciente de un PDF:** «Páginas › Reemplazar páginas…» pone sus páginas en lugar de las antiguas y conserva lo que anotaste en ellas.
- **Comparar dos versiones:** «Visualización › Comparar › Superponer con…» pone una sobre otra. En rojo, lo que solo está en la antigua; en azul, lo que solo está en la nueva.
- **Texto que no se ve:** «Herramientas › Inspeccionar › Mostrar texto oculto» enumera las palabras que están en el archivo pero no se ven en sus páginas.
