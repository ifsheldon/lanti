// After upstream's build: the site scripts, the words in the app's 15 languages, and what is left over.
//
//	node finish.mjs <source tree> <strings> <a built extension>...
import { readFileSync, writeFileSync, readdirSync, mkdirSync, rmSync, existsSync, cpSync } from 'node:fs';
import { join, extname, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const [tree, strings, ...builds] = process.argv.slice(2);
const read = (path) => JSON.parse(readFileSync(path, 'utf8'));
// The app's locale: the folder of upstream's, and the browsers' name for it
const LOCALES = {
	ar: ['ar', 'ar'], de: ['de', 'de'], en: ['en-US', 'en'], es: ['es-ES', 'es'], fr: ['fr-FR', 'fr'], hi: [null, 'hi'],
	id: ['id-ID', 'id'], it: ['it-IT', 'it'], ja: ['ja-JP', 'ja'], ko: ['ko-KR', 'ko'], 'pt-BR': ['pt-BR', 'pt_BR'],
	ru: ['ru-RU', 'ru'], tr: ['tr-TR', 'tr'], 'zh-Hans': ['zh-CN', 'zh_CN'], 'zh-Hant': ['zh-TW', 'zh_TW'],
};
// A browser set to another kind of Chinese or Portuguese looks for the bare language next
const ALSO = { 'pt-BR': 'pt', 'zh-Hans': 'zh' };
const english = read(join(tree, 'src/messages.json'));

function* files(dir) {
	for (const entry of readdirSync(dir, { withFileTypes: true })) {
		const path = join(dir, entry.name);
		if (entry.isDirectory()) {
			if (!['_locales', 'translators', 'lib', 'images'].includes(entry.name)) yield* files(path);
		}
		else if (['.js', '.html', '.json'].includes(extname(path))) yield path;
	}
}

for (const build of builds) {
	const code = [...files(build)].map((f) => readFileSync(f, 'utf8')).join('\n');
	// Some names are put together in the code, from a beginning and what follows it
	const beginnings = [...new Set([...code.matchAll(/["'`]([A-Za-z]\w{7,})(?=["'`]|\$\{)/g)].map((m) => m[1]))];
	rmSync(join(build, '_locales'), { recursive: true });
	for (const [locale, [theirs, folder]] of Object.entries(LOCALES)) {
		const ours = read(join(strings, `${locale}.json`));
		const path = theirs && join(tree, `src/zotero/chrome/locale/${theirs}/zotero/connector.json`);
		const messages = { ...english, ...(path && locale != 'en' && existsSync(path) ? read(path) : {}) };
		for (const key of Object.keys(messages)) {
			if (!beginnings.some((b) => key.startsWith(b)) || !messages[key].message) {
				delete messages[key];
				continue;
			}
			messages[key] = { message: messages[key].message
				.replace(/(https?:\/\/)?(www\.)?zotero\.org/g, 'https://github.com/ifsheldon/lanti')
				.replace(/Zotero[ -]?Connector/g, ours.lanti_extensionName).replace(/Zotero/g, ours.lanti_name) };
		}
		messages.appConnector = { message: ours.lanti_extensionName };
		for (const [key, message] of Object.entries(ours)) messages[key] = { message };
		for (const name of [folder, ALSO[locale]].filter(Boolean)) {
			mkdirSync(join(build, '_locales', name), { recursive: true });
			writeFileSync(join(build, '_locales', name, 'messages.json'), JSON.stringify(messages, null, '\t'));
		}
		const left = Object.entries(messages).filter(([, { message }]) => /zotero/i.test(message));
		if (left.length) throw new Error(`${locale}: ${left.map(([k]) => k)}`);
	}
	cpSync(join(tree, 'translators'), join(build, 'translators'), { recursive: true });
	cpSync(join(dirname(fileURLToPath(import.meta.url)), 'NOTICE'), join(build, 'NOTICE'));
	// Saving pages whole and working in Google Docs are not in this extension
	for (const left of ['zotero-google-docs-integration', 'lib/SingleFile', 'singlefile-config.js', 'singlefile.js', 'integration']) {
		rmSync(join(build, left), { recursive: true, force: true });
	}
}
