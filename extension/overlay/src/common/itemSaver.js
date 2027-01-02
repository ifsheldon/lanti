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

/** What an item keeps of its paper, the one it would rather have first */
const PAPER_TYPES = ['application/pdf', 'application/epub+zip'];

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
	this._sessionID = options.sessionID;
	this._proxy = options.proxy;
	this._baseURI = options.baseURI;
	this._items = [];
}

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
		this._items = items;
		var payload = {
			sessionID: this._sessionID,
			uri: this._baseURI,
		};
		payload.proxy = this._proxy && this._proxy.toJSON();
		// What the person chose: see PageSaving._ask
		Object.assign(payload, this.answer);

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
			item.attachments = item.attachments.filter((attachment) => {
				// Some translators (e.g. COinS) produce attachments without URLs
				if (!attachment.url) return false;
				attachment.mimeType = attachment.mimeType || '';
				if (!attachment.title) attachment.title = attachment.mimeType ? attachment.mimeType + ' Attachment' : 'Attachment';
				attachment.id = attachment.id || Zotero.Utilities.randomString(8);
				attachment.parentItem = item.id;
				this._setAttachmentReferer(attachment);

				// No snapshots, no links.
				return PAPER_TYPES.includes(attachment.mimeType) && attachment.snapshot !== false;
			});
			// An item keeps one file: the first PDF is the paper, what follows is supplements. Where
			// there is none, the first EPUB.
			const paper = PAPER_TYPES.map(type => item.attachments.find(a => a.mimeType === type)).find(Boolean);
			item.attachments = paper ? [paper] : [];
		}
		
		payload.items = Zotero.Utilities.deepCopy(items);

		// The PDFs follow, each for its item
		for (let item of payload.items) {
			item.attachments = [];
		}
		
		// Nothing is looked up for it, but the disk may be slow and the list long
		await this.take(Zotero.Connector.callMethod({ method: "saveItems", timeout: 300e3 }, payload));
		// Update UI for top-level items
		itemsDoneCallback(items);
		await this.savePDFs(items.filter(item => item.report?.status == 'created'), attachmentCallback);
		return items;
	},

	/**
	 * What became of each item, as the app says it: kept as `item.report`.
	 *
	 * @param {Promise<Object>} answer - the app's
	 */
	async take(answer) {
		let report;
		try {
			report = await answer;
		}
		catch (e) {
			// None could be saved: each says why, and can be tried again
			if (!Array.isArray(e.value?.items)) throw e;
			report = e.value;
		}
		for (let item of this._items) {
			let r = report.items?.find(r => r.id == item.id);
			if (r) item.report = r;
		}
	},

	/**
	 * Fetch the items' PDFs (in the background page) and give them to the app. All are asked for at
	 * once, and the background page takes them one after another: what is still waiting there comes
	 * even when this page is left.
	 */
	async savePDFs(items, attachmentCallback) {
		let all = items.flatMap(item => item.attachments.map(attachment => ({ item, attachment })));
		for (let { attachment } of all) attachmentCallback(attachment, 0);
		const save = async ({ item, attachment }) => {
			try {
				Zotero.debug(`ItemSaver.savePDFs: Saving attachment ${attachment.url}`);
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
		};
		if (Zotero.isSafari) {
			// Fetched here, in the page: a site that sees many asked for at once stops answering
			for (let one of all) await save(one);
		}
		else {
			await Promise.all(all.map(save));
		}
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
