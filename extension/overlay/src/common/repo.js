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
 * The site scripts ("translators") come with the extension: which there are is in
 * translators/index.json and each one's code in translators/<id>.js, both written when it is built.
 * Nothing is fetched from anywhere, and an update of the scripts is an update of the extension.
 */
Zotero.Repo = new function() {
	this.infoRe = /^\s*{[\S\s]*?}\s*?[\r\n]/;

	async function read(path) {
		let r = await fetch(browser.runtime.getURL(`translators/${path}`));
		if (!r.ok) throw new Error(`translators/${path} is missing from the extension`);
		return r;
	}

	this.getTranslatorMetadata = async function () {
		return (await read('index.json')).json();
	};

	this.getTranslatorCode = async function (translatorID) {
		if (!/^[0-9a-f-]+$/i.test(translatorID)) throw new Error(`No translator ${translatorID}`);
		return (await read(`${translatorID}.js`)).text();
	};
};
