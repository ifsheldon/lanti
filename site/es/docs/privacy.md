# Privacidad y red

Tus artículos, anotaciones y notas se quedan en tu propio ordenador. No hay cuentas, y Lanti no recopila datos de uso.

## Cuándo se conecta Lanti a internet {#network}

| Cuándo | Qué se envía | A quién |
|---|---|---|
| Añades un PDF que Lanti no puede identificar por sí solo: arrastrado, desde su dirección o guardado en el navegador | Su nombre de archivo, sus datos incrustados y el texto y la disposición de sus 5 primeras páginas | Servicio de reconocimiento de Zotero |
| Añades un artículo por DOI, identificador de arXiv o ISBN, o se ha identificado un PDF o un EPUB | Ese identificador | doi.org, arXiv o catálogos de bibliotecas |
| Añades un artículo desde arXiv o desde una dirección | Una petición del PDF | El sitio que lo tiene |
| Añades un estilo de cita desde una dirección | Una petición del estilo | El sitio que lo tiene |
| Una vez al día, para ver si hay una versión nueva | La versión que tienes | GitHub |
| Reconoces por primera vez el texto de un documento escaneado (Windows y Linux) | Una petición del modelo de reconocimiento, nada de tu archivo | El servidor de Darkline |
| Firmas un PDF con un proveedor en la nube o con un sello de tiempo | Un hash para firmar y, en la nube, tu inicio de sesión; nada del contenido del PDF | El proveedor que elegiste |
| Activas «Comprobar la Lista de Confianza de la UE» en Ajustes o actualizas la lista | Una petición de las listas | La Comisión Europea y los Estados miembros de la UE |

Los PDF de arXiv llevan su número impreso en la primera página. Con ese número basta, así que no se envía nada de su contenido. El texto de los documentos escaneados se reconoce por completo en tu ordenador.

## Desactivarlo {#switches}

Hay cuatro interruptores en el apartado «Red» de «Ajustes › General»:

- **Reconocer automáticamente los PDF soltados.** También afecta a los PDF que vienen de una dirección o del navegador. Si está desactivado, los artículos que no se puedan identificar en tu ordenador quedan marcados como «Por completar» para que los rellenes tú.
- **Buscar datos bibliográficos.** Si está desactivado, un artículo añadido por su identificador solo tiene eso.
- **Descargar los PDF de los artículos.** Si está desactivado, arrastras tú los PDF. Si pegas la dirección de un PDF, se descarga igualmente.
- **Buscar actualizaciones automáticamente.** Si está desactivado, solo se buscan cuando eliges «Buscar actualizaciones».

Las versiones nuevas se descargan solas y se instalan al salir. Si prefieres que te pregunte antes, desactiva «Descargar actualizaciones automáticamente» en «Actualizaciones».

Una versión que hayas compilado tú no busca actualizaciones y no tiene el último interruptor.

## La línea de comandos {#cli}

Estos interruptores no afectan a los comandos `lanti` que ejecutes tú o que ejecute un agente. Los que se conectan a internet son sobre todo `lib add`, `lib complete`, `lib fetch` y `update`.

## La extensión del navegador {#extension}

La extensión no nos envía nada. No tiene cuentas, estadísticas ni anuncios, y no guarda nada en los servidores de Zotero. En Chrome y Edge, pide permiso antes de leer nada.

- **En las páginas que abres**, comprueba dentro del navegador si hay un artículo que guardar, para que su botón pueda indicarlo. Lo que encuentra se queda en el navegador.
- **Cuando haces clic en su botón**, lee esa página: los datos del artículo, la dirección y el título de la página, y el PDF o EPUB. Se los entrega a Lanti en el mismo ordenador, y a nadie más.
- **Para buscar los datos de un artículo**, consulta el propio sitio, doi.org, arXiv o catálogos de bibliotecas.
- **Las cookies** solo se usan para leer los datos del artículo y obtener su PDF o EPUB del sitio en el que has iniciado sesión, como haría el navegador. No se guardan ni se entregan a Lanti.
- **Si lees a través del proxy de tu biblioteca**, recuerda la dirección del proxy y los sitios que abres con él. Eso se queda en el navegador; puedes cambiarlo o desactivarlo en los ajustes de la extensión.

No vendemos estos datos, no los cedemos ni los usamos para nada que no sea guardar los artículos que eliges. El uso que hace la extensión de los datos cumple la Política de Datos de Usuario de Chrome Web Store, incluidos los requisitos de uso limitado.

Solo los programas de tu ordenador pueden acceder al puerto en el que escucha Lanti. Las páginas web no pueden usarlo.

## Agentes {#agents}

Lanti no llama a ningún modelo de IA. Si haces que un agente lea un artículo, que su contenido llegue al proveedor del agente depende de ese agente.

## Este sitio web {#site}

No tiene analítica ni carga tipos de letra o scripts de otros sitios. La versión de prueba en línea descarga un artículo de ejemplo de arXiv.
