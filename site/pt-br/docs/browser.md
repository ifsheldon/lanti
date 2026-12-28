# Salvar pelo navegador

Abra a página de um artigo no Chrome, no Edge, no Safari ou no Firefox, clique na extensão e confirme para onde ele vai. O artigo entra na biblioteca, e o PDF vem em seguida.

## Instale a extensão {#install}

- **Chrome:** instale-a pela [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** instale-a pelos [Suplementos do Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** ela vem com o Lanti para macOS. Abra o Lanti uma vez e depois marque-a nos ajustes do Safari, em Extensões. É preciso ter o Safari 18.4 ou posterior.

O Chrome e o Edge guardam as extensões novas atrás da peça de quebra-cabeça da barra de ferramentas. Fixe-a por ali para manter o botão à vista.

**Firefox:** a extensão ainda não está na loja. Por enquanto, compile-a a partir do [código-fonte](https://github.com/ifsheldon/lanti/tree/lanti/extension). Você precisa de Node.js, `jq`, `rsync` e `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

O resultado fica em `target/extension/firefox`. Abra `about:debugging`, escolha “Este Firefox”, clique em “Carregar extensão temporária” e escolha `manifest.json` nessa pasta. Depois de reiniciar o Firefox, é preciso carregá-la de novo.

## Salve um artigo {#save}

1. Na página do artigo, clique no botão da extensão.
2. Confira o artigo e a coleção de destino. Se quiser, escolha outra coleção ou adicione etiquetas.
3. Clique em “Salvar” ou aperte Return.

Nada é gravado até você salvar. Esc cancela.

No Chrome e no Edge, na primeira vez que você clica no botão, a extensão pergunta se pode ler as páginas que você visita. Enquanto você não concordar, ela não lê nada.

O artigo vai para o último projeto e a última coleção que você usou no Lanti. Se o Lanti não estiver aberto, a extensão pergunta se deve abri-lo.

Quando um PDF está aberto sozinho no Firefox, tudo isso aparece em uma pequena janela à parte.

## Salve vários de uma vez {#several}

Em uma página de resultados de busca ou no sumário de um periódico, o botão lista os artigos da página. Marque os que você quer. Os que já estão na biblioteca aparecem indicados.

## Artigos que você já tem {#duplicates}

A extensão avisa e deixa você escolher: adicionar ou substituir o PDF, ficar com a versão mais nova, manter os dois, salvar outra cópia ou deixar tudo como está.

## Páginas comuns da web {#pages}

Se a página não tiver nenhum artigo que a extensão consiga ler, escolha “Salvar como página da web” para guardar o título, o endereço e a data. O Lanti não salva capturas de páginas da web.

## Salve sem abrir a janela {#background}

Ative “Permanecer em segundo plano” em “Ajustes › Geral”. Assim você pode salvar pelo navegador mesmo depois de fechar a janela do Lanti. Ele abre quando você inicia a sessão e mostra um ícone na barra de menus ou na bandeja do sistema, por onde você pode encerrá-lo. Em um ambiente Linux que não mostra ícones na bandeja, como o GNOME sem uma extensão para isso, o Lanti continua fechando com a última janela.

## Junto com a extensão do Zotero {#with-zotero}

A extensão do Lanti é baseada na do Zotero e conhece os mesmos sites. As duas usam portas diferentes, então você pode ter ambas instaladas.
