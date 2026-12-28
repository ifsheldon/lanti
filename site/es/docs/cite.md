# Citar

Cada artículo tiene una clave de cita, como `vaswani2017attention`. Con ella te refieres al artículo mientras escribes, y BibTeX se encarga de la bibliografía. Lanti también puede [crear la bibliografía](#styles) en el estilo que necesites.

## Copiar {#copy}

Selecciona un artículo y haz clic en «Copiar clave de cita» o en «Copiar BibTeX» en sus detalles. Las dos opciones están también en el menú del clic derecho. Si seleccionas varios artículos, los obtienes todos, con las claves separadas por comas, listas para `\cite{}`.

## Exportar todo el proyecto {#export}

«Archivo › Exportar BibTeX…» escribe el proyecto entero en un solo archivo `.bib`. Siempre incluye todos los artículos, estés en la colección que estés.

La línea de comandos hace lo mismo, así que puedes ponerlo en el script que compila tu artículo:

```sh
lanti lib bib -o references.bib
```

## Exportar algunos artículos {#export-some}

Haz clic derecho en un artículo, en varios seleccionados o en una colección, y elige «Exportar»: BibTeX, RIS, CSL JSON o EndNote XML. Al exportar una colección se incluyen las que contiene.

## Omitir campos {#fields}

El BibTeX que copias no lleva el resumen ni la ruta del archivo en tu ordenador. Elige los campos en «Ajustes › General», en «Campos omitidos». En tu biblioteca se conserva todo.

Al exportar, primero ves qué campos tienen los artículos. Los que marques no se escriben en el archivo; los de los ajustes ya aparecen marcados.

En la línea de comandos, indica los campos:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## En tu texto {#write}

**LaTeX**

```tex
El Transformer se basa únicamente en la atención~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
El Transformer se basa únicamente en la atención @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
El Transformer se basa únicamente en la atención [@vaswani2017attention].
```

El aspecto de las citas lo deciden estas herramientas.

## Bibliografías y estilos de cita {#styles}

Lanti también puede escribir las citas y la bibliografía, en [más de 11 000 estilos](/es/docs/styles/). Cópialas y pégalas en Word, LibreOffice, Google Docs o un correo.

No hay complementos para estos programas, así que lo que has pegado no cambia solo. Si escribes en Markdown, Pandoc puede crear el archivo de Word con los mismos estilos `.csl`:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Saltar entre TeX y el PDF {#synctex}

Si escribes en LaTeX, Lanti puede mostrar el artículo que estás escribiendo e ir a la par de tu editor. Compílalo con `-synctex=1`; `latexmk -synctex=1` también sirve.

- **Del PDF al código fuente:** mantén pulsadas ⇧⌘ (Ctrl+Shift) y haz clic, o haz clic derecho y elige «Ir al código fuente TeX». Antes, elige tu editor en «Ajustes › Lector»: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX u otro programa.
- **Del código fuente al PDF:** haz que tu editor ejecute este comando, con sus propias variables para el archivo y la línea:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Claves de cita {#keys}

La clave se crea al añadir un artículo: el apellido del primer autor, el año y la primera palabra significativa del título. Con los nombres y títulos en chino se usa pinyin. Si la clave ya existe, se añade `a` o `b`.

A partir de ahí nunca cambia sola, porque quizá ya la has usado en tu texto.

Para cambiarla, haz clic en la clave de cita en los detalles, escribe otra y pulsa Intro. La carpeta, el nombre del PDF y la clave del BibTeX cambian a la vez. Tu manuscrito tienes que actualizarlo tú.

Una clave puede tener letras, dígitos, `_`, `-` y `.`, y empieza por una letra o un dígito.

## Cambiar los datos {#edit}

Edítalos en los detalles, o abre `ref.bib` en la carpeta del elemento con cualquier editor. Lanti no sustituye tus cambios por lo que encuentra en internet.

En los detalles escribes texto normal, tal como se ve. Lanti añade lo que necesita BibTeX: llaves en las palabras que deben conservar las mayúsculas, como `{BERT}`, y una barra invertida delante de signos como `&` y `%`. Lo que no cambias se queda como estaba escrito.
