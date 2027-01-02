# Ler e anotar

Clique duas vezes em um artigo para abri-lo. O que você adiciona é salvo na hora, e o PDF em si nunca muda.

## A estante de leitura {#shelf}

A estante é a segunda aba. Ela reúne os artigos que você está lendo, com a página em que parou, e depois os novos, que você ainda não abriu. Cada projeto tem uma fileira, e os PDFs que não estão em nenhum projeto têm a deles, no alto. Clique em um artigo para voltar ao ponto em que parou.

![A estante de leitura: uma fileira por projeto, com a página em que cada artigo ficou](/pics/en-shelf-light.webp)

Para o Lanti, você está lendo um artigo a partir do momento em que o abre. Quando terminar, clique nele com o botão direito e escolha “Marcar como lido”, e ele sai da estante.

## Anote {#annotate}

Selecione um trecho e clique em “Realce” na barra de ferramentas. Ou escolha primeiro a ferramenta e depois marque o texto.

- **No texto:** realce, sublinhado, sublinhado ondulado, rasurado
- **Na página:** nota, desenho, retângulo, elipse, linha, seta, caixa de texto
- **Medidas:** comprimento, perímetro, área, contagem. Se a página estiver desenhada em escala, escolha antes “Definir escala…”

Clique em uma anotação para mudar a cor, escrever um comentário ou apagá-la. “Outra cor…” permite criar a sua. Arraste uma ponta de um realce para incluir mais ou menos texto, ou o canto de uma forma para mudar o tamanho dela. ⌘Z (Ctrl+Z) desfaz.

![Um artigo aberto para leitura, com uma frase realçada](/pics/en-read1-light.webp)

“Visualizar › Barra lateral › Notas” abre à direita uma lista de todas as anotações por página, incluindo as adicionadas por agentes de IA. Quando há mais de um nome nelas, você pode mostrar só as de um.

“Visualizar › Barra lateral › Marcações” mostra todas em uma tabela abaixo da página, com os valores das medidas. Você pode ordenar, filtrar, marcar cada uma como aceita ou rejeitada e exportar tudo como CSV ou PDF.

As anotações ficam ao lado do artigo, em `annotation.jsonc`. O formato está descrito em [A pasta do projeto](/pt-br/docs/files/#annotations).

## Livros {#books}

Livros EPUB abrem na mesma janela, com a mesma estante de leitura, a mesma barra lateral e a mesma busca. Clique em “Aa” na barra de ferramentas para ajustar o tamanho do texto, a fonte e as margens.

Você pode realçar, sublinhar, rasurar e adicionar notas. Suas anotações continuam junto das palavras quando as páginas mudam. “Arquivo › Exportar › PDF com anotações…” salva o livro como PDF, com suas anotações nas páginas.

Desenhar e medir só funciona em PDFs. Texto vertical ainda não é compatível, e as fórmulas são escritas em uma linha.

## Anotações que já estão no PDF {#own}

O que outras pessoas marcaram em um PDF aparece normalmente, mas não pode ser alterado. Para trabalhar nessas anotações, aperte ⇧⌘P (Ctrl+Shift+P) para abrir “Todos os comandos” e execute “Copiar as anotações do próprio PDF para a biblioteca”.

## Troque anotações com outros programas de PDF {#exchange}

- **Para pessoas:** “Arquivo › Exportar › PDF com anotações…” cria um novo PDF com suas anotações desenhadas nas páginas. Qualquer leitor as mostra.
- **Para outros programas:** “Arquivo › Exportar › Anotações (XFDF)…”. O XFDF é um formato padrão para anotações, e muitos programas de PDF conseguem importá-lo.
- **Para trazer anotações:** “Arquivo › Importar anotações…” e depois um arquivo XFDF ou um PDF. Você também pode soltar um arquivo `.xfdf` sobre um artigo.

As anotações que você já tem são ignoradas, nunca duplicadas, e suas próprias alterações são mantidas.

## Veja uma referência sem sair da página {#preview}

Pare o ponteiro sobre uma citação, ou sobre um link para uma figura, tabela, equação ou seção, e o Lanti mostra o conteúdo ali mesmo. Uma citação mostra a entrada correspondente na lista de referências. Clique no link para ir até lá.

Isso funciona em PDFs e EPUBs que têm esses links. Se um artigo não tiver nenhum, nada aparece.

## Visualização dividida e janelas {#windows}

- Arraste uma aba para o lado esquerdo ou direito da página para ver dois artigos lado a lado.
- Para ver um só artigo dos dois lados, aperte ⌥⌘N (Alt+Shift+N) e escolha “Este documento”. Clique com o botão direito em uma citação ou em um link para uma figura e escolha “Abrir em visualização dividida” para vê-la do outro lado.
- Arraste uma aba para fora da janela para dar a ela uma janela própria. Um artigo aberto em duas janelas mostra as mesmas anotações em ambas. Você também pode clicar com o botão direito na aba e escolher “Mover para nova janela”.
- As abas podem ficar em cima, embaixo, à esquerda ou à direita, e a barra de ferramentas, acima ou abaixo da página. Clique com o botão direito em uma parte vazia de qualquer uma delas para escolher.
- Com muitas abas abertas, aperte ⇧⌘A (Ctrl+Shift+O) para pesquisá-las.

## Cores das páginas {#colours}

“Visualizar”, na barra de ferramentas, muda as cores do papel e do texto: original, escuro, preto, neve, sépia ou as suas próprias. Com “Seguir o app”, as páginas ficam escuras enquanto o app estiver escuro. Isso vale só para a leitura. O arquivo fica como está, e a impressão e a exportação usam as cores originais.

As fotos mantêm as cores nas páginas escuras. Para escurecê-las também, desative “Manter as cores das imagens em páginas escuras” em “Ajustes › Leitor”.

“Visualizar › Modo de leitura” recompõe o texto em uma única coluna, o que ajuda em janelas estreitas.

## Artigos digitalizados {#ocr}

Quando você abre um artigo digitalizado, o Lanti reconhece o texto sozinho, para que você possa selecionar, buscar e realçar. Tudo acontece no seu computador. No Windows e no Linux, um modelo de 31 MB é baixado na primeira vez.

No caso de um artigo da biblioteca, o texto fica guardado na pasta dele e não precisa ser reconhecido de novo, nem neste computador nem em outro com que você sincronize.

Para decidir quando o texto é reconhecido, desative “Reconhecimento automático de texto” nos Ajustes e use “Ferramentas › Reconhecer todas as páginas”. “Arquivo › Salvar PDF pesquisável…” salva uma cópia que contém o texto, para que outros apps também possam buscar nela.

## Edite PDFs {#edit}

O Lanti também é um editor de PDF completo: altere textos e tabelas, adicione imagens, assine, preencha formulários, aplique tarjas, recorte, adicione e remova páginas.

- **Artigos da biblioteca:** clique em “Editar” na barra de ferramentas. Suas alterações são salvas em uma cópia, na pasta `assets/` do artigo, a menos que você escolha outro lugar. O PDF original não muda.
- **Outros PDFs:** edite e salve diretamente.
- **Uma versão mais nova de um PDF:** “Páginas › Substituir páginas…” coloca as páginas dela no lugar das antigas e mantém o que você anotou nelas.
- **Comparar duas versões:** “Visualizar › Comparar › Sobrepor com…” põe uma sobre a outra. O que só existe na antiga aparece em vermelho; o que só existe na nova, em azul.
- **Texto que não aparece:** “Ferramentas › Inspecionar › Mostrar texto oculto” lista as palavras que estão no arquivo, mas não aparecem nas páginas.
