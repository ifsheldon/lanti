# Preguntas frecuentes

## ¿Hay un instalador? {#download}

Sí, para macOS, Windows y Linux, en la [página de descargas](/es/download/). En [Primeros pasos](/es/docs/#install) se explica cómo instalarlo.

## ¿Cuesta algo? {#free}

No. Lanti es de código abierto con licencia AGPL-3.0, y todas las funciones son gratuitas.

## No se ha reconocido un artículo. ¿Qué hago? {#not-recognised}

Queda marcado como «Por completar». Lo más rápido es buscar el DOI del artículo, escribirlo en el campo DOI del elemento y hacer clic en «Volver a intentarlo». Si el artículo está en arXiv, escribe su dirección en el campo URL. También puedes rellenar tú los datos.

## ¿Qué significa «Sin ubicar» en una anotación? {#unlocated}

Cuando se reemplaza un PDF, Lanti vuelve a buscar el texto marcado. Si el texto ya no está, o aparece más de una vez, no intenta adivinar y marca la anotación como «Sin ubicar». Ya no se dibuja en la página, pero sigue en la lista de anotaciones.

## ¿Por qué dice que el adjunto no está en este ordenador? {#missing}

Llegaron los datos y las anotaciones, pero no el PDF, normalmente porque los PDF no están en Git. Los que vinieron de internet se recuperan con `lanti lib fetch`. Los que arrastraste tú, cópialos del otro ordenador.

## ¿Puedo mover o renombrar cosas en el gestor de archivos? {#move}

Puedes mover la carpeta de un artículo a otra colección, pero los enlaces que llevan a ella se romperán. No cambies una clave de cita renombrando la carpeta. Lo más seguro es hacer ambas cosas en la app, o con `lanti lib move` y `lanti lib rename`.

## ¿Puedo buscar en el texto de mis artículos? {#full-text}

El campo de búsqueda de la biblioteca solo abarca sus datos. Con un artículo abierto, puedes buscar dentro de él. Para buscar en muchos, ejecuta `lanti grep "palabras" "refs/**/*.pdf"` en la carpeta del proyecto.

## ¿Puedo citar en Word? {#word}

Sí, pegando. Selecciona los artículos, copia su cita o su bibliografía en el estilo que necesites y pégala. No hay complemento para Word, LibreOffice ni Google Docs, así que lo que has pegado no cambia solo. En [Estilos de cita](/es/docs/styles/#bibliography) se explica cómo se hace. Para LaTeX, Typst y Markdown, consulta [Citar](/es/docs/cite/#write).

## ¿Hay una app para el teléfono? {#mobile}

No. Como la biblioteca es una carpeta normal, puedes abrir los PDF de tu servicio en la nube con otra app del teléfono. Allí no verás tus anotaciones, a menos que [exportes un PDF con ellas](/es/docs/read/#exchange).

## ¿Puedo usarlo junto con Zotero? {#with-zotero}

Sí. Importar desde Zotero no cambia nada en él, y las dos apps y sus extensiones de navegador no se estorban. Eso sí, no se sincronizan entre ellas.

## ¿Y si quiero dejarlo? {#leave}

No hay nada que rescatar: tus artículos y sus datos ya son PDF y BibTeX en una carpeta tuya. Para pasar a otro gestor de referencias, exporta un único `.bib`.

## ¿Dónde informo de un problema? {#report}

[En GitHub](https://github.com/ifsheldon/lanti/issues). El registro suele mostrar qué ha fallado: «Ajustes › Solución de problemas» indica dónde está el archivo. Revísalo antes de compartirlo, porque puede contener nombres de archivos. Guarda los últimos 3 días, y ahí mismo puedes cambiarlo.
