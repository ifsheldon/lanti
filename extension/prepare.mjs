// Before upstream's build: puts the site scripts and our pictures into the copy of its source.
//
//	node prepare.mjs <source tree> <translators> <the app's icons>
import { readFileSync, writeFileSync, readdirSync, mkdirSync, rmSync, copyFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

const [tree, translators, icons] = process.argv.slice(2);

// ---- Site scripts. Upstream's extension asks its server for them; here they are all inside.

// Beside the source: they are put in when it is built, so that the build doesn't go through each
const out = join(tree, 'translators');
mkdirSync(out, { recursive: true });
const deleted = new Set(readFileSync(join(translators, 'deleted.txt'), 'utf8').match(/[0-9a-f]{8}-[0-9a-f-]{27}/g));
const KEPT = ['translatorID', 'translatorType', 'label', 'creator', 'target', 'priority', 'lastUpdated', 'browserSupport',
	'targetAll', 'configOptions', 'displayOptions', 'hiddenPrefs', 'inRepository'];
const index = [];
const licences = { AGPL: [], GPL: [], Apache: [], none: [] };
for (const file of readdirSync(translators).filter((f) => f.endsWith('.js')).sort()) {
	const text = readFileSync(join(translators, file), 'utf8');
	const header = /^\s*{[\s\S]*?}\s*?[\r\n]/.exec(text);
	if (!header) continue;
	const about = JSON.parse(header[0]);
	if (about.inRepository === false || deleted.has(about.translatorID)) continue;
	index.push(Object.fromEntries(KEPT.filter((k) => k in about).map((k) => [k, about[k]])));
	// The pages it is tested on are more than half of it
	const tests = text.lastIndexOf('/** BEGIN TEST CASES **/');
	// The JSON at the top is what upstream's code puts after "ZOTERO_TRANSLATOR_INFO = ". In brackets it
	// is the same there, and the file is JavaScript by itself too: Mozilla refuses one that isn't.
	const code = text.slice(header[0].length, tests < 0 ? undefined : tests);
	writeFileSync(join(out, `${about.translatorID}.js`), `(${header[0].trim()});\n${code}`);
	const licence = /affero/i.test(text) ? 'AGPL' : /GNU General Public|\bGPL\b/i.test(text) ? 'GPL'
		: /Apache License/i.test(text) ? 'Apache' : 'none';
	licences[licence].push(`${about.label} (${about.creator})`);
}
if (index.length < 600) throw new Error(`Only ${index.length} translators in ${translators}`);
writeFileSync(join(out, 'index.json'), JSON.stringify(index));
writeFileSync(join(out, 'LICENSES.txt'), `The scripts in this folder read the pages of particular sites. They come from
https://github.com/zotero/translators, with the pages they are tested on cut off the end.
Each says whose it is and its terms at its top. By what they say:

GNU Affero General Public License 3 or later (COPYING): ${licences.AGPL.length} scripts.

GNU General Public License 3 or later: ${licences.GPL.length} scripts:
${licences.GPL.map((l) => `  ${l}`).join('\n')}

Apache License 2.0: ${licences.Apache.length} scripts:
${licences.Apache.map((l) => `  ${l}`).join('\n')}

Nothing said in the file. They are published in the same repository, whose COPYING is the GNU
Affero General Public License 3: ${licences.none.length} scripts:
${licences.none.map((l) => `  ${l}`).join('\n')}
`);

// ---- Pictures

const INK = { light: '#211C17', dark: '#EBE7E0' }; // docs/design/visual.md, text-strong
const GREY = '#888888';
// An open book, as in the app's icon: the orchid in it doesn't show at this size
const book = (fill, [x, y, scale]) => `<path transform="translate(${x} ${y}) scale(${scale})" fill="${fill}" d="M0 1.1C1.1 .5 2.3 .6 3.2 1.3V6.6C2.3 6 1.1 5.9 0 6.4ZM7 1.1C5.900 .5 4.700 .6 3.8 1.3V6.6C4.700 6 5.900 5.900 7 6.4Z"/>`;
const svg = (inside) => `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg">\n${inside}\n</svg>\n`;

const pictures = join(tree, 'icons');
for (const file of ['z.svg', 'z-dark.svg', 'z-gray.svg', 'z-gray-dark.svg']) rmSync(join(pictures, file));
const WHOLE = [.98, .8, 2.006];
writeFileSync(join(pictures, 'lanti.svg'), svg(book(INK.light, WHOLE)));
writeFileSync(join(pictures, 'lanti-dark.svg'), svg(book(INK.dark, WHOLE)));
writeFileSync(join(pictures, 'lanti-gray.svg'), svg(book(GREY, WHOLE)));
writeFileSync(join(pictures, 'lanti-gray-dark.svg'), svg(book(GREY, WHOLE)));
for (const size of [16, 32, 64, 128]) copyFileSync(join(icons, `icon-${size}.png`), join(pictures, `Icon-${size}.png`));

// An item type's icon with the mark in its corner: upstream's have its Z there
const types = join(tree, 'src/zotero/chrome/skin/default/zotero/item-type/16');
for (const file of readdirSync(join(pictures, 'badged'))) {
	const [, name, dark, twice] = /^(.+?)(-dark)?(@2x)?\.svg$/.exec(file);
	const theme = dark ? 'dark' : 'light';
	const plain = [name, `attachment-${name}`].map((n) => join(types, theme, `${n}${twice ?? ''}.svg`)).find(existsSync);
	let inside;
	if (plain) inside = readFileSync(plain, 'utf8').replace(/^[\s\S]*?<svg[^>]*>|<\/svg>\s*$/g, '');
	else {
		// Only drawn with the Z: what is in front of its mask is the Z and the fill around it
		inside = readFileSync(join(pictures, 'badged', file), 'utf8').replace(/^[\s\S]*?(?=<mask)|<\/svg>\s*$/g, '');
	}
	writeFileSync(join(pictures, 'badged', file), svg(`<defs><clipPath id="room"><path d="M0 0H16V8.500H8.300V16H0Z"/></clipPath></defs>
<g clip-path="url(#room)">${inside}</g>
${book(INK[theme], [9, 9, 1])}`));
}

const images = join(tree, 'src/common/images');
for (const file of readdirSync(images)) if (/^zotero-|^csl-|^citations-/.test(file)) rmSync(join(images, file));
copyFileSync(join(icons, 'icon-128.png'), join(images, 'lanti-app.png'));
console.log(`${index.length} site scripts`);
