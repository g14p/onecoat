# What changed

The About tab of the settings window shows the section of the running version (INTENTIONS 103).
Each change is one bullet in English, then its German after `de:`. A release adds its section
first; `tests/about.rs` fails while the running version has none.

## 0.49.0
- When an xnotes app changed the open note, an X appears left of "Saved" (hover: "xnotes edited this"), the same for every xnotes app.
  de: Hat eine xnotes-App die offene Notiz geändert, erscheint links neben „Saved" ein X (beim Darüberfahren: „xnotes hat das geändert"), für jede xnotes-App gleich.
- A new note or an imported PDF shows your own avatar right away.
  de: Eine neue Notiz oder ein importiertes PDF zeigt sofort deinen eigenen Avatar.

## 0.48.1
- New releases appear on the GitHub Releases page by themselves, with the .deb; nobody has to push a tag any more.
  de: Neue Versionen erscheinen von selbst mit der .deb auf der GitHub-Releases-Seite; niemand muss mehr einen Tag pushen.

## 0.48.0
- Shared notes: up to ten (or more) OneCoats can edit one vault in a shared Nextcloud folder as a team, and no change is lost.
  de: Geteilte Notizen: bis zu zehn (oder mehr) OneCoats können als Team einen Tresor in einem geteilten Nextcloud-Ordner bearbeiten, ohne dass eine Änderung verloren geht.
- A light-blue circle next to "Saved" shows who of the team last edited the open note; hover it for e.g. "Wandering Wombat edited this 5 minutes ago".
  de: Ein hellblauer Kreis neben "Saved" zeigt, wer im Team die offene Notiz zuletzt bearbeitet hat; beim Darüberfahren steht da z. B. "Wandering Wombat hat das vor 5 Minuten geändert".
- Right-click the circle and choose "Set alias…" to call a OneCoat by a name you know, like "Tom"; the alias stays on your computer.
  de: Rechtsklick auf den Kreis und "Alias festlegen…" gibt einem OneCoat einen Namen, den du kennst, etwa "Tom"; der Alias bleibt auf deinem Rechner.

## 0.47.0
- Help texts on buttons and notes appear only in debug mode (Settings, Debug), so resting the mouse no longer opens long texts.
  de: Hilfetexte an Knöpfen und Notizen erscheinen nur noch im Debug-Modus (Einstellungen, Debug), damit beim Verweilen mit der Maus keine langen Texte mehr aufgehen.

## 0.46.1
- Pens and the eraser start right where you press, without a short lag at the start of a stroke.
  de: Stifte und Radierer beginnen genau dort, wo du drückst, ohne kurze Verzögerung am Anfang eines Strichs.
- Saving no longer makes the cursor freeze while you draw or erase: notes are saved in the background.
  de: Speichern lässt den Mauszeiger beim Zeichnen oder Radieren nicht mehr hängen: Notizen werden im Hintergrund gespeichert.
- Writing fast (an H several times a second) no longer joins the strokes with lines you did not draw.
  de: Schnelles Schreiben (mehrere H pro Sekunde) verbindet die Striche nicht mehr mit Linien, die du nicht gezeichnet hast.
- Opening a shorter PDF note while far down in a long note no longer crashes.
  de: Öffnen einer kürzeren PDF-Notiz weit unten in einer langen Notiz stürzt nicht mehr ab.

## 0.46.0
- A strikethrough, underline or circle on a word follows that word as you type, also when the word moves to the next line or out of a bigger drawing round the text.
  de: Eine Durchstreichung, Unterstreichung oder ein Kreis um ein Wort folgt beim Tippen diesem Wort, auch wenn es in die nächste Zeile rutscht oder aus einer größeren Zeichnung um den Text herauswandert.
- Deleting a struck-through word also deletes its strike; Ctrl+Z brings both back.
  de: Löschst du ein durchgestrichenes Wort, verschwindet auch der Strich; Strg+Z holt beides zurück.
- Text may leave a drawing it was in and come back without pushing the drawing, and a drawing pushed away by text moves back when the text does.
  de: Text darf eine Zeichnung, in der er stand, verlassen und zurückkehren, ohne sie wegzuschieben, und eine vom Text weggeschobene Zeichnung rückt zurück, wenn der Text zurückgeht.
- Debug setting "Show what ink belongs to" shows which word each mark follows.
  de: Die Debug-Einstellung "Zeigen, wozu Tinte gehört" zeigt, welchem Wort jede Markierung folgt.
- The pencil button in the toolbar draws a real pencil line.
  de: Der Bleistift-Knopf in der Werkzeugleiste zeigt einen echten Bleistiftstrich.

## 0.45.0
- In paging mode, gg now stops high enough above the first page that its page markers show in full.
  de: Im Blättermodus hält gg jetzt so weit über der ersten Seite an, dass ihre Seitenlesezeichen ganz zu sehen sind.
- Text you type no longer runs through your drawings: a drawing moves whole, keeps a small gap to the text (2 mm, adjustable), and Enter keeps the blank lines a drawing needs.
  de: Getippter Text läuft nicht mehr durch deine Zeichnungen: eine Zeichnung rückt als Ganzes weiter, hält einen kleinen Abstand zum Text (2 mm, einstellbar), und Enter behält die Leerzeilen, die eine Zeichnung braucht.
- Several OneCoats, or OneCoat and xnotes, can share one synced vault: both merge a note's changes the same way, and an order of notes or folders changed on one device no longer undoes the other's.
  de: Mehrere OneCoats, oder OneCoat und xnotes, können einen synchronisierten Tresor teilen: beide führen Änderungen an einer Notiz gleich zusammen, und eine auf einem Gerät geänderte Reihenfolge von Notizen oder Ordnern macht die des anderen nicht mehr rückgängig.
- Loading a desk fits both notes to the width of their half.
  de: Beim Laden eines Schreibtischs passen beide Notizen in die Breite ihrer Hälfte.
- A tutorial explains how to sync notes between your phone and computer (md/setup-syncing.md), and the README is short, with a demo.
  de: Eine Anleitung erklärt, wie du Notizen zwischen Handy und Computer synchronisierst (md/setup-syncing.md), und die README ist kurz, mit einer Vorführung.
- Each release is also on GitHub, with its .deb package.
  de: Jedes Release steht auch auf GitHub, mit seinem .deb-Paket.

## 0.44.0
- Desks: keep a split view in a slot with Ctrl+W A and a digit, and bring it back with Ctrl+W and the digit, or from Desks in the View ribbon.
  de: Schreibtische: eine geteilte Ansicht mit Strg+W A und einer Ziffer in einem Platz ablegen und mit Strg+W und der Ziffer zurückholen, oder über Schreibtische im Ansicht-Menüband.
- Shortcut reminders wait until you have not typed, clicked or moved the pointer for 5 seconds, so they never interrupt you.
  de: Tastenkürzel-Erinnerungen warten, bis du 5 Sekunden nichts getippt, geklickt oder die Maus bewegt hast, damit sie dich nie unterbrechen.
- Install OneCoat on Debian, Ubuntu and Pop!_OS with a .deb package, or build it yourself with `make` on Debian-based and Arch-based systems (see the README). The Docker files are gone.
  de: OneCoat auf Debian, Ubuntu und Pop!_OS mit einem .deb-Paket installieren oder selbst mit `make` auf Debian- und Arch-basierten Systemen bauen (siehe README). Die Docker-Dateien sind weg.
- `nix run .` now builds with exactly the same pinned inputs as the release.
  de: `nix run .` baut jetzt mit genau denselben festgelegten Quellen wie das Release.

## 0.43.0
- Copy, cut and paste strokes, shapes, pictures and text boxes onto any page of any note (Ctrl+C / X / V, or right-click): they land where you point, stay on the page and come selected.
  de: Striche, Formen, Bilder und Textfelder auf jede Seite jeder Notiz kopieren, ausschneiden und einfügen (Strg+C / X / V oder Rechtsklick): sie landen, wo du zeigst, bleiben auf der Seite und sind ausgewählt.
- Drag a selection onto another page, or with two notes side by side into the other note; hold Ctrl to copy it.
  de: Eine Auswahl auf eine andere Seite ziehen, bei zwei Notizen nebeneinander auch in die andere Notiz; mit Strg wird sie kopiert.
- With two notes side by side, changes to the note without the keys are saved now, also when OneCoat closes.
  de: Bei zwei Notizen nebeneinander werden Änderungen an der Notiz ohne Tasten jetzt gespeichert, auch beim Schließen von OneCoat.
- Hold Shift+E to erase; let go and the tool before comes back.
  de: Umschalt+E gedrückt halten zum Radieren; loslassen bringt das Werkzeug davor zurück.
- A page marker snaps back four times faster than it bends.
  de: Ein Seitenlesezeichen schnellt viermal so schnell zurück, wie es sich biegt.

## 0.42.0
- Every shortcut can be changed in Settings, also as a sequence of up to three presses (Ctrl+W H, C I W); a key is taken from another action only in the same mode.
  de: Jedes Tastenkürzel lässt sich in den Einstellungen ändern, auch als Folge von bis zu drei Tastendrücken (Strg+W H, C I W); eine Taste wird einer anderen Aktion nur im selben Modus weggenommen.
- Draw after a tap is off by default, and both of its waits can be set in Settings.
  de: Zeichnen nach Tippen ist anfangs aus, und seine beiden Wartezeiten lassen sich in den Einstellungen einstellen.
- Ctrl+Shift+Plus fills the width on a German keyboard too; scroll speed goes up to 10×.
  de: Strg+Umschalt+Plus füllt die Breite auch auf deutscher Tastatur; das Scrolltempo geht bis 10×.
- Escape or Ctrl+P closes the command line.
  de: Escape oder Strg+P schließt die Befehlszeile.
- `:w` saves (with smart sync on, a green notice says that saving is automatic), `:q!` closes and throws away unsaved changes, `:wq` saves and closes.
  de: `:w` speichert (mit Smart Sync zeigt ein grüner Hinweis, dass automatisch gespeichert wird), `:q!` schließt und verwirft Ungespeichertes, `:wq` speichert und schließt.
- `:switch` or Ctrl+W S lets the two notes side by side trade places.
  de: `:switch` oder Strg+W S tauscht die beiden Notizen nebeneinander.

## 0.41.0
- The pen's speed settings as in xnotes: thinning, smoothing, top speed and width, in the pen's menu (C) and in Settings, with a sample line; kept in settings.json and written into each stroke as xnotes does.
  de: Die Geschwindigkeits-Einstellungen des Stifts wie in xnotes: Ausdünnen, Glättung, Höchsttempo und Stärke, im Stiftmenü (C) und in den Einstellungen, mit einer Probelinie; gespeichert in settings.json und in jeden Strich geschrieben wie bei xnotes.
- Every pen colour is also a text colour and a highlight in the text's right-click menu.
  de: Jede Stiftfarbe ist auch Textfarbe und Hervorhebung im Rechtsklickmenü des Texts.
- Ctrl+B A makes a page marker for the page in view, also with two notes side by side; + in every gap between pages makes one for the page below; right-click removes your own markers there too.
  de: Strg+B A legt ein Seitenlesezeichen für die gezeigte Seite an, auch bei zwei Notizen nebeneinander; + in jeder Lücke zwischen Seiten legt eines für die Seite darunter an; Rechtsklick entfernt eigene Lesezeichen auch dort.
- The page markers stop at the middle of the page, so they no longer cover the title; a tap that slides a little still works on them and on the fold arrow.
  de: Die Seitenlesezeichen enden in der Mitte der Seite und verdecken den Titel nicht mehr; ein Tippen, das ein wenig rutscht, wirkt auf sie und auf den Einklapp-Pfeil.
- "Most Recent Edit" now follows every change, not only strokes.
  de: „Most Recent Edit" folgt jetzt jeder Änderung, nicht nur Strichen.
- A pasted picture switches to the Hand tool, so you can drag it into place.
  de: Ein eingefügtes Bild schaltet zur Hand, damit du es gleich an seinen Platz ziehen kannst.
- With two notes side by side, moving the mouse onto the other note gives it the keys.
  de: Bei zwei Notizen nebeneinander bekommt die andere Notiz die Tasten, sobald die Maus auf sie fährt.

## 0.40.0
- A note opens on the page where you left it; it is kept in the note as the bookmark "Most Recent View", the page of your last stroke as "Most Recent Edit" (Settings, Notes).
  de: Eine Notiz öffnet sich auf der Seite, auf der du sie verlassen hast; das steht als Lesezeichen „Most Recent View" in der Notiz, die Seite deines letzten Strichs als „Most Recent Edit" (Einstellungen, Notizen).
- "Show bookmarks" shows them as stick-on page markers on the first page and smaller between pages: the eye, the pen, your own ones, and + to make one. They bend when you point at them; the small v folds them.
  de: „Lesezeichen zeigen" zeigt sie als Klebe-Lesezeichen auf der ersten Seite und kleiner zwischen den Seiten: das Auge, den Stift, deine eigenen und + für ein neues. Sie biegen sich unter dem Mauszeiger; das kleine v klappt sie ein.
- Links in an imported PDF can be clicked: web addresses open in the browser, links inside the PDF go to their page.
  de: Links in einem importierten PDF sind klickbar: Webadressen öffnen sich im Browser, Links im PDF springen zu ihrer Seite.
- Ctrl+Shift+Plus, or the button next to "100 %", makes the page fill the width of the pane.
  de: Strg+Umschalt+Plus oder der Knopf neben „100 %" lässt die Seite die Breite des Bereichs füllen.

## 0.39.0
- Enter on a full page first removes blank lines below the caret on that page, so the pages after stay as they are (Settings, Typing, to turn off).
  de: Enter auf einer vollen Seite entfernt zuerst leere Zeilen unter dem Cursor auf dieser Seite, damit die folgenden Seiten bleiben, wie sie sind (abschaltbar unter Einstellungen, Tippen).
- Enter starts the new line with the line's own indent; Shift+Enter starts it right below the caret.
  de: Enter beginnt die neue Zeile mit der Einrückung der Zeile; Umschalt+Enter beginnt sie direkt unter dem Cursor.
- Ctrl+U deletes back to the line's leading spaces, as in vim; again, those too.
  de: Strg+U löscht bis zu den führenden Leerzeichen der Zeile, wie in vim; nochmals auch diese.
- A click into a line's indent or between tabs writes right there.
  de: Ein Klick in die Einrückung einer Zeile oder zwischen Tabulatoren schreibt genau dort.
- The caret shows at once whenever it moves, also on Tab and Shift+Tab.
  de: Der Cursor erscheint sofort, wenn er sich bewegt, auch bei Tab und Umschalt+Tab.
- Typing is quicker, and the save after a pause no longer makes the window stutter as much.
  de: Tippen ist schneller, und das Speichern nach einer Pause lässt das Fenster kaum noch stocken.

## 0.38.0
- New notes are A4 upright and open zoomed in, the page filling the width. Settings, Notes still chooses another kind.
  de: Neue Notizen sind A4 hochkant und öffnen vergrößert, die Seite füllt die Breite. Einstellungen, Notizen wählt weiterhin eine andere Art.
- Typed text below inline code sits where the phone puts it, so circles and marks drawn around words on the phone fit again.
  de: Getippter Text unter Inline-Code steht, wo das Handy ihn hinsetzt, sodass auf dem Handy um Wörter gezeichnete Kreise und Markierungen wieder passen.
- Circles, underlines and highlights on a line of typed text move with it when typing in OneCoat moves the line (Settings, Typing).
  de: Kreise, Unterstreichungen und Markierungen auf einer getippten Zeile wandern mit, wenn Tippen in OneCoat die Zeile verschiebt (Einstellungen, Schreiben).

## 0.37.0
- Notes pane: s marks a note for the split view (first right, then left; again unmarks), also across folders; v opens the two side by side.
  de: Notizbereich: s markiert eine Notiz für die geteilte Ansicht (erst rechts, dann links; nochmal hebt auf), auch über Ordner hinweg; v öffnet beide nebeneinander.
- Notes pane: ms marks a note for selection; Shift+J / Shift+K select the notes below / above too.
  de: Notizbereich: ms markiert eine Notiz zur Auswahl; Shift+J / Shift+K wählen auch die Notizen darunter / darüber.
- Beside another note, Shift+J / Shift+K page the other note while the keys stay in yours.
  de: Neben einer anderen Notiz blättern Shift+J / Shift+K die andere Notiz, die Tasten bleiben bei deiner.
- The notes pane's border no longer shows through the settings window.
  de: Der Rand des Notizbereichs scheint nicht mehr durch das Einstellungsfenster.

## 0.36.0
- The pen tools sit further right; the one in use sinks a little and has just drawn a small stroke in its colour.
  de: Die Stifte stehen weiter rechts; der benutzte sinkt etwas ab und hat gerade einen kleinen Strich in seiner Farbe gezogen.
- Pen, pencil and highlighter are shaded in 3D with black outlines; the pencil shows its grade (6B, HB, 2H, 4H).
  de: Stift, Bleistift und Textmarker sind plastisch schattiert mit schwarzem Rand; der Bleistift zeigt seine Härte (6B, HB, 2H, 4H).
- Highlighter keys: C 1 R is width 10 in red, C 2 G width 20 in green; the highlighter has a red now.
  de: Textmarker-Tasten: C 1 R ist Stärke 10 in Rot, C 2 G Stärke 20 in Grün; der Textmarker hat jetzt ein Rot.

## 0.35.0
- Two notes side by side: v in the notes pane, or right-click a note, Split vertical left. Ctrl+W h and l move between them.
  de: Zwei Notizen nebeneinander: v im Notizbereich oder Rechtsklick auf eine Notiz, Links daneben öffnen. Strg+W h und l wechseln zwischen ihnen.
- The palette (Ctrl+P) is also the command line: with vim keys : opens it. :q closes the pane the keys are in, :qa closes OneCoat.
  de: Die Palette (Strg+P) ist auch die Befehlszeile: mit Vim-Tasten öffnet : sie. :q schließt den Bereich mit den Tasten, :qa beendet OneCoat.
- Scrolling and zooming work as in Firefox: a wheel notch scrolls 114 px in a 200 ms glide, the keys glide 150 ms, and zoom goes in Firefox's steps (110 %, 120 % …).
  de: Scrollen und Zoomen wie in Firefox: eine Mausrad-Raste scrollt 114 px in 200 ms, die Tasten gleiten 150 ms, und gezoomt wird in Firefox' Stufen (110 %, 120 % …).
- Zooming with the touchpad is off unless switched on in the settings (Moving).
  de: Zoomen mit dem Touchpad ist aus, außer es wird in den Einstellungen (Bewegen) eingeschaltet.
- The settings window has an About tab: version, these changes, the licences.
  de: Das Einstellungsfenster hat einen Tab „Über“: Version, diese Änderungen, die Lizenzen.
- Vim keys on the page: gg goes to the first page, G to the last.
  de: Vim-Tasten auf der Seite: gg springt zur ersten Seite, G zur letzten.
- Counts before the vim page keys: 4j and 22k move that many pages, 5G goes to page 5.
  de: Zahlen vor den Vim-Seitentasten: 4j und 22k gehen so viele Seiten weiter, 5G zu Seite 5.
- The input log (Settings, Debug) also records clicks, touchpad taps and touches.
  de: Das Eingabeprotokoll (Einstellungen, Debug) zeichnet auch Klicks, Touchpad-Tipper und Berührungen auf.
- The pens in the toolbar are big, upright and side by side.
  de: Die Stifte in der Werkzeugleiste sind groß, aufrecht und nebeneinander.
- Shift+click or Ctrl+click adds pictures and strokes to the selection, or takes them out.
  de: Umschalt- oder Strg-Klick nimmt Bilder und Striche in die Auswahl auf oder heraus.
- Settings list the shortcuts by the mode they work in (everywhere, panes, paging, lists, typing), with the fixed keys too. Tool and page keys work only on the page.
  de: Die Einstellungen zeigen die Kürzel nach dem Modus, in dem sie gelten (überall, Bereiche, Blättern, Listen, Schreiben), auch die festen Tasten. Werkzeug- und Seitentasten gelten nur auf der Seite.

## 0.34.0
- PDF export is vector, like xnotes': strokes are paths and text is real, selectable text. About
  35 times faster and 16 times smaller.
  de: Der PDF-Export ist vektoriell wie bei xnotes: Striche sind Pfade, Text ist echter,
  markierbarer Text. Etwa 35-mal schneller und 16-mal kleiner.
- The pen is now the speed fountain pen (xnotes' Speed pen): thinner where you write fast.
  de: Der Stift ist jetzt der Speed-Füller (der Speed-Stift von xnotes): dünner, wo man schnell
  schreibt.
- A very hard (4H) pencil lead, an even lighter grey.
  de: Eine sehr harte Bleistiftmine (4H), ein noch helleres Grau.
- Draw on the touchpad after a tap (in Settings, under Tools): tap, then move, no click held.
  de: Auf dem Touchpad nach einem Tippen zeichnen (in den Einstellungen unter Werkzeuge): tippen, dann
  bewegen, ohne Klick zu halten.
- Deleting a stroke no longer draws the other strokes again.
  de: Beim Löschen eines Strichs werden die anderen nicht mehr neu gezeichnet.
- Searching the settings puts whole-word matches first.
  de: Die Suche in den Einstellungen zeigt Treffer ganzer Wörter zuerst.
