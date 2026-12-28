# Hecho con código abierto

Lanti es posible gracias a muchos proyectos de código abierto, cuyos autores comparten su trabajo para que cualquiera pueda usarlo y continuarlo. Esta página nombra los proyectos a los que más debemos y explica qué hace cada uno en Lanti. A todas las personas que han escrito, probado, traducido o arreglado algo en ellos: gracias.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) es el lector de PDF sobre el que está hecho Lanti. Mostrar páginas, resaltar, rellenar formularios, firmar y reconocer el texto de los escaneados es, en su mayor parte, obra suya. Nosotros añadimos la biblioteca a su alrededor y seguimos incorporando sus mejoras. Gracias a Anomaly y a todas las personas que han contribuido a Darkline, por un lector tan bueno y por regalarlo.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) lleva muchos años demostrando que un gestor de referencias puede ser libre, abierto y hecho para quienes investigan. Sin él, Lanti no existiría:

- El código que busca los datos bibliográficos, y que lee y escribe archivos de referencias, está adaptado del de Zotero.
- El Lanti Connector, nuestra extensión del navegador, es un [Zotero Connector](https://github.com/zotero/zotero-connectors) modificado.
- La extensión conoce cientos de sitios gracias a los [translators de Zotero](https://github.com/zotero/translators), que sus muchos autores escribieron y han ido arreglando cuando esos sitios cambiaban.
- Cuando Lanti no puede identificar un PDF por sí solo, pregunta al servicio de reconocimiento de Zotero.

Gracias al equipo de Zotero y a cada autor de un translator. Lanti es un proyecto aparte: el equipo de Zotero no lo hace ni lo respalda.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) dibuja todo lo que ves en la aplicación: ventanas, listas, texto, botones y animaciones. Gracias a él, un solo código sirve para macOS, Windows y Linux. Rune también es de Anomaly, así que les damos las gracias dos veces.

## Más proyectos dentro de Lanti {#more}

| Proyecto | Qué hace en Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Lee los archivos PDF y averigua qué hay en cada página |
| [Vello](https://github.com/linebender/vello) | Dibuja las páginas, con la tarjeta gráfica o el procesador |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) y [ICU4X](https://github.com/unicode-org/icu4x) | Encuentran los tipos de letra y componen el texto en las escrituras de todo el mundo |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) y [RTen](https://github.com/robertknight/rten) | Los modelos que reconocen el texto de los escaneados, y lo que los ejecuta |
| [Oxc](https://github.com/oxc-project/oxc) y [PsychoScript](https://github.com/anomalyco/psychoscript) | Ejecutan los scripts de los formularios PDF |
| [RustCrypto](https://github.com/RustCrypto) y [rustls](https://github.com/rustls/rustls) | Firmas digitales y conexiones seguras |
| [Citation Style Language](https://citationstyles.org), la [comunidad china de Zotero](https://github.com/zotero-chinese/styles) y [citeproc-js](https://github.com/Juris-M/citeproc-js) | Los estilos de cita, y el código que los aplica, adaptado de citeproc-js |
| [SQLite](https://sqlite.org) | Lee tu biblioteca de Zotero al importarla y recuerda dónde dejaste de leer |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Convierte el chino a pinyin, para la búsqueda y las claves de cita |
| [Fluent](https://projectfluent.org) | Gestiona los textos de la aplicación en 15 idiomas |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) y [Liberation](https://github.com/liberationfonts/liberation-fonts) | Tipos de letra de este sitio y del texto que editas en un PDF |

## Y cientos más {#everyone}

Lanti está escrito en [Rust](https://github.com/rust-lang/rust) y usa cientos de otras bibliotecas de código abierto, muchas de ellas mantenidas por una o dos personas en su tiempo libre. Aquí no podemos nombrarlas todas, pero la aplicación sí: abre “Acerca de Lanti” y elige “Agradecimientos”. Cada descarga incluye además sus licencias completas.

## Compartirlo a nuestra vez {#licence}

Lanti también es de código abierto, con la licencia [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Puedes usarlo, leer su código, cambiarlo y compartirlo. Si compartes una versión modificada, comparte su código en las mismas condiciones.

Si Lanti te resulta útil, parte del agradecimiento es para los proyectos de esta página. Muchos agradecen informes de errores, traducciones, código o donaciones.
