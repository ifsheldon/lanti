# Bibliothek ordnen

Die Bibliothek hat drei Teile: links Sammlungen und Schlagwörter, in der Mitte die Artikelliste und rechts die Details des ausgewählten Artikels.

## Sammlungen {#collections}

Sammlungen sind Ordner und können ineinander liegen.

- **Anlegen:** Klicke links neben „Sammlungen“ auf +. Soll sie in einer anderen liegen, klicke mit der rechten Maustaste auf diese und wähle „Neue Sammlung“.
- **Artikel hineinlegen:** Zieh sie aus der Liste auf die Sammlung, oder schneide sie aus und füge sie dort ein.
- **Artikel herausnehmen:** Klicke mit der rechten Maustaste auf einen Artikel und wähle „Aus ‚…‘ entfernen“. Er bleibt in der Bibliothek, nur nicht in dieser Sammlung.

Ein Name darf kein `/ \ : * ? " < > |` enthalten, damit der Ordner auf jedem System funktioniert.

## Ein Artikel in mehreren Sammlungen {#links}

Dafür gibt es Verknüpfungen. Klicke mit der rechten Maustaste auf den Artikel, wähle „Verknüpfung hinzufügen zu“ und dann eine Sammlung. Oder halte Alt (am Mac die Wahltaste) gedrückt, während du den Artikel auf einer Sammlung ablegst.

Eine Verknüpfung ist derselbe Artikel. Egal in welcher Sammlung du ihn öffnest: Deine Hervorhebungen und Änderungen sind überall da.

**Eine Kopie ist etwas anderes.** Sie ist ein weiterer Eintrag mit eigenem Zitierschlüssel, und von da an gehen die beiden getrennte Wege.

Löschst du in einer Sammlung eine Verknüpfung, verschwindet nur die Verknüpfung. Der Artikel bleibt.

## Schlagwörter {#tags}

Schlagwörter fügst du rechts in den Details hinzu und entfernst sie auch dort. Klicke links auf ein Schlagwort, um nur die Artikel zu sehen, die es haben.

Um mehreren Artikeln auf einmal ein Schlagwort zu geben, wähle sie aus und dann „Schlagwörter …“. Mit einem Rechtsklick auf ein Schlagwort links kannst du es im ganzen Projekt umbenennen oder löschen. Gibst du ihm den Namen eines anderen, werden die beiden eins.

## Suche {#search}

Drücke ⌘F (unter Windows und Linux Ctrl+F) und tippe: Die Liste wird mit jedem Buchstaben kürzer. Gesucht wird in Titeln, Autoren, Herausgebern, Jahren, Zeitschriften und Tagungen, Verlagen, Schlagwörtern und Zitierschlüsseln. Bei mehreren Wörtern müssen alle vorkommen. Groß- und Kleinschreibung und Akzente spielen keine Rolle.

Chinesische Artikel findest du über Pinyin. Für 《深度学习综述》 geht all das:

- ganze Silben: `shendu xuexi`, `shenduxuexi`
- Anfangsbuchstaben: `sdxx`

Die Suche umfasst die Angaben zu den Artikeln, nicht ihren Text. Den Text vieler PDFs durchsuchst du in der Befehlszeile mit [`lanti grep`](/de/docs/cli/#pdf).

## Filter {#filters}

Klicke auf die Schaltfläche neben dem Suchfeld und wähle, wonach gefiltert wird: Schlagwörter, Autoren, Zeitschrift oder Tagung, Eintragsart, Lesestatus, ob es ein PDF oder Anmerkungen gibt, Sprache, Verlag oder ein Zeitraum. Ein Rechtsklick auf den Spaltenkopf geht auch.

- Hake beliebig viele Werte an. Die Zahl daneben sagt, wie viele Artikel du dann siehst. In einer langen Liste findest du einen Wert durch Tippen.
- Artikel, denen etwas fehlt, stehen unter „(leer)“. So findest du die ohne Autoren oder ohne Zeitschrift.
- Bei Schlagwörtern wählst du, ob eines genügt oder alle vorkommen müssen.
- Bei Daten gibst du an jedem Ende ein Jahr, einen Monat oder einen Tag ein, etwa 2020 bis 2023.

Wonach gefiltert wird, steht immer über der Liste. Klicke darauf, um es zu ändern, oder auf ×, um es zu entfernen.

## Was zu einem Artikel gehört {#contents}

Das Symbol vor dem Titel zeigt, was es ist: Zeitschriftenartikel, Preprint, Buch, Webseite und so weiter. Lass den Zeiger darauf ruhen, um den Typ zu lesen. Eine Büroklammer am Ende der Zeile bedeutet, dass es ein PDF oder EPUB gibt. Ist sie blass, liegt die Datei nicht auf diesem Computer.

Klicke auf den Pfeil vor einem Artikel, um darunter seine PDFs, Notizen und anderen Dateien zu sehen, und auf den Pfeil vor einem PDF, um deine Anmerkungen darin zu sehen. Wähle etwas davon aus, um rechts die Details zu sehen, oder doppelklicke darauf, um es zu öffnen.

## Spalten {#columns}

Klicke mit der rechten Maustaste auf einen Spaltenkopf, um:

- zu wählen, welche Spalten zu sehen sind; die selteneren stehen unter „Weitere Spalten“
- die Breite an den Inhalt anzupassen
- nach ihrem Inhalt zu filtern

Ein Klick auf den Spaltenkopf sortiert, durch Ziehen verschiebst du die Spalte.

## Details {#details}

Klicke auf ein Feld, um es zu ändern, auch auf die Zusammenfassung. Du schreibst ganz normalen Text, und Lanti macht BibTeX daraus. Gespeichert wird, sobald du fertig bist. Klicke mit der rechten Maustaste auf einen Feldnamen, um zu wählen, welche Felder zu sehen sind. Auch die Literaturangabe ganz oben lässt sich ausblenden.

Unter den Feldern stehen die Dateien, Notizen und Anmerkungen. Klicke auf eine Anmerkung, um auf ihre Seite zu kommen.

Sind mehrere Artikel ausgewählt (Klick mit gedrückter Umschalttaste oder mit ⌘/Ctrl), kannst du ihr BibTeX, ihre Zitierschlüssel oder ihre Literaturangaben zusammen kopieren, sie exportieren, mit Schlagwörtern versehen oder als gelesen markieren.

## Zugehörige Artikel {#related}

Wähle zwei oder mehr Artikel aus und dann „Als zugehörig markieren“, im Kontextmenü oder in den Details. Jeder führt danach die anderen unter „Zugehörig“ auf. Ein Klick bringt dich hin, das × hebt die Verbindung wieder auf.

## Derselbe Artikel doppelt {#merge}

Wähle die Exemplare aus, höchstens fünf, und nach einem Rechtsklick „2 Einträge zusammenführen …“. Sie stehen dann nebeneinander, rechts der zusammengeführte Artikel. Klicke auf einen Wert, um ihn zu übernehmen, oder gib einen eigenen ein.

Alle PDFs, Notizen, Anmerkungen und Schlagwörter bleiben erhalten, die ursprünglichen Einträge kommen in den Papierkorb. Ein paar Sekunden lang kannst du es rückgängig machen. Die nicht gewählten Zitierschlüssel stehen im Feld `ids`, wo biblatex sie weiterhin findet.

## Mehrere Projekte {#projects}

Ein Projekt ist ein Ordner mit eigenen Artikeln und Sammlungen. In einem sammelst du zum Beispiel, was du allgemein liest, und was du für einen Aufsatz brauchst, liegt im Ordner dieses Aufsatzes.

- **Hinzufügen:** Wähle im Projektmenü oben links „Projekt hinzufügen …“ und dann einen beliebigen Ordner. Ist er schon ein Projekt, verwendet Lanti es. Wenn nicht, werden darin ein Ordner `refs` und eine Projektdatei angelegt, deine übrigen Dateien bleiben unberührt. PDFs, die schon in dem Ordner liegen, kommen dadurch nicht in die Bibliothek: [Importiere sie](/de/docs/add/#folder).
- **Wechseln:** im selben Menü.
- **Artikel verschieben oder kopieren:** Schneide sie aus oder kopiere sie, wechsle ins andere Projekt und füge sie ein. Angaben, PDFs und Anmerkungen kommen mit. Ein Artikel, den das andere Projekt schon hat, wird nicht noch einmal hinzugefügt.

Eine Verknüpfung kann auch zu einem Artikel in einem anderen Projekt führen. Gibst du dieses Projekt dann allein weiter, ist der Artikel nicht dabei, und Lanti erinnert dich daran.

## Löschen {#delete}

Drückst du die Löschtaste, verschwindet der Artikel aus der Liste. Du hast 6 Sekunden, um das zu widerrufen. Danach kommt sein ganzer Ordner in den Papierkorb, aus dem du ihn noch zurückholen kannst. Beendest du Lanti oder wechselst das Projekt, kommt er sofort dorthin.

Löschst du eine Sammlung, werden auch die Artikel darin gelöscht, außer denen, die auch in einer anderen Sammlung verknüpft sind.
