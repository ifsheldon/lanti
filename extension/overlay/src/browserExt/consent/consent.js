/*
	Part of the Lanti Connector, a modified version of the Zotero Connector.
	Copyright © 2026 Reifying. Based on work copyright © Corporation for Digital Scholarship
	and the Center for History and New Media, George Mason University.

	This program is free software: you can redistribute it and/or modify it under the terms of the
	GNU Affero General Public License as published by the Free Software Foundation, either version 3
	of the License, or (at your option) any later version. It comes without any warranty. See the
	COPYING file, or <https://www.gnu.org/licenses/>.
*/

/**
 * Says what the extension reads and what for, and asks whether it may: see Zotero.Lanti.mayRead.
 * Whoever opened this window looks at the answer once it has closed.
 */
const $ = (id) => document.getElementById(id);

/** The folder of the site in `language` (`pt-BR`, `zh-Hant-TW`); null for English and what it doesn't have. */
function privacyIn(language) {
	const { language: tongue, script } = new Intl.Locale(language).maximize();
	if (tongue == 'zh') return script == 'Hant' ? 'zh-hant' : 'zh';
	if (tongue == 'pt') return 'pt-br';
	return ['ar', 'de', 'es', 'fr', 'hi', 'id', 'it', 'ja', 'ko', 'ru', 'tr'].includes(tongue) ? tongue : null;
}

async function load() {
	Zotero.Messaging.init();
	await Zotero.i18n.init();
	Zotero.i18n.translateFragment(document);
	const say = (id, name) => $(id).textContent = Zotero.getString(`lanti_consent_${name}`, ZOTERO_CONFIG.CLIENT_NAME);
	for (const id of ['title', 'check', 'save', 'cookies', 'rest', 'more', 'yes', 'no']) say(id, id);
	const page = privacyIn(browser.i18n.getUILanguage());
	if (page) $('more').href = `https://lanti.reify.ing/${page}/docs/privacy/#extension`;

	const close = async () => browser.windows.remove((await browser.windows.getCurrent()).id);
	$('no').addEventListener('click', close);
	$('yes').addEventListener('click', async () => {
		try {
			await Zotero.Lanti.agree();
		}
		finally {
			close();
		}
	});
	window.addEventListener('keydown', event => event.key == 'Escape' && close());

	// As tall as the words are in this language
	const height = Math.ceil(document.body.getBoundingClientRect().height) + window.outerHeight - window.innerHeight;
	browser.windows.update((await browser.windows.getCurrent()).id, { height }).catch(Zotero.logError);
	$('yes').focus();
}

load();
