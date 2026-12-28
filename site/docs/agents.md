# Working with agents

Lanti comes with a `lanti` command that agents such as Codex and Claude Code use to find papers, read them and highlight passages. What they add shows up on the paper you have open right away, with their name on it.

Lanti has no AI of its own and never sends your papers to a model. Whether an agent sends what it reads to its provider depends on the agent you use.

## Set up {#setup}

Under “Settings › General”, “Command line and agents” installs two things:

- **The `lanti` command.** On macOS you install and remove it here. On Linux and Windows it’s installed with the app.
- **The skill for agents.** Instructions that tell an agent how to use Lanti. They go in `~/.claude/skills` (Claude Code) and `~/.agents/skills` (Codex and others), and are updated with the app.

Lanti also asks about them the first time you open it. To install the skill from the command line:

```sh
lanti skill install
```

If your agent doesn’t support skills, have it run `lanti --help`.

## Try it {#try}

Open your agent in the project folder and ask in plain words:

- “Add 1706.03762 from arXiv to the transformers collection.”
- “Which papers on reinforcement learning since 2020 do I have?”
- “Read @vaswani2017attention, highlight where it talks about training cost and add a comment.”
- “Check every citation in draft.tex. Does the paper really say that?”
- “Sort the papers I haven’t read into collections by topic.”
- “Make a bibliography in APA of the papers cited in draft.md.”

## Highlight a sentence {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "core claim" --by Claude
```

- After `@` comes the citation key.
- `--quote` is text from the paper. Lanti finds where it is. If it isn’t there, or is there more than once, you get an error and nothing is written.
- `--page` is optional. Without it, the whole paper is searched.
- `--by` is the agent’s name, so that you can tell its annotations from yours.
- `--kind` can also be `underline`, `squiggly`, `strikeout` or `note` (which needs `--comment`), and `--color` changes the colour.

List all annotations on a paper:

```sh
lanti annotations @vaswani2017attention
```

Each has an ID in that list. Use it to change one or delete it:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "supports section 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Make a bibliography {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

The first command writes a bibliography of the papers you name, or of the whole project if you name none. Without `--style` it uses the project’s style, or else APA. The second finds a [style](/docs/styles/) by its name.

## Read and write the files {#files}

`lanti lib tag` tags papers, takes tags off and renames them, and `lanti lib file edit` changes the details in a `ref.bib`. There’s no command for writing notes: agents edit the files in the [project folder](/docs/files/) directly, then run `lanti lib check` to make sure all is well.

## What agents can’t break {#safety}

- `lanti` commands never change a paper’s PDF. Edits go to a copy, and an output can’t replace the files Lanti keeps with a paper.
- Commands that change your library take `--dry-run`, which only says what would happen.
- With the project in Git, you can see everything an agent changed, and go back.
