/*
	***** BEGIN LICENSE BLOCK *****
	
	Copyright © 2024 Corporation for Digital Scholarship
					Vienna, Virginia, USA
					http://zotero.org
	
	This file is part of Zotero.
	
	Zotero is free software: you can redistribute it and/or modify
	it under the terms of the GNU Affero General Public License as published by
	the Free Software Foundation, either version 3 of the License, or
	(at your option) any later version.
	
	Zotero is distributed in the hope that it will be useful,
	but WITHOUT ANY WARRANTY; without even the implied warranty of
	MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
	GNU Affero General Public License for more details.

	You should have received a copy of the GNU Affero General Public License
	along with Zotero.  If not, see <http://www.gnu.org/licenses/>.
	
	***** END LICENSE BLOCK *****
*/

// Used to display a different message for failing translations on pages
// with site-access limits
const SITE_ACCESS_LIMIT_TRANSLATORS = new Set([
	"57a00950-f0d1-4b41-b6ba-44ff0fc30289" // GoogleScholar
]);

const CONTENT_TYPE_TO_ICON_NAME = {
	"application/pdf": "attachment-pdf",
	"application/epub+zip": "attachment-epub"
}
function determineAttachmentIcon(attachment) {
	if(attachment.linkMode === "linked_url") {
		return Zotero.ItemTypes.getImageSrc("attachment-web-link");
	}
	var contentType = attachment.contentType || attachment.mimeType;
	let iconName = "attachment-snapshot";
	if (contentType in CONTENT_TYPE_TO_ICON_NAME) {
		iconName = CONTENT_TYPE_TO_ICON_NAME[contentType];
	}
	return Zotero.ItemTypes.getImageSrc(iconName);
}

function determineAttachmentType(attachment) {
	if (attachment.linkMode === "linked_url") return Zotero.getString("itemType_link");
	var contentType = attachment.contentType || attachment.mimeType;
	if (contentType == "application/pdf") return Zotero.getString("itemType_pdf");
	if (contentType == "application/epub+zip") return Zotero.getString("itemType_epub");
	if (contentType == "text/html") return Zotero.getString("itemType_snapshot");
	return Zotero.getString("itemType_attachment");
}

/** The page being saved: this one, or the one that a window of our own is for (saveWindow/) */
function thePage() {
	return Zotero.savedPage || {
		url: document.location.href,
		title: document.title,
		contentType: document.contentType,
		referrer: document.referrer
	};
}

/** Why something failed, as the app says it, else as the browser does. */
function reason(e) {
	return e?.value?.message || e?.message || String(e);
}

/** The popup takes only what the save it is showing says: see progressWindow_inject.js. */
function tellPopup(details, what, ...args) {
	return Zotero.Messaging.sendMessage(`progressWindow.${what}`, [details.id, ...args]);
}

/**
 * Namespace for page saving related functions injected into pages by the connector
 */
let PageSaving = {
	// The last save asked for. A save goes on when a newer one takes its place here, so whatever
	// waits holds on to its own, and doesn't come back to this one.
	sessionDetails: {},
	translators: [],
	_detectionObservers: [],

	_setDetectionObservers(observerConfigs) {
		let onMutation = () => {
			this._disconnectDetectionObservers();
			this.onPageLoad(true);
		};
		for (let { selector, options } of observerConfigs) {
			try {
				let node = selector === null ? document : document.querySelector(selector);
				if (!node) continue;
				let observer = new MutationObserver(onMutation);
				observer.observe(node, options);
				this._detectionObservers.push(observer);
			}
			catch (e) {
				Zotero.logError(e);
			}
		}
	},

	_disconnectDetectionObservers() {
		for (let observer of this._detectionObservers) observer.disconnect();
		this._detectionObservers = [];
	},

	/**
	 * Checks for valid page translators and notifies background page
	 * @param force
	 * @returns {Promise<void|*>}
	 */
	async onPageLoad(force) {
		if (document.location == "about:blank") return;
		if (!await Zotero.Lanti.mayRead()) return;

		// A new save is triggered after JS-based changes (monitorDOMChanges/ZoteroItemUpdated).
		// What the popup shows stays as it is: it may be waiting for the person's answer.
		this.sessionDetails.stale = true;

		// wrap this in try/catch so that errors will reach logError
		try {
			// The old ones stay until the new are known: the button can be pressed meanwhile
			if (this.translators.length && !force) return;

			this._disconnectDetectionObservers();
			let { translators, observers } = await Zotero.RemoteTranslate.detect({ document });
			this.translators = translators;
			this._setDetectionObservers(observers);
			await Zotero.Connector_Browser.onTranslators(translators, instanceID, document.contentType);
		} catch (e) {
			Zotero.logError(e);
		}
	},

	/** A new save. One that still waits for the person's answer goes: the popup asks about one at a time. */
	_initSession(translatorID, saveOptions) {
		this._answer(null);
		return this.sessionDetails = {
			id: Zotero.Utilities.randomString(),
			url: thePage().url,
			translatorID,
			saveOptions
		};
	},

	_clearSession(details) {
		if (this.sessionDetails == details) this.sessionDetails = {};
	},

	/** Show the popup for a save, unless a newer one has it. */
	_show(details, more) {
		if (this.sessionDetails == details) tellPopup(details, 'show', null, false, undefined, more);
	},

	/**
	 * Show the popup and ask where the page goes. Nothing is written before the answer, which
	 * can come before the page is read: `details.answer` is `{ target, tags }`, or null when
	 * the person wants none of it. `details.resolve` is there while the question is open.
	 */
	_ask(details) {
		// Nobody would see the question
		if (this.sessionDetails != details) return details.answer = null;
		details.answer = new Promise(resolve => details.resolve = resolve);
		this._show(details, { phase: 'ask' });
	},

	_answer(answer) {
		this.sessionDetails.resolve?.(answer);
		this.sessionDetails.resolve = null;
	},

	async _answered(details) {
		let answer = await details.answer;
		if (!answer) this._clearSession(details);
		return answer;
	},

	_shouldReopenProgressWindow(translatorID, options) {
		// We have already saved something on this page
		return this.sessionDetails.id
			// Same page (no history push)
			&& thePage().url == this.sessionDetails.url
			// Nor changed by its scripts, unless the question is still open
			&& (!this.sessionDetails.stale || this.sessionDetails.resolve)
			// Same translator
			&& translatorID == this.sessionDetails.translatorID
			// Not from the context menu, which always triggers a resave
			&& !options.resave
	},

	/**
	 * The papers were in the library, and the person left them as they are, or what they chose was
	 * refused. Nothing is saved then, and the next press asks again.
	 */
	_nothingSaved() {
		const { items } = this.sessionDetails;
		return !!items?.length && items.every(({ report, left }) => {
			return left && ['duplicate', 'other_version'].includes(report?.status);
		});
	},

	_onAttachmentProgress(details, attachment, progress, error) {
		// The library has this very file elsewhere: another try would end the same
		const refused = error?.value?.error == 'duplicate';
		Zotero.Messaging.sendMessage(
			"progressWindow.itemProgress",
			{
				sessionID: details.id,
				id: attachment.id,
				iconSrc: determineAttachmentIcon(attachment),
				title: attachment.title,
				parentItem: attachment.parentItem,
				progress,
				// What a browser says of a download that failed helps nobody
				error: error?.value?.message,
				refused,
				itemType: determineAttachmentType(attachment)
			}
		);
		// What the app says of the item changes with its PDF
		if (progress !== 100 && progress !== false) return;
		let item = details.items.find(item => item.id == attachment.parentItem);
		if (!item) return;
		if (refused) item.left = true;
		this._showItem(details, item);
	},

	/**
	 * Show an item as the app reports it: its title, key, what can be done about it.
	 */
	_showItem({ id, items }, item) {
		Zotero.Messaging.sendMessage(
			"progressWindow.itemProgress",
			{
				sessionID: id,
				id: item.id,
				iconSrc: Zotero.ItemTypes.getImageSrc(item.itemType),
				title: item.report?.title || item.title,
				progress: 100,
				itemsLoaded: items.length,
				itemType: item.itemType,
				report: item.report,
				// Whether the page has a PDF to put into an item that is there already
				offersPDF: !!(item.hasFile || item.attachments?.length)
			}
		);
	},

	/**
	 * Runs translation and attempts to save items to Zotero or Zotero account
	 * @param details {Object} the save: see _initSession
	 * @param translators {Array}
	 * @returns {Promise<*>}
	 */
	async translateAndSave(details, translators) {
		const sessionID = details.id;
		let itemsTotal = 0;
		let itemsSaved = 0;
		let cancelled = false;
		let failed;
		
		// Translate handlers
		const onSelect = async (obj, items, callback) => {
			clearTimeout(details.showTimer);
			// Another save began before there was a list to choose from
			if (this.sessionDetails != details) {
				cancelled = true;
				return callback(false);
			}
			// Close the progress window before displaying Select Items, or don't open it
			Zotero.Messaging.sendMessage("progressWindow.close", null);

			// The window asks where they go as well
			let chosen;
			try {
				chosen = await Zotero.Connector_Browser.onSelect(items);
			}
			catch (e) {
				// The translator has to have an answer: without one it waits for good
				failed = e;
				return callback(false);
			}
			var returnItems = chosen && chosen.items;
			cancelled = !returnItems || Zotero.Utilities.isEmpty(returnItems);
			details.listing = false;

			// If items were selected, reopen the save popup
			if (!cancelled) {
				details.resolve = null;
				details.answer = { target: chosen.target, tags: chosen.tags };
				// Record how many items are being saved so that progress window can know
				// when all top-level items are loaded
				itemsTotal = Object.keys(returnItems).length;
				itemsSaved = 0;
				this._show(details, { phase: 'saving', to: chosen.target });
			}
			// Another press may have brought it up before the window was there
			else if (this.sessionDetails == details) {
				Zotero.Messaging.sendMessage("progressWindow.close", null);
			}
			callback(returnItems);
		};
		const onItemSaving = (obj, item) => {
			itemsSaved += 1;
			// this relays an item from this tab to the top level of the window
			Zotero.Messaging.sendMessage(
				"progressWindow.itemProgress",
				{
					sessionID,
					id: item.id,
					iconSrc: Zotero.ItemTypes.getImageSrc(item.itemType),
					title: item.title,
					itemsLoaded: itemsSaved >= itemsTotal ? itemsSaved : false,
					itemType: item.itemType
				}
			);
		};
		const onTranslatorFallback = (oldTranslator, newTranslator) => {
			Zotero.debug(`Saving with ${oldTranslator.label} failed. Trying ${newTranslator.label}`);
			tellPopup(details, 'error', 'fallback', oldTranslator.label, newTranslator.label);
		}
		
		// Item saver handlers
		const onItemsSaved = () => {
			for (let item of items) this._showItem(details, item);
		}

		let options = {
			document,
			translators: translators.slice(),
			onSelect,
			onItemSaving,
			onTranslatorFallback
		};
		try {
			var { items, proxy, incomplete } = await Zotero.RemoteTranslate.translate(options);
		} catch (e) {
			// Some translators fail for want of a choice
			if (!cancelled && !failed) {
				// Never a web page in place of the paper without being asked: the popup offers it
				e.translation = true;
				throw e;
			}
		}
		if (failed) throw failed;
		if (cancelled) {
			this._clearSession(details);
			return null;
		}
		if (!items.length) {
			throw Object.assign(new Error('No items'), { translation: true });
		}
		details.items = items;
		details.missing = incomplete ? Math.max(0, itemsTotal - items.length) : 0;
		let itemType = translators[0].itemType;
		let itemSaver = new Zotero.ItemSaver({ sessionID, itemType, baseURI: document.location.href, proxy });
		details.itemSaver = itemSaver;
		// One that offers no list has not asked yet
		if (!details.answer) this._ask(details);
		itemSaver.answer = await this._answered(details);
		if (!itemSaver.answer) return null;
		return itemSaver.saveItems(items, this._onAttachmentProgress.bind(this, details), onItemsSaved)
	},

	/**
	 * Saves the page without a translator: a PDF as a file, anything else as a web page's record
	 */
	async saveAsWebpage(details, { title=thePage().title } = {}) {
		const { contentType } = thePage();
		const isTextLike = contentType.startsWith('text')
			|| contentType.includes('html');
		if (isTextLike) return this._saveAsWebpage(details, { title });
		if (contentType == 'application/pdf') return this._savePDF(details, { title });
		this._show(details, { phase: 'reading' });
		this._clearSession(details);
		tellPopup(details, 'done', false, 'onlyPDF');
	},

	/** A save that came to nothing: say why, and let the next press begin a new one. */
	_saveFailed(details, e) {
		this._clearSession(details);
		if (e.status === 0) {
			tellPopup(details, 'done', false, 'clientRequired');
		}
		else {
			tellPopup(details, 'done', false, 'unexpectedError', reason(e));
		}
	},

	async _saveAsWebpage(details, { title } = {}) {
		const sessionID = details.id;
		const { url, referrer } = thePage();
		// The app calls the item by its address
		let item = { id: url, itemType: 'webpage', title: title || url };
		details.items = [item];

		if (!details.answer) this._ask(details);
		Zotero.Messaging.sendMessage("progressWindow.itemProgress", {
			sessionID,
			id: item.id,
			iconSrc: Zotero.ItemTypes.getImageSrc('webpage'),
			title: item.title
		});

		let itemSaver = details.itemSaver = new Zotero.ItemSaver({ sessionID, baseURI: url });
		itemSaver._items = [item];
		const answer = await this._answered(details);
		if (!answer) return null;
		try {
			await itemSaver.take(Zotero.Connector.callMethod({ method: "saveSnapshot", timeout: 180e3 },
				{ sessionID, url, referrer, title: item.title, ...answer }));
			this._showItem(details, item);
			tellPopup(details, 'done', true);
		} catch (e) {
			this._saveFailed(details, e);
			throw e;
		}
	},

	/**
	 * A PDF on its own, which the app finds the paper of.
	 */
	async _savePDF(details, { title } = {}) {
		const sessionID = details.id;
		const { url, contentType, referrer, tabID } = thePage();
		// document.title is empty on Safari
		if (!title) {
			title = new URL(url).pathname.split('/').pop();
			// As it is where a % in it stands for itself
			try { title = decodeURIComponent(title); } catch (e) {}
		}
		let item = { id: 'pdf', itemType: 'attachment-pdf', title };
		details.items = [item];

		if (!details.answer) this._ask(details);
		Zotero.Messaging.sendMessage("progressWindow.itemProgress", {
			sessionID,
			id: item.id,
			iconSrc: Zotero.ItemTypes.getImageSrc('attachment-pdf'),
			title,
			progress: 0,
			itemType: Zotero.getString('itemType_pdf')
		});

		let attachment = {
			id: item.id,
			url,
			mimeType: contentType,
			title,
			linkMode: "imported_url",
			referrer,
			tabID
		};
		let itemSaver = details.itemSaver = new Zotero.ItemSaver({ sessionID, baseURI: attachment.url });
		itemSaver._items = [item];
		const answer = await this._answered(details);
		if (!answer) return null;
		Object.assign(attachment, answer);
		try {
			await Zotero.ItemSaver.fetchAttachmentSafari(attachment);
			await itemSaver.take(Zotero.ItemSaver.saveStandaloneAttachmentToZotero(attachment, sessionID));
			// The app has the file and keeps it until it is told what to do with it
			item.itemType = item.report.itemType;
			item.hasFile = true;
			this._showItem(details, item);
			tellPopup(details, 'done', true);
		} catch (e) {
			this._saveFailed(details, e);
			throw e;
		}
	},

	/**
	 * What the person says in the popup about one item. Every frame gets this: the one that saved
	 * knows the session.
	 *
	 * @param {Object} data
	 * @param {String} data.sessionID
	 * @param {String} data.action - `save` (with `target` and `tags`) or `cancel`, to where it
	 *     goes; `choose` (with `choice`: replace, version, new, cancel),
	 *     `retry`, `retryPDF`, `show`, or `webpage` (with `target` and `tags`) after the page's
	 *     details couldn't be read
	 * @param {String} [data.id] - the item's
	 */
	async onAct({ sessionID, action, choice, id, target, tags }) {
		if (action == 'webpage') {
			if (this._failedSession != sessionID) return;
			this._failedSession = null;
			// The popup's place and tags are for it, and it has nothing more to ask
			const details = this._initSession('webpage', {});
			Object.assign(details, { id: sessionID, answer: { target, tags } });
			return this.saveAsWebpage(details);
		}
		if (action == 'save' || action == 'cancel') {
			const details = this.sessionDetails;
			if (details.id != sessionID) return;
			this._answer(action == 'save' ? { target, tags } : null);
			// The page may still be being read, and the next press begins anew
			if (action == 'cancel') this._clearSession(details);
			return;
		}
		if (!sessionID || this.sessionDetails.id != sessionID) return;
		const details = this.sessionDetails;
		const { itemSaver, items } = details;
		let item = items?.find(item => item.id == id);
		if (!item) return;
		const call = (method, more = {}) => Zotero.Connector.callMethod(
			{ method, timeout: 180e3 }, { sessionID, itemID: id, ...more });
		try {
			if (action == 'show') {
				await call('show');
				return Zotero.Lanti.open();
			}
			if (action == 'choose') {
				await itemSaver.take(call('choose', { choice }));
				item.left = choice == 'cancel';
			}
			else if (action == 'retry') await itemSaver.take(call('retry'));
			this._showItem(details, item);
			const wantsPDF = action == 'retryPDF'
				|| action == 'choose' && choice != 'cancel' && !item.hasFile
				|| action == 'retry' && item.report.status == 'created';
			if (wantsPDF && item.attachments?.length) {
				await itemSaver.savePDFs([item], this._onAttachmentProgress.bind(this, details));
			}
			tellPopup(details, 'done', true);
		}
		catch (e) {
			Zotero.logError(e);
			// The item is as it was: its buttons come back, with why
			this._showItem(details, item);
			tellPopup(details, 'error', ...(e.status === 0 ? ['clientRequired'] : ['unexpectedError', reason(e)]));
		}
	},

	/**
	 * Entry point for translation initiated by clicking on the Zotero button or via the
	 * browser extension context menu by selecting a specific translator or saving
	 * with selection as a note.
	 */
	async onTranslate(translatorID, options={}) {
		// The page may be read again while the app opens, and then have others
		const known = this.translators;
		let result = await Zotero.Inject.checkActionToServer();
		if (!result) return;
		let translatorIndex = known.findIndex(t => t.translatorID === translatorID);
		let translator = known[translatorIndex];
		Zotero.debug(`PageSaving.onTranslate: Translating with ${translator.label}, ${JSON.stringify(options)}`);
		
		if (this._nothingSaved()) options.resave = true;
		
		// In some cases, we just reopen the popup instead of saving again
		if (this._shouldReopenProgressWindow(translatorID, options)) {
			const last = this.sessionDetails;
			// Each save on multiple is a new session, but one list to choose from is enough
			if (last.listing) {
				const open = await Zotero.Lanti.front('itemSelector/itemSelector.html');
				// The page is still being read for it
				if (!open && last.listing) this._show(last, { phase: 'reading' });
				return;
			}
			if (translator.itemType != 'multiple') {
				Zotero.debug(`PageSaving.onTranslate: Reopening popup`);
				return tellPopup(last, 'show');
			}
		}

		// Whatever isn't shown again is a new session
		const details = this._initSession(translatorID, options);

		// If we're likely to show the Select Items window, delay the opening of the
		// popup until we've had a chance to hide it (which happens in the 'select'
		// callback in progressWindow_inject.js). That window asks for a list, so here it only
		// says that the page is being read.
		let delay = translator.itemType == 'multiple' ? 100 : 0;
		// If tab is not focused (e.g. when saving multiple), setTimeout with 0 delay actually waits for
		// a long time, probably due to how non-focused tabs are deprioritized in the event loop and causes
		// the progress window to not be displayed/updated properly
		if (delay) {
			details.listing = true;
			details.showTimer = setTimeout(() => this._show(details, { phase: 'reading' }), delay);
		}
		else {
			this._ask(details);
		}
		
		try {
			let translators = known.slice(translatorIndex);
			// If no fallback on failure, only provide the selected translator
			if (!options.fallbackOnFailure) {
				translators = translators.slice(0, 1)
			}
			let items = await this.translateAndSave(details, translators);
			if (!items) return;
			if (details.missing) tellPopup(details, 'error', 'missing', details.missing);
			tellPopup(details, 'done', true);
			return items;
		} catch (e) {
			Zotero.logError(e);
			// Another save has taken its place, in the popup as well
			if (this.sessionDetails != details) return;
			this._failedSession = details.id;
			// It failed before there was a list, and the popup may not be there yet to say so
			if (details.listing) this._show(details, { phase: 'reading' });
			// Clear session details on failure, so another save click tries again
			this._clearSession(details);
			// We delay opening the progressWindow for multiple items so we don't have to flash it
			// for the select dialog. But it comes back to bite us in the butt if a translation
			// error occurs immediately since the below command will execute before the progressWindow show,
			// and then the delayed progressWindow.show will pop up another empty progress window.
			// Cannot have that!
			await Zotero.Promise.delay(500);
			const isAccessLimitingTranslator = SITE_ACCESS_LIMIT_TRANSLATORS.has(translator.translatorID);
			const errorMessage = e.toString();
			let statusCode = '';
			try {
				statusCode = errorMessage.match(/status code ([0-9]{3})/)[1];
			} catch (e) {}
			const isHTTPErrorForbidden = statusCode == '403';
			const isHTTPErrorTooManyRequests = statusCode == '429';
			if ((isAccessLimitingTranslator && isHTTPErrorForbidden) || isHTTPErrorTooManyRequests) {
				tellPopup(details, 'done', false, 'siteAccessLimits', translator.label);
			}
			else if (e.translation) {
				tellPopup(details, 'done', false);
			}
			else {
				this._saveFailed(details, e);
			}
		}
	},

	/**
	 * Entry point for clicking on the Zotero button to save when no translators are available
	 */
	async onSaveAsWebpage([ title=thePage().title, options={} ]) {
		const { url } = thePage();
		var result = await Zotero.Inject.checkActionToServer();
		if (!result) return;
		// Another page was brought in while the app was opening
		if (thePage().url != url) title = thePage().title;

		Zotero.debug(`PageSaving.onSaveAsWebpage: Saving webpage, ${JSON.stringify(options)}`);

		var translatorID = 'webpage';
		if (this._nothingSaved()) options.resave = true;
		
		// In some cases, we just reopen the popup instead of saving again
		if (this._shouldReopenProgressWindow(translatorID, options)) {
			Zotero.debug(`PageSaving.onSaveAsWebpage: Reopening popup`);
			return tellPopup(this.sessionDetails, 'show');
		}
		
		return await this.saveAsWebpage(this._initSession(translatorID, options), { title });
	}
}

Zotero.PageSaving = PageSaving;
