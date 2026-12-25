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
 * Saves a page that takes nothing of ours (Firefox's PDF viewer, or a page that forbids scripts) from
 * a window of our own: it asks to open the app when it isn't open, then shows the panel other pages
 * have in them, which asks where the page goes. The page's script (pageSaving.js) runs here, for the
 * page in `Zotero.savedPage`. Opened by Zotero.Lanti.saveInWindow.
 */
const $ = (id) => document.getElementById(id);

// Firefox asks whether a link may open the app inside the window it is in, and its question doesn't
// fit in ours as it is (about 500 by 190 in English): there is room for it while we ask to open the
// app, before the link is followed (saveWindow.css has the height)
const WIDE = 540;
/** The width the window had, once it has been widened */
let narrow = 0;

/** As tall as what is in it. Where the system keeps the size a window has, it scrolls. */
async function resize() {
	const needed = Math.ceil(document.body.getBoundingClientRect().height);
	if (!needed) return;
	const change = {};
	if (needed != window.innerHeight) change.height = needed + window.outerHeight - window.innerHeight;
	if (Zotero.isFirefox && document.body.classList.contains('asking')) {
		narrow ||= window.outerWidth;
		if (window.innerWidth < WIDE) change.width = WIDE + window.outerWidth - window.innerWidth;
	}
	// openWindow makes it a pixel wider after a second
	else if (narrow && window.outerWidth > narrow + 1) change.width = narrow;
	if (!Object.keys(change).length) return;
	const done = new Promise((resolve) => {
		window.addEventListener('resize', resolve, { once: true });
		// None comes while the window is covered, or when the system doesn't let it change
		setTimeout(resolve, 250);
	});
	try {
		const { id } = await browser.windows.getCurrent();
		await browser.windows.update(id, change);
		await done;
	}
	catch (e) {
		Zotero.debug(`saveWindow: ${e}`);
	}
}
// One at a time: the window's own sizes are wrong while it is changing
let resized = Promise.resolve();
const fit = () => resized = resized.then(resize);
new ResizeObserver(fit).observe(document.body);
// What is covered by another window is told of nothing until it shows again
document.addEventListener('visibilitychange', fit);

async function close() {
	browser.windows.remove((await browser.windows.getCurrent()).id);
}

async function load() {
	document.body.classList.toggle('firefox', Zotero.isFirefox);
	Zotero.Messaging.init();
	const given = await Zotero.Lanti.given(window.location.href);
	if (!given) return close();
	const page = JSON.parse(given);
	Zotero.savedPage = { ...page, fit, close };
	await Zotero.i18n.init();
	Zotero.i18n.translateFragment(document);
	document.documentElement.lang = Zotero.getString('lanti_language');
	Zotero.Connector_Types.init();

	// With the page gone there is nothing left to save. Closing the window is saying no.
	const address = url => url.split('#')[0];
	const tab = await browser.tabs.get(page.tabID).catch(() => null);
	if (!tab) return close();
	browser.tabs.onRemoved.addListener(id => id == page.tabID && close());
	browser.tabs.onUpdated.addListener((id, { url }) => id == page.tabID && url && address(url) != address(tab.url) && close());
	window.addEventListener('keydown', (event) => {
		if (event.key == 'Escape' && !event.isComposing) close();
	});

	// The page's script and what shows the panel are both here
	Zotero.Messaging.sendMessage = (name, args) => Zotero.Messaging.receiveMessage([name, args]);
	Zotero.Messaging.addMessageListener('act', data => Zotero.PageSaving.onAct(data));
	// In a frame out of sight: when no program takes the address, Firefox puts an error page there,
	// and not in the place of the PDF or of this window
	Zotero.Lanti.open = async () => $('link').src = 'lanti://open';

	let answer;
	$('yes').addEventListener('click', () => answer(1));
	$('no').addEventListener('click', () => answer(2));
	Zotero.Inject = {
		async checkActionToServer() {
			const go = await Zotero.askToOpen({
				ask({ title, message, button1Text, button2Text }) {
					$('title').textContent = title;
					$('message').textContent = message;
					$('yes').textContent = button1Text;
					$('yes').classList.toggle('main', !!button2Text);
					$('no').textContent = button2Text;
					$('no').hidden = !button2Text;
					document.body.classList.add('asking');
					fit();
					$('yes').focus();
					return new Promise(resolve => answer = resolve);
				},
				dismiss: () => answer(),
				open: Zotero.Lanti.open
			});
			// An earlier press is still being asked about, here
			if (go === null) return go;
			document.body.classList.remove('asking');
			fit();
			if (!go) close();
			return go;
		}
	};
	// Another press of the button does what it does in a page: it brings the panel back, or asks anew
	// after a save that failed
	const press = () => Zotero.PageSaving.onSaveAsWebpage([page.title]);
	Zotero.Messaging.addMessageListener('saveWindow.pressed', press);
	await press();
}

load();
