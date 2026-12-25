# Testes de desempenho

O Lanti abre 7 vezes mais rápido que o Zotero, busca em menos da metade do tempo e usa um quarto da memória com dez artigos abertos.

## Resultados {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Abertura, 500 referências | 115 ms | 841 ms |
| Abertura, 5000 referências | 175 ms | 1058 ms |
| Busca, 500 referências | 33 ms | 79 ms |
| Busca, 5000 referências | 39 ms | 126 ms |
| Memória, só a biblioteca, 500 referências | 161 MB | 379 MB |
| Memória, só a biblioteca, 5000 referências | 178 MB | 426 MB |
| Memória, com dez PDFs abertos | 367 MB | 1566 MB |
| Desse total, o driver de vídeo | 72 MB | 101 MB |

Medições de 24 de dezembro de 2026. Cada número é uma mediana: de dez execuções para a abertura e a busca, de cinco para a memória.

## Como medimos {#method}

Uma versão de desenvolvimento do Lanti e o Zotero 11.0 rodaram no mesmo computador Linux com uma placa de vídeo NVIDIA, em janelas de 1920×1080, com as mesmas referências e os mesmos PDFs, ambos desenhando com a placa de vídeo.

- **Abertura:** do momento em que o app é aberto até a primeira referência aparecer na tela.
- **Busca:** a busca em si, até os resultados aparecerem na tela. O Zotero espera meio segundo depois que você para de digitar. Nós apertamos Return, que o faz buscar na hora, então essa espera não é contada.
- **Memória:** tudo o que o app usa, sem contar a memória da placa de vídeo. A parte do driver de vídeo são os arquivos do próprio driver, que todo app que desenha com a placa carrega.

## Leve em conta {#caveats}

- Os dois apps já tinham sido abertos antes. A primeira abertura depois de ligar o computador demora mais, e não a medimos.
- Este é um único computador. Não medimos no macOS nem no Windows.
- Seus números vão variar conforme o computador e a biblioteca.

Os scripts e o método completo são públicos, [em docs/perf no código-fonte](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (em chinês).
