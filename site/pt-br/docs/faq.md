# Perguntas frequentes

## Existe um instalador? {#download}

Sim, para macOS, Windows e Linux, na [página de download](/pt-br/download/). [Primeiros passos](/pt-br/docs/#install) explica como instalar.

## Custa alguma coisa? {#free}

Não. O Lanti tem código aberto sob a licença AGPL-3.0, e todos os recursos são gratuitos.

## Um artigo não foi reconhecido. E agora? {#not-recognised}

Ele fica marcado como “A completar”. O jeito mais rápido é encontrar o DOI do artigo, digitá-lo no campo DOI do item e clicar em “Tentar de novo”. Se o artigo estiver no arXiv, coloque o endereço dele no campo URL. Você também pode preencher os dados à mão.

## O que significa “Não localizada” em uma anotação? {#unlocated}

Depois que um PDF é substituído, o Lanti procura de novo o texto marcado. Se o texto sumiu, ou aparece mais de uma vez, ele não tenta adivinhar e marca a anotação como “Não localizada”. Ela não é mais desenhada na página, mas continua na lista de anotações.

## Por que aparece que o anexo não está neste computador? {#missing}

Os dados e as anotações vieram, e o PDF não, geralmente porque os PDFs não estão no Git. Os que vieram da internet voltam com `lanti lib fetch`. Os que você mesmo arrastou, copie do outro computador.

## Posso mover ou renomear coisas no gerenciador de arquivos? {#move}

Você pode mover a pasta de um artigo para outra coleção, mas os links para ele vão quebrar. Não mude uma chave de citação renomeando a pasta. O mais seguro é fazer as duas coisas no app, ou com `lanti lib move` e `lanti lib rename`.

## Posso buscar no texto dos meus artigos? {#full-text}

O campo de busca da biblioteca olha só os dados deles. Com um artigo aberto, você pode buscar dentro dele. Para buscar em muitos artigos, execute `lanti grep "palavras" "refs/**/*.pdf"` na pasta do projeto.

## Posso citar no Word? {#word}

Sim, colando. Selecione os artigos, copie a citação ou a bibliografia no estilo de que precisa e cole. Não há plugin para Word, LibreOffice ou Google Docs, então o que você colou não muda sozinho. [Estilos de citação](/pt-br/docs/styles/#bibliography) mostra como fazer. Para LaTeX, Typst e Markdown, veja [Citar](/pt-br/docs/cite/#write).

## Existe um app para celular? {#mobile}

Não. Como a biblioteca é uma pasta comum, você pode abrir os PDFs do seu serviço de nuvem com outro app no celular. Suas anotações não aparecem lá, a menos que você [exporte um PDF com elas](/pt-br/docs/read/#exchange).

## Posso usar junto com o Zotero? {#with-zotero}

Sim. Importar do Zotero não muda nada nele, e os dois apps e suas extensões de navegador não atrapalham um ao outro. Mas eles não se sincronizam entre si.

## E se eu quiser parar de usar? {#leave}

Não há nada para resgatar: seus artigos e os dados deles já são PDFs e BibTeX em uma pasta sua. Para outro gerenciador de referências, exporte um `.bib`.

## Onde relato um problema? {#report}

[No GitHub](https://github.com/ifsheldon/lanti/issues). Muitas vezes o log mostra o que deu errado: “Ajustes › Solução de problemas” diz onde está o arquivo. Dê uma olhada nele antes de compartilhar, pois pode conter nomes de arquivos. Ele guarda os últimos 3 dias, o que você pode mudar ali mesmo.
