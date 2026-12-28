# Guardar desde el navegador

Abre la página de un artículo en Chrome, Edge, Safari o Firefox, haz clic en la extensión y confirma dónde va. El artículo ya está en tu biblioteca, y su PDF llega enseguida.

## Instalar la extensión {#install}

- **Chrome:** instálala desde [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** instálala desde [Complementos de Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** viene con Lanti para macOS. Abre Lanti una vez y luego márcala en los ajustes de Safari, en Extensiones. Necesitas Safari 18.4 o posterior.

Chrome y Edge guardan las extensiones nuevas tras el icono del puzle, en la barra de herramientas. Fíjala desde ahí para tener su botón a la vista.

**Firefox:** la extensión aún no está en la tienda. De momento, compílala a partir del [código fuente](https://github.com/ifsheldon/lanti/tree/lanti/extension). Necesitas Node.js, `jq`, `rsync` y `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

El resultado queda en `target/extension/firefox`. Abre `about:debugging`, elige «Este Firefox», haz clic en «Cargar complemento temporal» y elige `manifest.json` en esa carpeta. Tendrás que volver a cargarla cada vez que reinicies Firefox.

## Guardar un artículo {#save}

1. En la página del artículo, haz clic en el botón de la extensión.
2. Comprueba el artículo y la colección a la que va. Si quieres, elige otra colección o añade etiquetas.
3. Haz clic en «Guardar» o pulsa Intro.

No se escribe nada hasta que guardas. Esc cancela.

En Chrome y Edge, la primera vez que haces clic en el botón te pregunta si la extensión puede leer las páginas que visitas. Hasta que aceptes, no lee nada.

El artículo va al proyecto y la colección que usaste por última vez en Lanti. Si Lanti no está abierto, la extensión te pregunta si quieres abrirlo.

Cuando en Firefox tienes abierto un PDF por sí solo, todo esto se pregunta en una ventana pequeña aparte.

## Guardar varios a la vez {#several}

En una página de resultados de búsqueda o en el índice de una revista, el botón muestra la lista de los artículos que hay. Marca los que quieras. Los que ya están en tu biblioteca aparecen señalados.

## Artículos que ya tienes {#duplicates}

La extensión te avisa y te deja elegir: añadir o reemplazar el PDF, quedarte con la versión más nueva, conservar ambos, guardar otra copia o dejarlo todo como está.

## Páginas web normales {#pages}

Si en una página no hay ningún artículo que la extensión pueda leer, elige «Guardar como página web» para conservar su título, su dirección y la fecha. Lanti no guarda instantáneas de páginas web.

## Guardar sin abrir la ventana {#background}

Activa «Permanecer en segundo plano» en «Ajustes › General». Así puedes guardar desde el navegador después de cerrar la ventana de Lanti. Se inicia al iniciar sesión y muestra un icono en la barra de menús o en la bandeja del sistema, desde el que puedes salir. En un escritorio de Linux que no muestra iconos en la bandeja, como GNOME sin una extensión para ello, Lanti se sigue cerrando con su última ventana.

## Junto a la extensión de Zotero {#with-zotero}

La extensión de Lanti está hecha a partir de la de Zotero y reconoce los mismos sitios. Las dos usan puertos distintos, así que puedes tener ambas instaladas.
