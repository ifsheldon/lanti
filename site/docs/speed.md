# Benchmarks

Lanti starts 10 times as fast as Zotero, searches nearly twice as fast, and uses a quarter of the memory with ten papers open.

## Results {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Start, 500 references | 86 ms | 876 ms |
| Start, 5000 references | 159 ms | 1052 ms |
| Search, 500 references | 41 ms | 79 ms |
| Search, 5000 references | 42 ms | 106 ms |
| Memory, library only, 500 references | 172 MB | 382 MB |
| Memory, library only, 5000 references | 187 MB | 430 MB |
| Memory, with ten PDFs open | 372 MB | 1536 MB |

Measured on 22 December 2026. Each number is a median: of ten runs for startup and search, of five for memory.

## How we measured {#method}

A development version of Lanti and Zotero 11.0 ran on the same Linux computer with an NVIDIA graphics card, in windows of 1920×1080, with the same references and PDFs, both drawing with the graphics card.

- **Start:** from opening the app to the first reference on screen.
- **Search:** the search itself, to the results on screen. Zotero first waits half a second after you stop typing. We pressed Return, which makes it search at once, so that wait isn’t counted.
- **Memory:** everything the app uses, not counting memory on the graphics card.

## Keep in mind {#caveats}

- Both apps had been opened before. The first start after turning the computer on takes longer, and we didn’t measure it.
- This is one computer. We haven’t measured on macOS or Windows.
- Your numbers will differ with your computer and your library.

The scripts and the full method are public, [in docs/perf in the source](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (in Chinese).
