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
 * The app: whether it is there, and bringing it up. Called from pages, see MESSAGES.
 */
Zotero.Lanti = new function() {
	/**
	 * @returns {Promise<{state: String, shows: Boolean}>} state is `ready`; `offline` when nothing
	 *     answers; `other` when another program does (Zotero, set to this port); `empty` when the
	 *     app has no project to save to. `shows`: it can show an item in a window.
	 */
	this.status = async function () {
		let answer;
		try {
			answer = await Zotero.Connector.ping({}, { timeout: 3000 });
		}
		catch (e) {
			return { state: 'offline', shows: false };
		}
		if (!answer.lanti) return { state: 'other', shows: false };
		return { state: answer.lanti.ready ? 'ready' : 'empty', shows: !!answer.lanti.shows };
	};

	/** What each window of ours is given, by its address */
	const given = new Map();

	/**
	 * Open a window of ours for `tab`. What it is about isn't in its address: a browser keeps the
	 * addresses of closed windows on disk, and for one opened from a private window too.
	 *
	 * @param {String} path - the page to show; it asks for `data` with Zotero.Lanti.given()
	 */
	this.openWindow = async function (path, data, options, tab) {
		const url = `${browser.runtime.getURL(path)}?${tab.id}`;
		// As text, which keeps the order of a list
		const text = JSON.stringify(data);
		given.set(url, text);
		return Zotero.Connector_Browser.openWindow(url, {
			...options,
			onClose() {
				if (given.get(url) === text) given.delete(url);
				options.onClose?.();
			}
		}, tab);
	};

	/** @returns {Promise<String>} what the window of ours at `url` was given; nothing after it closed */
	this.given = async url => given.get(url);

	/** The tabs a window of our own is being opened for */
	const opening = new Set();

	/**
	 * Save a page that can't show our panel from a window of our own (saveWindow/), or bring up the
	 * one that is open for it already.
	 *
	 * @param {Object} about - what the window has of the page: `url`, `title`, `contentType`
	 */
	this.saveInWindow = async function (tab, about) {
		if (opening.has(tab.id)) return;
		opening.add(tab.id);
		try {
			const page = 'saveWindow/saveWindow.html';
			const address = `${browser.runtime.getURL(page)}?${tab.id}`;
			const there = (await browser.tabs.query({})).find(({ url }) => url == address);
			if (there) {
				await browser.windows.update(there.windowId, { focused: true });
				await Zotero.Messaging.sendMessage('saveWindow.pressed', null, there);
				return;
			}
			await this.openWindow(page, { ...about, tabID: tab.id }, { width: 400, height: 200 }, tab);
		}
		finally {
			opening.delete(tab.id);
		}
	};

	/**
	 * The address only opens the app: it carries nothing, and the app takes nothing from it.
	 */
	this.open = async function (tab) {
		if (Zotero.isFirefox) {
			// Where no program takes the address, Firefox puts an error page in the paper's place,
			// but not when a script in the page asks for it.
			try {
				await browser.scripting.executeScript({
					target: { tabId: tab.id },
					func: () => { document.location.href = 'lanti://open'; }
				});
				return;
			}
			catch (e) {
				// A page that takes no scripts, such as a PDF
				Zotero.debug(`Lanti.open: ${e}`);
			}
		}
		await browser.tabs.update(tab.id, { url: 'lanti://open' });
	};
};
