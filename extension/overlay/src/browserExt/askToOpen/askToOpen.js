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
 * Asks to open the app in a window of our own, for a page that takes nothing of ours: Firefox's PDF
 * viewer, or one that forbids scripts. The window closes by itself when the app answers.
 */
async function load() {
	Zotero.Messaging.init();
	await Zotero.i18n.init();
	Zotero.i18n.translateFragment(document);
	const $ = (id) => document.getElementById(id);
	const tabID = parseInt(window.location.hash.slice(1));

	const close = async () => browser.windows.remove((await browser.windows.getCurrent()).id);
	// With the page gone there is nothing left to save. Closing the window is saying no.
	browser.tabs.onRemoved.addListener(id => id == tabID && close());
	browser.tabs.onUpdated.addListener((id, { url }) => id == tabID && url && close());

	let answer;
	$('yes').addEventListener('click', () => answer(1));
	$('no').addEventListener('click', () => answer(2));
	window.addEventListener('keydown', (event) => {
		if (event.key == 'Escape' && !event.isComposing) close();
	});

	const go = await Zotero.askToOpen({
		ask({ title, message, button1Text, button2Text }) {
			$('title').textContent = title;
			$('message').textContent = message;
			$('yes').textContent = button1Text;
			$('yes').classList.toggle('main', !!button2Text);
			$('no').textContent = button2Text;
			$('no').hidden = !button2Text;
			$('yes').focus();
			return new Promise(resolve => answer = resolve);
		},
		dismiss: () => answer(),
		// In a frame out of sight: when no program takes the address, Firefox puts an error page there,
		// and not in the place of the PDF or of this window
		open: () => $('link').src = 'lanti://open'
	});
	if (go) await browser.runtime.sendMessage(['selectDone', [tabID, 'true']]);
	close();
}

load();
