# Benchmarks

Lanti starts 7 times as fast as Zotero, searches more than twice as fast, and uses a quarter of the memory with ten papers open.

## Results {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Start, 500 references | 115 ms | 841 ms |
| Start, 5000 references | 175 ms | 1058 ms |
| Search, 500 references | 33 ms | 79 ms |
| Search, 5000 references | 39 ms | 126 ms |
| Memory, library only, 500 references | 161 MB | 379 MB |
| Memory, library only, 5000 references | 178 MB | 426 MB |
| Memory, with ten PDFs open | 367 MB | 1566 MB |
| Of that, the graphics driver | 72 MB | 101 MB |

Measured on 24 December 2026. Each number is a median: of ten runs for startup and search, of five for memory.

## How we measured {#method}

A development version of Lanti and Zotero 11.0 ran on the same Linux computer with an NVIDIA graphics card, in windows of 1920×1080, with the same references and PDFs, both drawing with the graphics card.

- **Start:** from opening the app to the first reference on screen.
- **Search:** the search itself, to the results on screen. Zotero first waits half a second after you stop typing. We pressed Return, which makes it search at once, so that wait isn’t counted.
- **Memory:** everything the app uses, not counting memory on the graphics card. The graphics driver’s part is the driver’s own files, which every app that draws with the card loads.

## Keep in mind {#caveats}

- Both apps had been opened before. The first start after turning the computer on takes longer, and we didn’t measure it.
- This is one computer. We haven’t measured on macOS or Windows.
- Your numbers will differ with your computer and your library.

The scripts and the full method are public, [in docs/perf in the source](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (in Chinese).
