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
 * Which results of a list to save, and where they go. Only what is ticked is fetched from the site.
 */
// Read by sendMessage() in itemSelector_browserSpecific.js, where `tabID` says which list it is: the
// tab may ask about another by the time this one is answered
var tabID, items, responseSent = false;

async function load() {
	Zotero.Messaging.init();
	await Zotero.i18n.init();
	Zotero.i18n.translateFragment(document);
	document.documentElement.lang = Zotero.getString('lanti_language');
	const $ = (id) => document.getElementById(id);

	const given = await Zotero.Lanti.given(window.location.href);
	if (!given) return window.close();
	const list = JSON.parse(given);
	tabID = list.id;
	const rows = Object.entries(list.items).map(([link, item]) => {
		// Most scripts give a title, some an object that says it is ticked to begin with
		const title = item?.title ?? item;
		let row = document.createElement('label');
		let box = document.createElement('input');
		box.type = 'checkbox';
		box.checked = !!item?.checked;
		let text = document.createElement('span');
		text.className = 'title';
		text.textContent = title;
		row.append(box, text);
		$('list').append(row);
		return { link, item, title: String(title).toLowerCase(), row, box };
	});

	const update = () => {
		const shown = rows.filter(r => !r.row.hidden), ticked = rows.filter(r => r.box.checked);
		$('count').textContent = Zotero.getString('lanti_select_count', [String(ticked.length), String(rows.length)]);
		$('save').disabled = !ticked.length;
		// "All" is of what the filter shows
		const n = shown.filter(r => r.box.checked).length;
		$('all').checked = n > 0 && n == shown.length;
		$('all').indeterminate = n > 0 && n < shown.length;
	};
	let tags = [];
	const showTags = () => {
		for (let old of $('tags').querySelectorAll('button')) old.remove();
		$('tag').before(...tags.map((tag) => {
			let chip = document.createElement('button');
			chip.textContent = tag;
			chip.title = Zotero.getString('progressWindow_removeTag');
			chip.addEventListener('click', () => {
				tags = tags.filter(t => t != tag);
				showTags();
				$('tag').focus();
			});
			return chip;
		}));
	};
	/** What is typed becomes a tag; false when nothing is. */
	const addTag = () => {
		const tag = $('tag').value.trim();
		if (!tag) return false;
		if (!tags.includes(tag)) tags.push(tag);
		$('tag').value = '';
		showTags();
		return true;
	};
	const save = () => {
		const ticked = rows.filter(r => r.box.checked);
		if (!ticked.length) return;
		addTag();
		items = {
			items: Object.fromEntries(ticked.map(r => [r.link, r.item])),
			// Without one, when the app gave no list, it goes where the app is
			target: $('place').value || undefined,
			tags
		};
		sendMessage();
	};
	const cancel = () => {
		items = false;
		sendMessage();
	};

	// With the page gone nothing can be fetched for it
	browser.webNavigation.onCommitted.addListener(({ tabId, frameId }) => tabId == list.page && !frameId && cancel());
	browser.tabs.onRemoved.addListener(id => id == list.page && cancel());

	$('list').addEventListener('change', update);
	$('filter').addEventListener('input', () => {
		const words = $('filter').value.toLowerCase().split(/\s+/).filter(Boolean);
		// A ticked row stays in sight: it is saved whatever the filter says
		for (let r of rows) r.row.hidden = !r.box.checked && !words.every(w => r.title.includes(w));
		update();
	});
	$('all').addEventListener('change', () => {
		for (let r of rows) if (!r.row.hidden) r.box.checked = $('all').checked;
		update();
	});
	$('save').addEventListener('click', save);
	$('cancel').addEventListener('click', cancel);
	$('tag').addEventListener('change', addTag);
	$('tag').addEventListener('keydown', (event) => {
		if (event.key == 'Backspace' && !$('tag').value) {
			tags.pop();
			showTags();
		}
	});
	window.addEventListener('keydown', (event) => {
		if (event.isComposing) return;
		if (event.key == 'Enter' && event.target == $('tag') && addTag()) return;
		if (event.key == 'Escape') cancel();
		else if (event.key == 'Enter' && event.target.localName != 'button') save();
	});
	update();
	$('filter').focus();

	// Those the project has are marked, by what their addresses say. The rest it knows once they are read.
	const mark = async () => {
		const target = $('place').value || undefined;
		try {
			let { items: there } = await Zotero.Connector.callMethod({ method: 'known', timeout: 10e3 }, { items: rows.map(r => r.link), target });
			if (target != ($('place').value || undefined)) return;
			for (let r of rows) {
				r.row.querySelector('.there')?.remove();
				if (!there[r.link]) continue;
				let mark = document.createElement('span');
				mark.className = 'there';
				mark.textContent = Zotero.getString('lanti_there');
				mark.title = there[r.link];
				r.row.append(mark);
			}
		}
		catch (e) {
			Zotero.logError(e);
		}
	};

	try {
		let at = await Zotero.Connector.callMethod('getSelectedCollection', {});
		let library;
		const libraries = {};
		for (let { id, name, level } of at.targets) {
			if (!level) library = id;
			libraries[id] = library;
			// A list of options can't be a tree: a collection is set in under its project
			$('place').append(new Option('\u2003'.repeat(level) + name, id));
		}
		$('place').value = at.id || 'L' + at.libraryID;
		const placed = () => {
			$('known-tags').replaceChildren(...(at.tags[libraries[$('place').value]] || []).map(({ tag }) => new Option('', tag)));
			mark();
		};
		$('place').addEventListener('change', placed);
		placed();
	}
	catch (e) {
		Zotero.logError(e);
		$('where').hidden = true;
	}
}

load();
