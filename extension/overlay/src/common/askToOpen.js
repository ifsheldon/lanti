/*
	Part of the Lanti Connector, a modified version of the Zotero Connector.
	Copyright © 2026 Reifying. Based on work copyright © Corporation for Digital Scholarship
	and the Center for History and New Media, George Mason University.

	This program is free software: you can redistribute it and/or modify it under the terms of the
	GNU Affero General Public License as published by the Free Software Foundation, either version 3
	of the License, or (at your option) any later version. It comes without any warranty. See the
	COPYING file, or <https://www.gnu.org/licenses/>.
*/

(function() {

let asking = false;

/**
 * Whether the app is there to take a paper. When it isn't, the person is asked to open it, or told
 * what else is in the way, and this goes on by itself once it answers. Asked in the page, or in a
 * window of our own where a page takes nothing of ours (saveWindow/).
 *
 * @param {Function} ask - shows a question ({title, message, button1Text, button2Text}), and gives a
 *     promise of the button that was pressed: 1, or anything else for no
 * @param {Function} dismiss - takes the question away; its promise then resolves
 * @param {Function} open - brings the app up
 * @param {Function} [front] - goes to the question that is up already
 * @returns {Promise<Boolean|null>} whether to go on; null when an earlier press of the button is
 *     still being asked about, and goes on by itself
 */
Zotero.askToOpen = async function (how) {
	if (asking) {
		how.front?.();
		return null;
	}
	asking = true;
	try {
		return await untilOpen(how);
	}
	finally {
		asking = false;
	}
};

/**
 * What there is to say when the app isn't ready.
 *
 * @param {String} state - as Zotero.Lanti.status() has it, or `silent` when the app was to open and
 *     didn't
 * @returns {{title: String, message: String}}
 */
Zotero.askToOpen.words = function (state) {
	const name = ZOTERO_CONFIG.CLIENT_NAME;
	const title = Zotero.getString(`lanti_${state}_title`, name);
	if (state != 'blocked') return { title, message: Zotero.getString(`lanti_${state}_text`, name) };
	// Safari's settings aren't Chrome's; Firefox gives this access when an extension is installed
	return {
		title,
		message: Zotero.isSafari
			? Zotero.getString('lanti_blocked_text', Zotero.getString('lanti_extensionName'))
			: Zotero.getString('permissions_siteAccess_message')
	};
};

async function untilOpen({ ask, dismiss, open }) {
	const name = ZOTERO_CONFIG.CLIENT_NAME;
	let { state } = await Zotero.Lanti.status();
	while (state != 'ready') {
		// An update puts another extension in this one's place, so there is nothing to wait for here
		if (state == 'old') {
			await ask({ ...Zotero.askToOpen.words(state), button1Text: Zotero.getString('general_ok'), button2Text: '' });
			return false;
		}
		// Opening the app wouldn't change it
		const elsewhere = state == 'other' || state == 'blocked';
		const button = await ask({
			...Zotero.askToOpen.words(state),
			button1Text: elsewhere ? Zotero.getString('general_tryAgain') : Zotero.getString('lanti_open', name),
			button2Text: Zotero.getString('general_cancel')
		});
		if (button !== 1) return false;
		if (elsewhere) {
			if (state == 'blocked') await Zotero.Lanti.askForAccess();
			({ state } = await Zotero.Lanti.status());
			continue;
		}

		const before = state;
		await open();
		let left = false;
		const waiting = ask({
			title: Zotero.getString('lanti_opening_title', name),
			message: Zotero.getString(before == 'empty' ? 'lanti_opening_empty' : 'lanti_opening_text', name),
			button1Text: Zotero.getString('general_cancel'),
			button2Text: ''
		}).then(() => left = true, e => Zotero.logError(e)); // The question broke off: the wait goes on without it
		// Making a first project takes a person longer than an app takes to start
		const until = Date.now() + (before == 'empty' ? 10 : 1) * 60e3;
		while (!left && Date.now() < until) {
			await Zotero.Promise.delay(1000);
			if (left) break;
			({ state } = await Zotero.Lanti.status());
			// Offline is what it is while it starts, also when what answered before gave way to it
			if (state != 'offline' && state != before) break;
		}
		if (left) return false;
		await dismiss();
		await waiting;
		if (state == 'offline') state = 'silent';
	}
	return true;
}

})();
