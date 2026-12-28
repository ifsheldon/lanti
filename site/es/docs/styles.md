# Estilos de cita

El estilo de cita decide el aspecto de las citas y de la bibliografía: APA, IEEE, Nature, GB/T 7714 o el que te pida la revista. Lanti trae más de 11 000. No hay que instalar nada y funcionan sin conexión.

## Encontrar un estilo {#find}

Donde se elige el estilo, escribe parte de su nombre, como `JAMA`, `7714` o `nature`. Los artículos seleccionados aparecen al momento en ese estilo, tanto en el texto como en la bibliografía, y así ves si es el que buscas.

También puedes filtrar la lista por la forma de citar (autor y año, números, notas al pie) y por materia. Muchas revistas usan el mismo estilo que otra, y la lista dice cuál. El idioma se elige abajo, salvo que el estilo tenga el suyo propio.

En la línea de comandos:

```sh
lanti lib style search jama
```

Cada línea empieza por el id del estilo, que es lo que se indica en `--style`.

## Crear una bibliografía {#bibliography}

Haz clic derecho en los artículos seleccionados, o en una colección, y crea una bibliografía. También puede ser de todo el proyecto. La ves entera antes de copiarla, imprimirla o guardarla como RTF, HTML o Markdown. Word y LibreOffice abren RTF. Si a un artículo le falta el año, aparece marcado, y con un clic puedes añadirlo.

Para copiar rápido, selecciona los artículos y pulsa ⇧⌘C (Ctrl+Shift+C) para la bibliografía o ⌥⌘C (Alt+Shift+C) para la cita, y pégala donde estés escribiendo. Las cursivas se conservan. El estilo que más usas se elige en los ajustes.

Lo que has pegado no cambia solo. Si más adelante citas otro artículo, vuelve a copiar la bibliografía.

También se puede hacer desde la línea de comandos:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

El primer comando escribe en un archivo la bibliografía de todo el proyecto. El segundo muestra `(Vaswani et al., 2017, p. 5)`. El resto está en [Línea de comandos](/es/docs/cli/#cite).

## Un solo estilo para el proyecto {#project}

Escribe el estilo en `lanti.toml`, en la carpeta del proyecto, y todos los que trabajen en él obtendrán las mismas citas:

```toml
style = "apa"
locale = "es-ES"
```

`locale` es el idioma, y puedes omitirlo. `style` también puede ser un archivo `.csl` de la carpeta del proyecto, como `my-journal.csl`.

## GB/T 7714 en chino y en inglés {#gbt7714}

Busca `7714` y elige un estilo que lleve «双语» (bilingüe) en el nombre. Hay una edición de 2025 y otra de 2015, cada una con números, con autor y año o con notas. Las obras en chino llevan entonces «等», y las obras en inglés, «et al.»:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti reconoce el idioma por el título, así que no hay que rellenar nada. Para usar el estilo en todo el proyecto, escribe su id en `lanti.toml`:

```toml
style = "GB-T-7714—2025（顺序编码，双语）"
```

## Añadir tu propio estilo {#own}

Si la revista o la universidad te da un archivo `.csl`, arrástralo a la ventana donde se elige el estilo o añádelo al final de la lista. Si hay algún error en el archivo, Lanti te dice cuál es y en qué línea está.

La línea de comandos acepta un archivo o una dirección web:

```sh
lanti lib style add my-journal.csl
```

Un estilo con el mismo id sustituye al que habías añadido antes. `lanti lib style list` muestra los que has añadido. Los estilos en el formato antiguo, anterior a 2010, no se pueden usar.

## Modificar un estilo {#change}

Un archivo `.csl` es texto sin formato, así que puedes modificarlo con cualquier editor de texto o pedírselo a tu agente. Parte de un estilo parecido al que necesitas: están todos en GitHub, en [el proyecto CSL](https://github.com/citation-style-language/styles) y en [la comunidad china de Zotero](https://github.com/zotero-chinese/styles). Guárdalo con otro nombre y cambia su `<title>` y su `<id>`, para conservar también el original. [La documentación de CSL](https://docs.citationstyles.org) explica qué se puede escribir en el archivo.

Después de cada cambio, comprueba el archivo y mira el resultado:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` indica cada error con su línea:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Cuando esté bien, añádelo a Lanti, o déjalo en la carpeta del proyecto y pon su nombre en `lanti.toml`.

## Quién hace los estilos {#authors}

Los estilos son obra [del proyecto Citation Style Language](https://citationstyles.org) y de la comunidad china de Zotero. Sus muchos autores los comparten con la licencia [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Gracias a todos ellos.

Las abreviaturas de los nombres de revistas proceden de la lista de revistas de MEDLINE y de la List of Title Word Abbreviations, que mantiene [el Centro Internacional del ISSN](https://www.issn.org). Gracias también a ellos.
