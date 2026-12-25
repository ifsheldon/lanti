# La carpeta del proyecto

Un proyecto es una carpeta normal, y sus archivos son la biblioteca misma. No hay ninguna base de datos escondida en otro sitio. Edítalos en un editor, procésalos con scripts o deja que un agente los cambie, y Lanti muestra el resultado al momento.

## Cómo es {#layout}

```
my-research/
  lanti.toml                      identifica el proyecto y guarda sus ajustes
  refs/                           aquí están los artículos
    transformers/                 una colección
      vaswani2017attention/       un artículo, con su clave de cita por nombre
        vaswani2017attention.pdf
        ref.bib                   sus datos
        metadata.toml             etiquetas y cuándo se añadió
        lock.toml                 de dónde salió el PDF y su suma de verificación
        annotation.jsonc          anotaciones
        assets/                   notas, diapositivas, vídeos
    course/week1/                 otra colección
      vaswani2017attention/
        link.toml                 un enlace al artículo de arriba
```

Tu manuscrito y tu código también pueden estar en la carpeta del proyecto. Lanti solo se ocupa de `refs/`.

## Cada archivo {#each}

| Archivo | Qué contiene | ¿Puedo editarlo? |
|---|---|---|
| `KEY.pdf` | El artículo | Mejor no: las anotaciones dejarían de estar en su sitio |
| `ref.bib` | Una entrada de BibTeX | Sí |
| `metadata.toml` | Etiquetas y cuándo se añadió | Sí |
| `annotation.jsonc` | Anotaciones | Sí |
| `KEY.pdf.ocr.json` | Texto reconocido en un documento escaneado | Lo escribe Lanti |
| `assets/` | Cualquier otra cosa sobre el artículo | Sí, pon lo que quieras |
| `lock.toml` | La dirección de descarga y la suma de verificación de cada PDF | Lo escribe Lanti |
| `link.toml` | Apunta a un elemento de otra colección | Lo escribe Lanti |

Después de editar, comprueba que todo se sigue leyendo bien:

```sh
lanti lib check
```

Cambia las claves de cita en la app o con `lanti lib rename`, no renombrando la carpeta: la clave está escrita en varios de los archivos.

## Datos {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Hay una sola entrada por archivo, y su clave es el nombre de la carpeta. Escribe tal cual las letras con tilde y los caracteres chinos.

## Etiquetas {#metadata}

```toml
tags = ["nlp", "leer a fondo"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` es opcional. Los archivos de `assets/` que figuran ahí también reciben una suma de verificación en `lock.toml`.

## Anotaciones {#annotations}

Cada anotación ocupa su propia línea, así que Git muestra cuál se añadió o cambió.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "idea central", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` es el texto marcado; `comment`, su comentario, y `by`, quién la añadió.
- Las posiciones, como `quads`, usan las coordenadas propias del PDF. Para añadir una anotación es más fácil usar [`lanti annotate`](/es/docs/agents/#annotate), que calcula la posición por ti.
- Puedes escribir comentarios con `//`. Los que ocupan una línea entera se conservan.

Para ver el formato completo de cualquiera de estos archivos, ejecuta, por ejemplo:

```sh
lanti schema annotation.jsonc
```

## Lo que no está en el proyecto {#outside}

La página por la que vas, lo que has leído, la disposición de ventanas y listas y tus ajustes se guardan solo en este ordenador, fuera del proyecto. Si se pierden, tus artículos y anotaciones siguen ahí.

| Sistema | Ajustes | Lo demás | Registro |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | la misma carpeta | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` en la carpeta anterior |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` en la carpeta anterior |

Para ver dónde están en tu ordenador, ejecuta:

```sh
lanti paths
```

- **Los ajustes** están en `settings.toml`. Ahí aparecen todos, con su valor predeterminado y un comentario, incluidos algunos que la ventana de Ajustes no muestra. Edítalo y verás el cambio al volver a la ventana de Lanti.
- **El registro** guarda los últimos 3 días. Puedes cambiarlo en «Ajustes › Solución de problemas».
