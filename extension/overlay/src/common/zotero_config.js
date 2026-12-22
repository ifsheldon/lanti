/*
	Part of the Lanti Connector, a modified version of the Zotero Connector.
	Copyright © 2026 Reifying. Based on work copyright © Corporation for Digital Scholarship
	and the Center for History and New Media, George Mason University.

	This program is free software: you can redistribute it and/or modify it under the terms of the
	GNU Affero General Public License as published by the Free Software Foundation, either version 3
	of the License, or (at your option) any later version. It comes without any warranty. See the
	COPYING file, or <https://www.gnu.org/licenses/>.
*/

// The app's name in the browser's language. The sandboxed and offscreen pages have no i18n: nothing
// there is read by a person.
const LANTI_NAME = (() => {
	try {
		return (globalThis.chrome ?? globalThis.browser).i18n.getMessage('lanti_name') || 'Lanti';
	}
	catch (e) {
		return 'Lanti';
	}
})();

// No address of anybody's server is here: the extension talks to the app on this computer and to
// the sites a paper is saved from.
const ZOTERO_CONFIG = {
	ID: 'zotero',
	CLIENT_NAME: LANTI_NAME,
	// The translation code replaces this in pages saved by a bookmarklet, which there is none of.
	BOOKMARKLET_URL: 'lanti-has-no-bookmarklet:'
};
