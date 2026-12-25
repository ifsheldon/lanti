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
	 *     answers; `blocked` when the browser doesn't let this extension reach the app; `other` when
	 *     another program answers (Zotero, set to this port); `old` when the app is too new for this
	 *     extension; `empty` when the app has no project to save to. `shows`: it can show an item in
	 *     a window.
	 */
	this.status = async function () {
		let answer;
		try {
			answer = await Zotero.Connector.ping({}, { timeout: 3000 });
		}
		catch (e) {
			// An app that no longer speaks this extension's protocol refuses even this
			if (e.status == 412) return { state: 'old', shows: false };
			const allowed = await Zotero.HostPermissions.hasPermission('127.0.0.1');
			return { state: allowed ? 'offline' : 'blocked', shows: false };
		}
		if (!answer.lanti) return { state: 'other', shows: false };
		if (answer.lanti.api > Zotero.Connector.API_VERSION) return { state: 'old', shows: false };
		return { state: answer.lanti.ready ? 'ready' : 'empty', shows: !!answer.lanti.shows };
	};

	/**
	 * For `blocked`: a request that needs it makes Safari ask whether to allow it. Other browsers
	 * don't ask.
	 */
	this.askForAccess = () => Zotero.Connector.checkIsOnline({ active: true, permissionPromptShown: true });

	/** The address of a window of ours for `tab` */
	const address = (path, tab) => `${browser.runtime.getURL(path)}?${tab.id}`;

	/** What each window of ours is given, by its address */
	const given = new Map();

	/**
	 * Open a window of ours for `tab`. What it is about isn't in its address: a browser keeps the
	 * addresses of closed windows on disk, and for one opened from a private window too.
	 *
	 * @param {String} path - the page to show; it asks for `data` with Zotero.Lanti.given()
	 */
	this.openWindow = async function (path, data, options, tab) {
		const url = address(path, tab);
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

	/**
	 * Bring the window of ours for `tab` to the front.
	 *
	 * @returns {Promise<Object>} the tab it is, if it is open
	 */
	this.front = async function (path, tab) {
		const url = address(path, tab);
		const there = (await browser.tabs.query({})).find(open => open.url == url);
		if (there) await browser.windows.update(there.windowId, { focused: true });
		return there;
	};

	/**
	 * Whether pages may be read at all. Chrome's store has an extension say in its own interface what
	 * it reads and what for, and be told yes, before it reads anything, also where nothing leaves the
	 * computer (https://developer.chrome.com/docs/webstore/program-policies/user-data-faq). Firefox
	 * says it itself when an extension is installed. Safari's comes with the app, for no store.
	 */
	this.mayRead = async function () {
		if (!Zotero.isChromium) return true;
		// A page can wake the background, which has no preferences yet
		await Zotero.initDeferred.promise;
		return Zotero.Prefs.get('lanti.agreed');
	};

	/** The pages that were open when the yes came, being looked at, by their tab */
	const looks = new Map();

	/** Yes, said in the question's window (consent/): the pages that are open haven't been looked at. */
	this.agree = async function () {
		await Zotero.Prefs.set('lanti.agreed', true);
		for (const { id } of await browser.tabs.query({})) looks.set(id, look(id).catch(Zotero.logError));
	};

	/** In each of its frames, for the paper may be in one. */
	const look = async (tabId) => {
		const frames = await browser.webNavigation.getAllFrames({ tabId }) || [];
		const answers = await Promise.all(frames.map(({ frameId }) => Zotero.Messaging.sendMessage('mayRead', null, { id: tabId }, frameId)));
		// Nor has what the site's headers said of them when they loaded. A script of the page's own
		// world tells its type, and runs nowhere where the page forbids scripts.
		const types = await Promise.all(frames.map(async ({ frameId }) => {
			const target = { tabId, frameIds: [frameId] };
			const run = await browser.scripting.executeScript({ target, world: 'MAIN', func: () => document.contentType }).catch(() => null);
			return run?.[0] && { type: run[0].result };
		}));
		// The first is the page itself
		if (types[0] && !types[0].type) Zotero.Connector_Browser.getTabInfo(tabId).uninjectable = true;
		const pdf = frames.findIndex(({ frameId }, i) => frameId && types[i]?.type == 'application/pdf');
		if (pdf != -1) await Zotero.Connector_Browser.onPDFFrame(frames[pdf].url, frames[pdf].frameId, tabId, answers[pdf]);
	};

	let asking = false;

	/**
	 * Ask for that yes, when the button is pressed for the first time.
	 *
	 * @returns {Promise<Object>} the tab as it is by then, to go on with what was pressed in it; null
	 *     to leave it
	 */
	this.askToRead = async function (tab) {
		if (await this.mayRead()) return tab;
		const there = (await browser.tabs.query({})).find(({ url }) => url?.startsWith(browser.runtime.getURL('consent/')));
		if (there) await browser.windows.update(there.windowId, { focused: true });
		if (there || asking) return null;
		asking = true;
		Zotero.Connector_Browser.setKeepServiceWorkerAlive(true);
		try {
			// The answer is kept before its window closes; closing it is saying no
			await new Promise((resolve, reject) => {
				this.openWindow('consent/consent.html', {}, { width: 460, height: 420, onClose: resolve }, tab).catch(reject);
			});
			if (!await this.mayRead()) return null;
			// What the button does depends on what is found on the page
			await Promise.race([looks.get(tab.id), Zotero.Promise.delay(5000)]);
			return await browser.tabs.get(tab.id).catch(() => null);
		}
		finally {
			asking = false;
			Zotero.Connector_Browser.setKeepServiceWorkerAlive(false);
		}
	};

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
			const there = await this.front(page, tab);
			if (there) {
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
