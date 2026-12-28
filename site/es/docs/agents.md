# Trabajar con agentes de IA

Lanti incluye el comando `lanti`, con el que agentes como Codex y Claude Code buscan artículos, los leen y resaltan pasajes. Lo que añaden aparece al momento en el artículo que tienes abierto, con su nombre.

Lanti no lleva IA propia y nunca envía tus artículos a un modelo. Que un agente envíe a su proveedor lo que lee depende del agente que uses.

## Preparación {#setup}

En «Ajustes › General», el apartado «Línea de comandos y agentes de IA» instala dos cosas:

- **El comando `lanti`.** En macOS se instala y se quita desde aquí. En Linux y Windows se instala con la app.
- **La skill para agentes.** Son instrucciones que explican a un agente cómo usar Lanti. Se guardan en `~/.claude/skills` (Claude Code) y `~/.agents/skills` (Codex y otros), y se actualizan con la app.

Lanti también te pregunta por ellas la primera vez que lo abres. Para instalar la skill desde la línea de comandos:

```sh
lanti skill install
```

Si tu agente no admite skills, haz que ejecute `lanti --help`.

## Pruébalo {#try}

Abre tu agente en la carpeta del proyecto y pídele las cosas con tus palabras:

- «Añade 1706.03762 de arXiv a la colección transformers.»
- «¿Qué artículos tengo sobre aprendizaje por refuerzo desde 2020?»
- «Lee @vaswani2017attention, resalta dónde habla del coste de entrenamiento y añade un comentario.»
- «Revisa todas las citas de draft.tex. ¿De verdad dice eso el artículo?»
- «Ordena en colecciones por tema los artículos que no he leído.»
- «Haz una bibliografía en APA con los artículos citados en draft.md.»

## Resaltar una frase {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "idea central" --by Claude
```

- Después de `@` va la clave de cita.
- `--quote` es un texto del artículo. Lanti encuentra dónde está. Si no aparece, o aparece más de una vez, da un error y no se escribe nada.
- `--page` es opcional. Si no lo pones, se busca en todo el artículo.
- `--by` es el nombre del agente, para que distingas sus anotaciones de las tuyas.
- `--kind` también puede ser `underline`, `squiggly`, `strikeout` o `note` (que necesita `--comment`), y `--color` cambia el color.

Para ver todas las anotaciones de un artículo:

```sh
lanti annotations @vaswani2017attention
```

Cada una tiene un ID en esa lista. Úsalo para cambiarla o eliminarla:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "apoya la sección 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Hacer una bibliografía {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

El primer comando escribe la bibliografía de los artículos que indiques, o de todo el proyecto si no indicas ninguno. Sin `--style` usa el estilo del proyecto y, si no tiene, APA. El segundo busca un [estilo](/es/docs/styles/) por su nombre.

## Leer y escribir los archivos {#files}

`lanti lib tag` etiqueta artículos, les quita etiquetas y las renombra, y `lanti lib file edit` cambia los datos de un `ref.bib`. No hay ningún comando para escribir notas: los agentes editan directamente los archivos de la [carpeta del proyecto](/es/docs/files/) y luego ejecutan `lanti lib check` para comprobar que todo está bien.

## Lo que un agente no puede estropear {#safety}

- Los comandos de `lanti` nunca cambian el PDF de un artículo. Las ediciones van a una copia, y ningún resultado puede sustituir los archivos que Lanti guarda junto a un artículo.
- Los comandos que cambian tu biblioteca aceptan `--dry-run`, que solo dice qué pasaría.
- Si el proyecto está en Git, puedes ver todo lo que cambió un agente y volver atrás.
