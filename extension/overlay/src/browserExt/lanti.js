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

	/** The windows that ask to open the app, by the tab they ask for */
	const asking = new Map();

	/**
	 * Before a save from a page that can't show our panel: when the app isn't there to take it, ask
	 * to open it in a window of our own.
	 *
	 * @returns {Promise<Boolean>} whether to go on
	 */
	this.ready = async function (tab) {
		if (asking.has(tab.id)) {
			const win = await asking.get(tab.id);
			if (win) await browser.windows.update(win.id, { focused: true });
			return false;
		}
		let opened;
		asking.set(tab.id, new Promise(resolve => opened = resolve));
		Zotero.Connector_Browser.setKeepServiceWorkerAlive(true);
		try {
			if ((await this.status()).state == 'ready') return true;
			return await new Promise((resolve, reject) => {
				Zotero.Connector_Browser.getTabInfo(tab.id).selectCallback = resolve;
				Zotero.Connector_Browser.openWindow(
					browser.runtime.getURL('askToOpen/askToOpen.html') + '#' + tab.id,
					{ width: 460, height: 240, onClose: () => resolve(false) }, tab
				).then(opened, reject);
			});
		}
		finally {
			opened();
			asking.delete(tab.id);
			Zotero.Connector_Browser.setKeepServiceWorkerAlive(false);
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
