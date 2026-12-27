// Regenerates the app icon's files from the SVGs beside this script: png/icon-<N>.png (Linux's
// hicolor icons and window icon, About, the browser build's favicon), icon.icns (with macOS's
// iconutil), icon.ico (Windows: the executable and the installer), png/apple-touch-icon.png and
// png/icon-maskable-<N>.png (the browser build's home-screen icons). The mark is an open book in ink on warm paper, an orchid (the name's first
// character) left blank in its pages, the middle leaf being the gutter: one path, the leaves really
// cut out. icon.svg, the mark on the top-lit tile with macOS's shadow under it, is drawn at 64 px
// and up; icon-small.svg, three thicker leaves instead of four, the pages' sides on whole pixels at
// 16 and 32, on the tile flat, below that; icon-win.svg is that filling the square (Windows);
// icon-bleed.svg is icon.svg's paper edge to edge (iOS masks the square itself)
// and icon-mono.svg the mark alone (the start screen).
// AppIcon.icon/ is the layered Icon Composer source compiled by scripts/bundle-macos.sh via
// actool into Assets.car for macOS 26+ Light, Dark, Clear and Tinted icons; favicon.svg is the
// browser tab favicon switching between paper and dark ink via prefers-color-scheme.
// Every build takes its icon from these files. On a Mac: bun install && bun run generate.ts, then
// commit what changed.
import { Resvg } from "@resvg/resvg-js"
import { mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { deflateSync } from "node:zlib"

const dir = import.meta.dirname
const SIZES = [16, 20, 24, 32, 36, 48, 64, 128, 192, 256, 512, 1024]

/** The SVG drawn for size px: the thin leaves and the shadow blur below 64 px. */
const source = (size: number) => (size < 64 ? "icon-small.svg" : "icon.svg")
const render = async (file: string, size: number) => new Resvg(await Bun.file(join(dir, file)).text(), { fitTo: { mode: "width", value: size } }).render().asPng()
const png = new Map<number, Uint8Array>()
mkdirSync(join(dir, "png"), { recursive: true })
for (const size of SIZES) {
  png.set(size, await render(source(size), size))
  await Bun.write(join(dir, "png", `icon-${size}.png`), png.get(size)!)
}

// macOS: 16 to 512 px at 1x and 2x, as iconutil names them (Deadbolt's and Knife's .icns).
const writeIcns = async (images: Map<number, Uint8Array>, outFile: string) => {
  const scratch = mkdtempSync(join(tmpdir(), "icon-"))
  const set = join(scratch, "icon.iconset")
  mkdirSync(set)
  for (const size of [16, 32, 128, 256, 512]) {
    await Bun.write(join(set, `icon_${size}x${size}.png`), images.get(size)!)
    await Bun.write(join(set, `icon_${size}x${size}@2x.png`), images.get(size * 2)!)
  }
  const iconutil = Bun.spawnSync(["/usr/bin/iconutil", "-c", "icns", set, "-o", join(dir, outFile)], { stderr: "pipe" })
  rmSync(scratch, { recursive: true })
  if (iconutil.exitCode !== 0) throw new Error(`iconutil (macOS) could not make ${outFile}: ${iconutil.stderr}`)
}
await writeIcns(png, "icon.icns")
// macOS PDF document icon (CFBundleTypeIconFile in scripts/bundle-macos.sh).
const pdfDoc = new Map<number, Uint8Array>()
for (const size of [16, 32, 64, 128, 256, 512, 1024]) pdfDoc.set(size, await render("pdf-doc.svg", size))
await writeIcns(pdfDoc, "pdf-doc.icns")

// The mark alone for the menu bar and Windows' tray, 22 points at twice the size, in a margin as
// the system's own icons keep: only its shape counts, the system colours it (library/resident.rs).
const mark = (await Bun.file(join(dir, "icon-mono.svg")).text()).replace('viewBox="0 0 1024 1024"', 'viewBox="-40 -40 1104 1104"')
await Bun.write(join(dir, "png", "tray-44.png"), new Resvg(mark, { fitTo: { mode: "width", value: 44 } }).render().asPng())

// Windows: 16 to 256 px, each a PNG, which Windows Vista and later read in an .ico. 20, 24 and 36
// are small icons and the taskbar at 125, 100 and 150 %, 48 the taskbar at 200 %: drawn for
// those sizes, Windows doesn't shrink the 32 or 64 (soft, the leaves smeared). Windows
// draws no tile of its own and keeps no margin, so the tile fills the square, flat (icon-win.svg).
const sizes = [16, 20, 24, 32, 36, 48, 64, 128, 256]
const win = new Map<number, Uint8Array>()
for (const size of sizes) win.set(size, await render("icon-win.svg", size))
const header = new DataView(new ArrayBuffer(6 + 16 * sizes.length))
header.setUint16(2, 1, true)
header.setUint16(4, sizes.length, true)
let offset = header.byteLength
sizes.forEach((size, i) => {
  const at = 6 + 16 * i, bytes = win.get(size)!
  header.setUint8(at, size % 256)
  header.setUint8(at + 1, size % 256)
  header.setUint16(at + 4, 1, true)
  header.setUint16(at + 6, 32, true)
  header.setUint32(at + 8, bytes.length, true)
  header.setUint32(at + 12, offset, true)
  offset += bytes.length
})
const writeIco = async (svgFile: string, outFile: string) => {
  const imgs = new Map<number, Uint8Array>()
  for (const size of sizes) imgs.set(size, await render(svgFile, size))
  const hdr = new DataView(new ArrayBuffer(6 + 16 * sizes.length))
  hdr.setUint16(2, 1, true)
  hdr.setUint16(4, sizes.length, true)
  let off = hdr.byteLength
  sizes.forEach((size, i) => {
    const at = 6 + 16 * i, bytes = imgs.get(size)!
    hdr.setUint8(at, size % 256)
    hdr.setUint8(at + 1, size % 256)
    hdr.setUint16(at + 4, 1, true)
    hdr.setUint16(at + 6, 32, true)
    hdr.setUint32(at + 8, bytes.length, true)
    hdr.setUint32(at + 12, off, true)
    off += bytes.length
  })
  await Bun.write(join(dir, outFile), new Blob([hdr.buffer, ...sizes.map(size => imgs.get(size)!)]))
}
await Bun.write(join(dir, "icon.ico"), new Blob([header.buffer, ...sizes.map(size => win.get(size)!)]))
// Windows fallback PDF document icon (resource 2 in apps/desktop/build.rs, ProgID DefaultIcon).
await writeIco("pdf-doc.svg", "pdf-doc.ico")
const svg = (file: string) => Bun.file(join(dir, file)).text()
/** The SVG `drawing` at `size` px on `background`, as a PNG with no alpha channel (App Store
 * Connect turns down an app icon that has one, opaque or not). */
const opaque = async (drawing: string, size: number, background: string) => {
  const image = new Resvg(drawing, { fitTo: { mode: "width", value: size }, background }).render()
  const { width, height, pixels } = image
  const rows = new Uint8Array(height * (1 + width * 3))
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) rows.set(pixels.subarray((y * width + x) * 4, (y * width + x) * 4 + 3), y * (1 + width * 3) + 1 + x * 3)
  const chunk = (type: string, data: Uint8Array) => {
    const out = new Uint8Array(12 + data.length), view = new DataView(out.buffer)
    view.setUint32(0, data.length)
    out.set(new TextEncoder().encode(type), 4)
    out.set(data, 8)
    view.setUint32(8 + data.length, Bun.hash.crc32(out.subarray(4, 8 + data.length)))
    return out
  }
  const ihdr = new DataView(new ArrayBuffer(13))
  ihdr.setUint32(0, width)
  ihdr.setUint32(4, height)
  ihdr.setUint8(8, 8)
  ihdr.setUint8(9, 2)
  return new Blob([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", new Uint8Array(ihdr.buffer)), chunk("IDAT", deflateSync(rows, { level: 9 })), chunk("IEND", new Uint8Array())])
}

// The browser build's home-screen icon (scripts/web.sh): iOS rounds the square itself.
await Bun.write(join(dir, "png", "apple-touch-icon.png"), await opaque(await svg("icon-bleed.svg"), 180, "#f6f1e7"))
// And Android's, from the installed web app's manifest: the launcher cuts the square to its own
// shape, keeping at least the circle 80% of its side across. The mark is drawn at 0.8 of icon-bleed.svg's
// size about the middle, so the pages' corners sit just inside the circle (97% of its radius).
const maskable = (await svg("icon-bleed.svg")).replace("translate(-123.904 -123.904) scale(1.242)", "translate(3.2768 3.2768) scale(0.9936)")
if (!maskable.includes("scale(0.9936)")) throw new Error("icon-bleed.svg's mark moved: work out the maskable icon's transform again")
for (const size of [192, 512]) await Bun.write(join(dir, "png", `icon-maskable-${size}.png`), await opaque(maskable, size, "#f6f1e7"))
console.log("Regenerated png/, icon.icns, pdf-doc.icns, icon.ico and pdf-doc.ico.")
