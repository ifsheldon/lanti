# Primeiros passos

O Lanti ajuda você a reunir, ler e citar artigos. Esta página mostra como instalá-lo, adicionar o primeiro artigo, realçar uma frase e citar o artigo no seu próprio texto.

## Instalar {#install}

Baixe o Lanti na [página de download](/pt-br/download/).

- **macOS:** abra o `.dmg` e arraste o Lanti para Aplicativos. É preciso ter um Mac com Apple Silicon e macOS 13 ou posterior.
- **Windows:** execute o instalador. Ele ainda não é assinado, por isso o Windows mostra um aviso: clique em “Mais informações” e depois em “Executar assim mesmo”. Depois de instalado, o Explorador de Arquivos mostra a primeira página dos PDFs e a pré-visualização.
- **Linux:** execute o comando abaixo, ou baixe um pacote e instale-o com `sudo apt install ./ARQUIVO.deb` ou `sudo dnf install ./ARQUIVO.rpm`. É preciso ter Ubuntu 22.04, Debian 12, Fedora 35 ou posterior.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

No macOS, no Windows e quando instalado com esse comando, o Lanti se atualiza sozinho. Com um pacote do Linux, ele avisa quando há uma nova versão, e você a baixa.

No Windows, você também pode instalá-lo executando isto no PowerShell:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Para dar uma olhada antes, [teste no navegador](/try/), sem instalar nada. A versão de teste tem um conto e um artigo, não permite adicionar os seus, e o navegador precisa ter suporte a WebGPU.

## Só a linha de comando {#cli-only}

O app vem com o comando `lanti`. Onde você não precisa do app, em um servidor, por exemplo, dá para instalar só o comando.

No macOS e no Linux, execute isto em um terminal:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

No Windows, execute isto no PowerShell:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Não é preciso ser administrador. O Mac precisa ter Apple Silicon; no Linux, qualquer distribuição serve. Para atualizar depois, execute `lanti update`.

No macOS e no Linux, o comando fica em `~/.local/bin`. Se o terminal não encontrar `lanti`, adicione essa pasta ao seu `PATH`.

## Compilar você mesmo {#build}

Instale o Rust com o [rustup](https://rustup.rs) e, no Linux, também `libxkbcommon-dev`. Depois execute:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

A última linha abre o app. O comando é `lanti`, na mesma pasta.

## Ao abrir pela primeira vez {#first-launch}

O Lanti faz algumas perguntas. Você pode ir apertando Return até o fim e mudar tudo depois nos Ajustes:

1. **Como chamar você.** Seu nome fica nas anotações que você adiciona, para diferenciá-las das adicionadas por um agente de IA. Pode deixar em branco.
2. **O visual.** Idioma, modo claro ou escuro e uma cor.
3. **Onde fica a biblioteca.** Em uma pasta `Lanti` dentro de Documentos, a menos que você escolha outra. Se a pasta escolhida já tiver uma biblioteca, o Lanti usa essa. Aqui ele também pergunta se deve reconhecer PDFs automaticamente, o que [envia as primeiras páginas ao serviço do Zotero](/pt-br/docs/privacy/).
4. **Sua biblioteca do Zotero**, se houver uma neste computador: [copie-a para o Lanti](/pt-br/docs/zotero/) agora, ou pule esta etapa e faça isso depois pelo menu Arquivo.
5. **A integração com o computador.** Se o Lanti deve abrir PDFs e arquivos `.bib` e `.ris`, se deve instalar o comando `lanti` e as instruções para agentes e, no macOS, se deve permanecer em segundo plano.

## Adicione o primeiro artigo {#first-paper}

Qualquer uma destas formas serve:

- Arraste um PDF para a janela.
- Copie um DOI, um ID do arXiv ou o endereço de um artigo e cole na biblioteca.
- Clique em “Adicionar…” na barra de ferramentas e digite.

O Lanti busca para você o título, os autores, o ano e os outros dados. Um artigo adicionado do arXiv já vem com o PDF.

Não tem nenhum artigo à mão? Uma biblioteca vazia oferece “Experimentar com um artigo de exemplo”.

![A biblioteca: coleções e etiquetas à esquerda, os artigos no meio e os detalhes do artigo selecionado à direita](/pics/en-lib-light.webp)

## Leia e realce {#read}

Clique duas vezes em um artigo para abri-lo. Selecione uma frase e clique em “Realce” na barra de ferramentas. O realce é salvo na hora, e o PDF em si não muda.

Quando abrir o artigo de novo, você volta ao ponto em que parou. Os artigos que você está lendo ficam na [estante de leitura](/pt-br/docs/read/#shelf).

## Cite {#cite}

De volta à biblioteca, selecione o artigo, clique em “Copiar BibTeX” ou “Copiar chave de citação” nos detalhes, à direita, e cole no seu texto. Para o Word, clique com o botão direito no artigo e escolha “Copiar como › Bibliografia”: o que você cola é uma referência já formatada. Para obter o projeto inteiro de uma vez, escolha “Arquivo › Exportar BibTeX…”. Saiba mais em [Citar](/pt-br/docs/cite/) e em [Estilos de citação](/pt-br/docs/styles/).

## O que ver depois {#next}

- Se você vem do Zotero: [Migrar do Zotero](/pt-br/docs/zotero/)
- Para salvar artigos com um clique: [Salvar pelo navegador](/pt-br/docs/browser/)
- Para ter a ajuda do Codex ou do Claude: [Trabalhar com agentes de IA](/pt-br/docs/agents/)
- Para usar vários computadores: [Sincronização e backup](/pt-br/docs/sync/)
