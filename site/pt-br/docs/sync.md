# Sincronização e backup

Sua biblioteca é uma pasta, então sincronize-a como faz com seus outros arquivos. O Lanti não tem sincronização própria nem conta.

## Com um serviço de nuvem {#cloud}

Coloque a pasta do projeto no iCloud Drive, no OneDrive, no Dropbox ou em qualquer outro. No outro computador, espere os arquivos chegarem, escolha “Adicionar um projeto…” no menu de projetos e selecione a pasta.

Se você anotar o mesmo artigo em dois computadores ao mesmo tempo, a maioria dos serviços de nuvem guarda duas versões do arquivo. Deixe a sincronização terminar antes de trocar de computador.

## Com o Git {#git}

Fora os PDFs e os arquivos que você mesmo adiciona, tudo o que o Lanti grava é texto. Com uma linha para cada anotação e cada campo do BibTeX, dá para ver de relance o que mudou, e os merges raramente têm conflitos.

Em geral, PDFs de artigos não devem ir para um repositório público. Faça o Git ignorá-los ao criar um projeto:

```sh
lanti lib init --gitignore
```

Se você já tem um projeto, adicione estas linhas ao `.gitignore`:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Quem receber o repositório pode então executar o comando abaixo. Os PDFs que vieram da internet são baixados de novo do mesmo endereço, e o Lanti confere se são os mesmos arquivos:

```sh
lanti lib fetch
```

Os PDFs que você mesmo arrastou não têm endereço, então envie esses de outra forma.

## Compartilhe com outras pessoas {#share}

Compartilhe a pasta ou o repositório Git. Cada anotação diz quem a adicionou, com o nome que está em “Ajustes › Geral”. Se o projeto tiver um [estilo de citação](/pt-br/docs/styles/#project), as citações saem iguais para todos. O Lanti não tem outros recursos de colaboração.

## O que não vai junto {#local}

A página em que você está e o que você já leu são lembrados separadamente em cada computador.

## Backup {#backup}

Basta um backup da pasta do projeto. O Lanti ainda é novo, então não deixe de ter um.
