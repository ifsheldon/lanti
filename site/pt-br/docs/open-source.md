# Feito com código aberto

O Lanti só é possível graças a muitos projetos de código aberto, cujos autores compartilham seu trabalho para que qualquer pessoa possa usá-lo e continuá-lo. Esta página cita os projetos aos quais mais devemos e diz o que cada um faz no Lanti. A todos que escreveram, testaram, traduziram ou consertaram algo neles: obrigado.

## Darkline {#darkline}

O [Darkline](https://github.com/anomalyco/darkline) é o leitor de PDF sobre o qual o Lanti foi feito. Mostrar páginas, destacar, preencher formulários, assinar e reconhecer o texto de digitalizações é, em sua maior parte, trabalho dele. Nós acrescentamos a biblioteca em volta e continuamos trazendo suas melhorias. Obrigado à Anomaly e a todos que contribuíram com o Darkline, por um leitor tão bom e por oferecê-lo a todos.

## Zotero {#zotero}

O [Zotero](https://www.zotero.org) mostra há muitos anos que um gerenciador de referências pode ser livre, aberto e feito para quem pesquisa. Sem ele, o Lanti não existiria:

- O código que busca os dados bibliográficos, e que lê e grava arquivos de referências, foi adaptado do código do Zotero.
- O Lanti Connector, nossa extensão para o navegador, é um [Zotero Connector](https://github.com/zotero/zotero-connectors) modificado.
- A extensão conhece centenas de sites graças aos [translators do Zotero](https://github.com/zotero/translators), que seus muitos autores escreveram e foram consertando conforme esses sites mudavam.
- Quando o Lanti não consegue identificar um PDF sozinho, ele pergunta ao serviço de reconhecimento do Zotero.

Obrigado à equipe do Zotero e a cada autor de um translator. O Lanti é um projeto à parte: não é feito nem endossado pela equipe do Zotero.

## Rune {#rune}

O [Rune](https://github.com/anomalyco/rune) desenha tudo o que você vê no aplicativo: janelas, listas, texto, botões e animações. Graças a ele, um só código gera o aplicativo para macOS, Windows e Linux. O Rune também é da Anomaly, então agradecemos a ela duas vezes.

## Mais projetos dentro do Lanti {#more}

| Projeto | O que faz no Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Lê os arquivos PDF e descobre o que há em cada página |
| [Vello](https://github.com/linebender/vello) | Desenha as páginas, na placa de vídeo ou no processador |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) e [ICU4X](https://github.com/unicode-org/icu4x) | Encontram as fontes e compõem o texto nas escritas do mundo todo |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) e [RTen](https://github.com/robertknight/rten) | Os modelos que reconhecem o texto de digitalizações, e o que os executa |
| [Oxc](https://github.com/oxc-project/oxc) e [PsychoScript](https://github.com/anomalyco/psychoscript) | Executam os scripts dos formulários PDF |
| [RustCrypto](https://github.com/RustCrypto) e [rustls](https://github.com/rustls/rustls) | Assinaturas digitais e conexões seguras |
| [Citation Style Language](https://citationstyles.org), a [comunidade chinesa do Zotero](https://github.com/zotero-chinese/styles) e [citeproc-js](https://github.com/Juris-M/citeproc-js) | Os estilos de citação, e o código que os aplica, adaptado do citeproc-js |
| [SQLite](https://sqlite.org) | Lê sua biblioteca do Zotero na importação e lembra onde você parou de ler |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Converte chinês em pinyin, para a busca e as chaves de citação |
| [Fluent](https://projectfluent.org) | Cuida dos textos do aplicativo em 15 idiomas |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) e [Liberation](https://github.com/liberationfonts/liberation-fonts) | Fontes deste site e do texto que você edita em um PDF |

## E centenas de outros {#everyone}

O Lanti é escrito em [Rust](https://github.com/rust-lang/rust) e usa centenas de outras bibliotecas de código aberto, muitas delas mantidas por uma ou duas pessoas no tempo livre. Não dá para citar todas aqui, mas o aplicativo cita: abra “Sobre o Lanti” e escolha “Agradecimentos”. Cada download também traz as licenças completas.

## Passando adiante {#licence}

O Lanti também tem código aberto, sob a licença [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Você pode usá-lo, ler seu código, modificá-lo e compartilhá-lo. Se compartilhar uma versão modificada, compartilhe o código dela nas mesmas condições.

Se o Lanti é útil para você, parte do agradecimento é dos projetos desta página. Muitos recebem bem relatos de erros, traduções, código ou doações.
