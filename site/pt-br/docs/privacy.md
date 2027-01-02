# Privacidade e rede

Seus artigos, anotações e notas ficam no seu próprio computador. Não há conta, e o Lanti não coleta dados de uso.

## Quando o Lanti acessa a internet {#network}

| Quando | O que é enviado | Para |
|---|---|---|
| Você adiciona um PDF que o Lanti não consegue identificar sozinho: arrastado, a partir do endereço ou salvo pelo navegador | O nome do arquivo, os dados incorporados, e o texto e a disposição das 5 primeiras páginas | O serviço de reconhecimento do Zotero |
| Você adiciona um artigo por DOI, ID do arXiv ou ISBN, ou um PDF ou EPUB foi identificado | Esse identificador | doi.org, arXiv ou catálogos de bibliotecas |
| Você adiciona um artigo do arXiv ou a partir de um endereço | Um pedido do PDF | O site que o tem |
| Você adiciona um estilo de citação a partir de um endereço | Um pedido do estilo | O site que o tem |
| Uma vez por dia, para procurar uma nova versão | A versão que você tem | GitHub |
| Você reconhece pela primeira vez o texto de um PDF digitalizado (Windows e Linux) | Um pedido do modelo de reconhecimento, nada do seu arquivo | O servidor do Darkline |
| Você assina um PDF com um provedor na nuvem ou com um carimbo de tempo | Um hash para assinar e, na nuvem, seus dados de acesso; nada do conteúdo do PDF | O provedor que você escolheu |
| Você ativa “Verificar a Lista Confiável da UE” em Ajustes ou atualiza a lista | Um pedido das listas | A Comissão Europeia e os Estados-membros da UE |

Os PDFs do arXiv trazem o número impresso na primeira página. Esse número basta, então nada do conteúdo deles é enviado. O reconhecimento de texto em PDFs digitalizados acontece inteiramente no seu computador.

## Como desativar {#switches}

Há quatro opções em “Ajustes › Geral”, na seção “Rede”:

- **Reconhecer PDFs soltos automaticamente.** Vale também para PDFs que vêm de um endereço ou do navegador. Com a opção desativada, os artigos que não puderem ser identificados no seu computador são marcados como “A completar”, para você preencher.
- **Buscar dados bibliográficos.** Com a opção desativada, um artigo adicionado pelo identificador fica só com ele.
- **Baixar os PDFs dos artigos.** Com a opção desativada, você mesmo arrasta os PDFs. Se você colar o endereço de um PDF, ele é baixado mesmo assim.
- **Verificar atualizações automaticamente.** Com a opção desativada, isso só acontece quando você escolhe “Verificar atualizações”.

Uma nova versão é baixada sozinha e instalada quando você encerra o app. Para que o Lanti pergunte antes, desative “Baixar atualizações automaticamente” em “Atualizações”.

Uma versão que você mesmo compilou não procura atualizações e não tem a última dessas quatro opções.

## A linha de comando {#cli}

Essas opções não valem para os comandos `lanti` que você ou um agente de IA executa. Os que acessam a internet são principalmente `lib add`, `lib complete`, `lib fetch` e `update`.

## A extensão do navegador {#extension}

A extensão não nos envia nada. Ela não tem conta, estatísticas nem anúncios, e não salva nada nos servidores do Zotero. No Chrome e no Edge, ela pergunta antes de ler qualquer coisa.

- **Nas páginas que você abre**, ela verifica, dentro do navegador, se há um artigo para salvar, para que o botão possa indicar isso. O resultado fica no navegador.
- **Quando você clica no botão**, ela lê aquela página: os dados do artigo, o endereço e o título da página e o PDF ou EPUB. Ela os entrega ao Lanti no mesmo computador, e a mais ninguém.
- **Para buscar os dados de um artigo**, ela acessa o próprio site, doi.org, arXiv ou catálogos de bibliotecas.
- **Os cookies** são usados só para ler os dados do artigo e obter o PDF ou EPUB no site em que você já entrou na conta, como o navegador faria. Eles não são guardados nem entregues ao Lanti.
- **Se você lê pelo proxy da sua biblioteca**, ela lembra o endereço do proxy e os sites que você abre por ele. Isso fica no navegador; você pode mudar ou desativar nas configurações da extensão.

Não vendemos esses dados, não os repassamos e não os usamos para nada além de salvar os artigos que você escolhe. O uso de dados pela extensão segue a Política de Dados do Usuário da Chrome Web Store, incluindo os requisitos de Uso Limitado.

Só programas do seu computador conseguem acessar a porta em que o Lanti escuta. Páginas da web não podem usá-la.

## Agentes de IA {#agents}

O Lanti não chama nenhum modelo de IA. Se você pedir a um agente que leia um artigo, o conteúdo pode ou não ir para o provedor dele: isso depende do agente.

## Este site {#site}

Ele não tem ferramentas de análise de acesso e não carrega fontes nem scripts de outros lugares. A versão de teste on-line baixa um artigo de exemplo do arXiv.
