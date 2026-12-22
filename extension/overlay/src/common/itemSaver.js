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

/**
 * Save translated items in JSON format
 *
 * @constructor
 * @param {Object} options
 *         <li>proxy - A proxy to deproxify item URLs</li>
 *         <li>baseURI - URI to which attachment paths should be relative</li>
 *         <li>sessionID - A sessionID for the save session to allow changes later</li>
 */
let ItemSaver = function(options) {
	this.newItems = [];
	this._sessionID = options.sessionID;
	this._proxy = options.proxy;
	this._baseURI = options.baseURI;
	this._itemType = options.itemType;
	this._items = [];
	
	// Add listener for callbacks, but only for Safari or the bookmarklet. In Chrome, we
	// (have to) save attachments from the inject page.
	if(Zotero.Messaging && !ItemSaver._attachmentCallbackListenerAdded
			&& Zotero.isSafari) {
		Zotero.Messaging.addMessageListener("attachmentCallback", function(data) {
			var id = data[0],
				status = data[1];
			var callback = ItemSaver._attachmentCallbacks[id];
			if(callback) {
				if(status === false || status === 100) {
					delete ItemSaver._attachmentCallbacks[id];
				} else {
					data[1] = 50+data[1]/2;
				}
				callback(data[1], data[2]);
			}
		});
		ItemSaver._attachmentCallbackListenerAdded = true;
	}
}
ItemSaver._attachmentCallbackListenerAdded = false;
ItemSaver._attachmentCallbacks = {};

ItemSaver.prototype = {
	/**
	 * Saves items to Standalone or the server
	 * @param items Items in Zotero.Item.toArray() format
	 * @param {Function} [attachmentCallback] A callback that receives information about attachment
	 *     save progress. The callback will be called as attachmentCallback(attachment, false, error)
	 *     on failure or attachmentCallback(attachment, progressPercent) periodically during saving.
	 * @param {Function} [itemsDoneCallback] A callback that receives progress for top-item saving.
	 */
	saveItems: async function (items, attachmentCallback, itemsDoneCallback=()=>0) {
		Zotero.debug(`ItemSaver.saveItems: Saving ${items.length} items`);
		return this._saveToZotero(items, attachmentCallback, itemsDoneCallback);
	},
	
	_saveToZotero: async function (items, attachmentCallback, itemsDoneCallback=()=>0) {
		this._items = items;
		var payload = {
			sessionID: this._sessionID,
			uri: this._baseURI,
		};
		payload.proxy = this._proxy && this._proxy.toJSON();

		// If saving via a translator on a pdf page, we add that page as an attachment
		// At time of implementation this only happens for DOI translators
		if (items.length === 1 && document.contentType === 'application/pdf') {
			// Remove any pdf attachments added by the translator
			items[0].attachments = items[0].attachments.filter(attachment => attachment.mimeType !== 'application/pdf');
			items[0].attachments.push({
				title: 'Full Text PDF',
				url: document.location.href,
				mimeType: document.contentType,
				referrer: new URL(document.location.href).origin,
			})
		}

		for (let item of items) {
			item.id = item.id || Zotero.Utilities.randomString(8);
			
			// Prepare attachments for saving
			let hasPDF = false;
			item.attachments = item.attachments.filter((attachment) => {
				// Some translators (e.g. COinS) produce attachments without URLs
				if (!attachment.url) return false;
				attachment.mimeType = attachment.mimeType || '';
				if (!attachment.title) attachment.title = attachment.mimeType ? attachment.mimeType + ' Attachment' : 'Attachment';
				attachment.id = attachment.id || Zotero.Utilities.randomString(8);
				attachment.parentItem = item.id;
				this._setAttachmentReferer(attachment);

				// An item keeps one PDF: the first is the paper, what follows is supplements.
				// No snapshots, no links.
				if (attachment.mimeType !== 'application/pdf' || attachment.snapshot === false || hasPDF) return false;
				hasPDF = true;
				return true;
			});
		}
		
		payload.items = Zotero.Utilities.deepCopy(items);

		// The PDFs follow, each for its item
		for (let item of payload.items) {
			item.attachments = [];
		}
		
		let report;
		try {
			// Looking a paper up can take a while, and a list of them longer
			report = await Zotero.Connector.callMethod({ method: "saveItems", timeout: 300e3 }, payload);
		}
		catch (e) {
			// None could be saved: each says why, and can be tried again
			if (!Array.isArray(e.value?.items)) throw e;
			report = e.value;
		}
		this.take(report);
		// Update UI for top-level items
		itemsDoneCallback(items);
		await this.savePDFs(items.filter(item => item.report?.status == 'created'), attachmentCallback);
		return items;
	},

	/**
	 * What became of each item, as the app says it: kept as `item.report`.
	 */
	take(report) {
		const made = this._items.some(item => item.report?.status == 'created');
		for (let item of this._items) {
			let r = report.items?.find(r => r.id == item.id);
			if (r) item.report = r;
		}
		if (!made && report.items?.some(r => r.status == 'created')) {
			Zotero.Messaging.sendMessage("progressWindow.sessionCreated", { sessionID: this._sessionID, target: report.target });
		}
	},

	/**
	 * Fetch the items' PDFs (in the background page) and give them to the app, one after another:
	 * a site that sees many asked for at once stops answering.
	 */
	async savePDFs(items, attachmentCallback) {
		for (let item of items) {
			for (let attachment of item.attachments) attachmentCallback(attachment, 0);
		}
		for (let item of items) {
			for (let attachment of item.attachments) {
				try {
					Zotero.debug(`ItemSaver.savePDFs: Saving attachment ${attachment.url}`);
					attachmentCallback(attachment, 0);
					// Safari background page fetch doesn't send user's cookies, so we try to
					// fetch the attachment in the content script
					await ItemSaver.fetchAttachmentSafari(attachment);
					item.report = await Zotero.ItemSaver.saveAttachmentToZotero(attachment, this._sessionID);
					attachmentCallback(attachment, 100);
				}
				catch (e) {
					Zotero.debug(`ItemSaver.savePDFs: Failed to save attachment ${attachment.url}: ${e}`);
					Zotero.logError(e);
					attachmentCallback(attachment, false, e);
				}
			}
		}
	},

	/**
	 * Return true if the attachment URL fuzzy matches the window location
	 *
	 * @param {String} attachmentURL
	 * @return {Boolean}
	 */
	_urlMatchesLocation: function(attachmentURL) {
		// Complete match
		if (attachmentURL === this._baseURI) {
			return true;
		}
		// Translators control the attachment URL and historically that URL was passed to
		// the client to save a snapshot. Here we are trying to detect if the attachment URL
		// has query params that are a subset of the current URL. So for example:
		// 
		// Attachment URL: /records?id=1234 would match the following:
		// 
		// Current URL: /records?id=1234#abstract
		// Current URL: /records?id=1234&utm_source=search
		// Current URL: /records?utm_source=search&id=1234
		//
		// But not match:
		//
		// Current URL: /records
		// Current URL: /records?utm_source=search
		// Current URL: /records?id=5678
		const url = new URL(attachmentURL);
		const targetUrl = new URL(this._baseURI);
		if (url.protocol + url.host + url.pathname === targetUrl.protocol + targetUrl.host
				+ targetUrl.pathname) {
			for (const [param, value] of url.searchParams) {
				if (targetUrl.searchParams.get(param) !== value) {
					return false;
				}
			}

			return true;
		}

		return false;
	},

	_setAttachmentReferer(attachment) {
		const url = new URL(document.location.href);

		try {
			// Might throw if attachment.url is invalid/undefined
			const attachmentUrl = new URL(attachment.url);
			const sameOrigin = attachmentUrl.origin === url.origin && attachmentUrl.scheme === url.scheme;
			attachment.referrer = sameOrigin ? url.href : url.origin;
		} catch (e) {
			attachment.referrer = url.origin;
		}
	},
	
};

/**
 * Fetches an attachment in Safari content script.
 * 
 * Background page xhr on Safari doesn't send user's cookies, so we try to
 * fetch the attachment in the content script.
 * @param {Object} attachment
 */
ItemSaver.fetchAttachmentSafari = async function(attachment) {
	if (!Zotero.isSafari) return;
	let options = { responseType: "arraybuffer", timeout: 60000, forceInject: true };
	let xhr;
	try {
		xhr = await Zotero.HTTP.request("GET", attachment.url, options);
	}
	catch (e) {
		Zotero.debug(`Failed to fetch attachment in safari content script: ${attachment.url}`);
		return;
	}
	let { contentType } = Zotero.Utilities.Connector.getContentTypeFromXHR(xhr);

	const mimeTypeMatches = attachment.mimeType.toLowerCase() === contentType.toLowerCase()
	const serverIsOctetStream = contentType.toLowerCase() === 'application/octet-stream'
	if (mimeTypeMatches || serverIsOctetStream) {
		Zotero.debug(`Fetched an attachment in safari content script: ${attachment.url}`);
		attachment.data = Zotero.Utilities.Connector.arrayBufferToBase64(xhr.response);
	}
}

Zotero.ItemSaver = ItemSaver;
