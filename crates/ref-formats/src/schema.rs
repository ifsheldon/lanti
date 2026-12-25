//! Zotero's item schema, the part the lookup needs: which fields each item type has (and the base
//! field a type-specific one stands for, `university>publisher`), its creator types with the
//! primary one first, and the CSL-JSON mappings `itemFromCSLJSON` reads. Copied as data from
//! Zotero's `schema.json` (schema version 40; the file states no copyright line of its own), part
//! of Zotero, licensed under the GNU Affero General Public License, version 3 or later.
//!
//! Attachments, notes and annotations are left out: no lookup makes them.

/// Each item type: its fields in the schema's order, `field` or `field>base`; its creator types,
/// the primary one first.
pub const ITEM_TYPES: &[(&str, &str, &str)] = &[
    ("artwork", "title abstractNote artworkMedium>medium artworkSize date eventPlace DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "artist contributor"),
    ("audioRecording", "title abstractNote audioRecordingFormat>medium seriesTitle volume numberOfVolumes label>publisher place date runningTime ISBN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "performer originalCreator composer wordsBy translator contributor"),
    ("bill", "title abstractNote billNumber>number code codeVolume>volume section codePages>pages legislativeBody>authority session history date DOI citationKey url accessDate shortTitle language rights extra", "sponsor cosponsor contributor"),
    ("blogPost", "title abstractNote blogTitle>publicationTitle websiteType>type date DOI citationKey url accessDate ISSN shortTitle language rights extra", "author translator commenter contributor"),
    ("book", "title abstractNote series seriesNumber volume numberOfVolumes edition date publisher place originalDate originalPublisher originalPlace format>medium numPages ISBN DOI citationKey url accessDate ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator seriesEditor"),
    ("bookSection", "title abstractNote bookTitle>publicationTitle series seriesNumber volume numberOfVolumes edition date publisher place originalDate originalPublisher originalPlace format>medium pages ISBN DOI citationKey url accessDate ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor bookAuthor translator seriesEditor"),
    ("case", "caseName>title abstractNote court>authority dateDecided>date docketNumber>number reporter reporterVolume>volume firstPage>pages history DOI citationKey url accessDate shortTitle language rights extra", "author counsel contributor"),
    ("computerProgram", "title abstractNote seriesTitle versionNumber date system company>publisher place programmingLanguage rights citationKey url accessDate DOI ISBN archive archiveLocation libraryCatalog callNumber shortTitle extra", "programmer contributor"),
    ("conferencePaper", "title abstractNote proceedingsTitle>publicationTitle conferenceName publisher place date eventPlace volume issue numberOfVolumes pages series seriesNumber DOI ISBN citationKey url accessDate ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator seriesEditor"),
    ("dataset", "title abstractNote identifier>number type versionNumber date repository>publisher repositoryLocation>place format>medium DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor"),
    ("dictionaryEntry", "title abstractNote dictionaryTitle>publicationTitle series seriesNumber volume numberOfVolumes edition date publisher place pages ISBN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator seriesEditor"),
    ("document", "title abstractNote type date publisher place DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator reviewedAuthor"),
    ("email", "subject>title abstractNote date DOI citationKey url accessDate shortTitle language rights extra", "author translator contributor recipient"),
    ("encyclopediaArticle", "title abstractNote encyclopediaTitle>publicationTitle series seriesNumber volume numberOfVolumes edition date publisher place pages ISBN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator seriesEditor"),
    ("film", "title abstractNote distributor>publisher place date genre>type videoRecordingFormat>medium runningTime DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "director producer scriptwriter castMember host guest narrator translator contributor"),
    ("forumPost", "title abstractNote forumTitle>publicationTitle postType>type date DOI citationKey url accessDate shortTitle language rights extra", "author contributor"),
    ("hearing", "title abstractNote committee publisher numberOfVolumes documentNumber>number pages legislativeBody>authority session history date place DOI citationKey url accessDate shortTitle language rights extra", "contributor"),
    ("instantMessage", "title abstractNote date DOI citationKey url accessDate shortTitle language rights extra", "author contributor recipient"),
    ("interview", "title abstractNote interviewMedium>medium date publisher place DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "interviewee contributor interviewer translator"),
    ("journalArticle", "title abstractNote publicationTitle publisher place date volume issue section partNumber partTitle pages series seriesTitle seriesText journalAbbreviation DOI citationKey url accessDate PMID PMCID ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator reviewedAuthor"),
    ("letter", "title abstractNote letterType>type date eventPlace DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author recipient contributor translator"),
    ("magazineArticle", "title abstractNote publicationTitle publisher place date volume issue pages ISSN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor translator reviewedAuthor"),
    ("manuscript", "title abstractNote manuscriptType>type institution>publisher place date numPages number DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor translator"),
    ("map", "title abstractNote mapType>type scale seriesTitle edition publisher place date DOI ISBN citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "cartographer contributor seriesEditor"),
    ("newspaperArticle", "title abstractNote publicationTitle publisher place date volume issue edition section pages ISSN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor translator reviewedAuthor"),
    ("patent", "title abstractNote place country assignee issuingAuthority>authority patentNumber>number filingDate pages applicationNumber priorityNumbers issueDate>date priorityDate>originalDate references legalStatus>status DOI citationKey url accessDate shortTitle language rights extra", "inventor attorneyAgent contributor"),
    ("podcast", "title abstractNote seriesTitle episodeNumber>number audioFileType>medium date publisher place runningTime DOI citationKey url accessDate shortTitle language rights extra", "podcaster guest producer executiveProducer seriesCreator director scriptwriter castMember translator contributor"),
    ("preprint", "title abstractNote genre>type repository>publisher archiveID>number place date series seriesNumber DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor editor translator reviewedAuthor"),
    ("presentation", "title abstractNote presentationType>type date meetingName place series sessionTitle>publicationTitle DOI citationKey url accessDate shortTitle language rights extra", "presenter chair organizer contributor translator"),
    ("radioBroadcast", "title abstractNote programTitle>publicationTitle episodeNumber>number audioRecordingFormat>medium network>publisher place date runningTime DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "creator host guest producer executiveProducer seriesCreator director scriptwriter castMember translator contributor"),
    ("report", "title abstractNote reportNumber>number reportType>type institution>publisher place date seriesTitle seriesNumber pages DOI ISBN citationKey url accessDate ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author editor contributor translator seriesEditor"),
    ("standard", "title abstractNote organization>authority committee type number versionNumber edition status date publisher place partNumber partTitle ISBN DOI citationKey url accessDate archive archiveLocation shortTitle numPages language libraryCatalog callNumber rights extra", "author editor contributor"),
    ("statute", "nameOfAct>title abstractNote code codeNumber publicLawNumber>number dateEnacted>date pages section session history DOI citationKey url accessDate shortTitle language rights extra", "author contributor"),
    ("thesis", "title abstractNote thesisType>type university>publisher place date series seriesNumber numPages DOI ISBN citationKey url accessDate ISSN archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "author contributor"),
    ("tvBroadcast", "title abstractNote programTitle>publicationTitle episodeNumber>number videoRecordingFormat>medium network>publisher place date runningTime DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "director producer executiveProducer seriesCreator scriptwriter castMember host guest narrator translator contributor"),
    ("videoRecording", "title abstractNote videoRecordingFormat>medium seriesTitle volume numberOfVolumes studio>publisher place date runningTime ISBN DOI citationKey url accessDate archive archiveLocation shortTitle language libraryCatalog callNumber rights extra", "creator director producer scriptwriter executiveProducer castMember host guest narrator translator contributor"),
    ("webpage", "title abstractNote websiteTitle>publicationTitle websiteType>type date publisher place DOI citationKey url accessDate shortTitle language rights extra", "author contributor translator"),
];

/// CSL type → the Zotero item types it stands for, the first one taken on import.
pub const CSL_TYPES: &[(&str, &str)] = &[
    ("article", "preprint"),
    ("article-journal", "journalArticle"),
    ("article-magazine", "magazineArticle"),
    ("article-newspaper", "newspaperArticle"),
    ("bill", "bill"),
    ("book", "book"),
    ("broadcast", "podcast tvBroadcast radioBroadcast"),
    ("chapter", "bookSection"),
    ("dataset", "dataset"),
    ("document", "document attachment note"),
    ("entry-dictionary", "dictionaryEntry"),
    ("entry-encyclopedia", "encyclopediaArticle"),
    ("graphic", "artwork"),
    ("hearing", "hearing"),
    ("interview", "interview"),
    ("legal_case", "case"),
    ("legislation", "statute"),
    ("manuscript", "manuscript"),
    ("map", "map"),
    ("motion_picture", "film videoRecording"),
    ("paper-conference", "conferencePaper"),
    ("patent", "patent"),
    ("personal_communication", "letter email instantMessage"),
    ("post", "forumPost"),
    ("post-weblog", "blogPost"),
    ("report", "report"),
    ("software", "computerProgram"),
    ("song", "audioRecording"),
    ("speech", "presentation"),
    ("standard", "standard"),
    ("thesis", "thesis"),
    ("webpage", "webpage"),
];

/// CSL text variable → the Zotero fields it may fill, tried in order (the schema's order).
pub const CSL_TEXT: &[(&str, &str)] = &[
    ("abstract", "abstractNote"),
    ("archive", "archive"),
    ("archive_location", "archiveLocation"),
    ("authority", "authority"),
    ("call-number", "callNumber applicationNumber"),
    ("chapter-number", "session"),
    ("citation-key", "citationKey"),
    ("collection-number", "seriesNumber"),
    ("collection-title", "seriesTitle series"),
    ("container-title", "publicationTitle reporter code"),
    ("dimensions", "artworkSize runningTime"),
    ("DOI", "DOI"),
    ("edition", "edition"),
    ("event-place", "eventPlace"),
    ("event-title", "meetingName conferenceName"),
    ("genre", "type programmingLanguage"),
    ("ISBN", "ISBN"),
    ("ISSN", "ISSN"),
    ("issue", "issue priorityNumbers"),
    ("journalAbbreviation", "journalAbbreviation"),
    ("language", "language"),
    ("license", "rights"),
    ("medium", "medium system"),
    ("note", "extra"),
    ("number", "number"),
    ("number-of-pages", "numPages"),
    ("number-of-volumes", "numberOfVolumes"),
    ("original-publisher", "originalPublisher"),
    ("original-publisher-place", "originalPlace"),
    ("part-number", "partNumber"),
    ("part-title", "partTitle"),
    ("page", "pages"),
    ("PMID", "PMID"),
    ("PMCID", "PMCID"),
    ("publisher", "publisher"),
    ("publisher-place", "place"),
    ("references", "history references"),
    ("scale", "scale"),
    ("section", "section committee"),
    ("shortTitle", "shortTitle"),
    ("source", "libraryCatalog"),
    ("status", "status"),
    ("title", "title"),
    ("title-short", "shortTitle"),
    ("URL", "url"),
    ("version", "versionNumber"),
    ("volume", "volume codeNumber"),
];

/// CSL date variable → Zotero field.
pub const CSL_DATES: &[(&str, &str)] = &[
    ("accessed", "accessDate"),
    ("issued", "date"),
    ("submitted", "filingDate"),
    ("original-date", "originalDate"),
];

/// Zotero creator type → CSL name variable, in the schema's order.
pub const CSL_NAMES: &[(&str, &str)] = &[
    ("author", "author"),
    ("bookAuthor", "container-author"),
    ("chair", "chair"),
    ("castMember", "performer"),
    ("composer", "composer"),
    ("contributor", "contributor"),
    ("creator", "author"),
    ("director", "director"),
    ("editor", "editor"),
    ("executiveProducer", "executive-producer"),
    ("guest", "guest"),
    ("host", "host"),
    ("interviewer", "interviewer"),
    ("narrator", "narrator"),
    ("originalCreator", "original-author"),
    ("organizer", "organizer"),
    ("podcaster", "host"),
    ("producer", "producer"),
    ("recipient", "recipient"),
    ("reviewedAuthor", "reviewed-author"),
    ("seriesCreator", "series-creator"),
    ("seriesEditor", "collection-editor"),
    ("scriptwriter", "script-writer"),
    ("translator", "translator"),
];

/// Whether a field's value is a date, of any kind an item type has.
pub fn is_date_field(name: &str) -> bool {
    matches!(name, "date" | "accessDate" | "originalDate" | "filingDate" | "issueDate" | "priorityDate" | "dateEnacted" | "dateDecided")
}

pub fn item_type(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    ITEM_TYPES.iter().find(|t| t.0 == name)
}

fn type_fields(ty: &str) -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
    item_type(ty).into_iter().flat_map(|t| t.1.split(' ')).filter(|f| !f.is_empty()).map(|f| match f.split_once('>') {
        Some((f, b)) => (f, Some(b)),
        None => (f, None),
    })
}

/// `Zotero.ItemFields.isValidForType`: the type has this field under this name.
pub fn field_valid(field: &str, ty: &str) -> bool {
    type_fields(ty).any(|(f, _)| f == field)
}

/// The type has this field, or one of its own that stands for it as a base field.
pub(crate) fn field_or_base_valid(field: &str, ty: &str) -> bool {
    field_valid(field, ty) || specific_for_base(ty, field).is_some()
}

/// `getFieldIDFromTypeAndBase`: the type's own field standing for base field `base`.
pub(crate) fn specific_for_base(ty: &str, base: &str) -> Option<&'static str> {
    type_fields(ty).find(|(_, b)| *b == Some(base)).map(|(f, _)| f)
}

/// The base field a type's own field stands for (`publisher` for a thesis's `university`), or the
/// field itself when it stands for none.
pub fn base_field<'a>(ty: &str, field: &'a str) -> &'a str {
    type_fields(ty).find(|(f, _)| *f == field).and_then(|(_, b)| b).unwrap_or(field)
}

/// A field Zotero knows (any type's, or a base field).
pub(crate) fn is_field(name: &str) -> bool {
    ITEM_TYPES.iter().any(|t| t.1.split(' ').any(|f| f == name || f.split_once('>').is_some_and(|(a, b)| a == name || b == name)))
}

pub(crate) fn is_creator_type(name: &str) -> bool {
    ITEM_TYPES.iter().any(|t| t.2.split(' ').any(|c| c == name))
}

/// The type's primary creator type (`author`, `programmer`...).
pub fn primary_creator(ty: &str) -> &'static str {
    item_type(ty).and_then(|t| t.2.split(' ').next()).unwrap_or("author")
}

pub fn creator_valid_for(kind: &str, ty: &str) -> bool {
    item_type(ty).is_some_and(|t| t.2.split(' ').any(|c| c == kind))
}
