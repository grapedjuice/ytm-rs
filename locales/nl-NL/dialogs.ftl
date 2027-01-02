### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Cache wissen?
dialog-cache-freed-size = Dit maakt { $size } vrij.
dialog-clear-history-title = Luistergeschiedenis wissen?
dialog-clear-history-body = Elke afspeelbeurt die op deze computer is genoteerd, wordt gewist, voor elk account. Dit kan niet ongedaan worden gemaakt.
dialog-clear-recognized-title = Herkende nummers wissen?
dialog-clear-recognized-body = De lijst met nummers die je hebt herkend wordt van deze computer verwijderd. Dit kan niet ongedaan worden gemaakt.
dialog-clear-recognized = Herkende nummers wissen
dialog-cache-frees-space = Dit maakt ruimte vrij.
dialog-delete-playlist-title = Afspeellijst verwijderen?
dialog-delete-playlist = Afspeellijst verwijderen
dialog-delete-upload-title = Upload verwijderen?
dialog-delete-upload = Upload verwijderen
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Deze bron toevoegen?
dialog-add-source = Bron toevoegen
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Dit thema installeren?
dialog-theme-link-body = Aeri downloadt het thema { $id } uit de themagalerij en schakelt ernaartoe.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Het vervangt je geïnstalleerde thema { $name }, dat dezelfde ID heeft.
dialog-theme-link-install = Thema installeren
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Van thema wisselen?
dialog-theme-switch-body = Overschakelen naar het meegeleverde thema { $name }?
dialog-theme-switch = Wisselen
dialog-theme-update-title = { $name } bijwerken?
dialog-theme-update-body = Er is een nieuwe versie van dit thema beschikbaar. Je instellingen blijven zoals ze zijn.
dialog-theme-update-changelog = Nieuw: { $text }
dialog-theme-updates-title = Thema-updates
dialog-theme-update = Bijwerken
dialog-theme-update-all = Alles bijwerken
dialog-theme-updates-later = Niet nu
dialog-theme-updating = Bijwerken…
dialog-theme-updated = Bijgewerkt
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) krijgt de titel en artiest van de nummers die je afspeelt en van die hierna, en van de nummers die je downloadt als je Downloaden van bronnen aanzet, en kan je IP-adres zien, of dat van je proxy als je er een gebruikt. Aeri levert geen bronnen en controleert ze niet. Voeg alleen bronnen toe die je vertrouwt en die je mag gebruiken.
dialog-name = Naam
dialog-my-playlist = Mijn afspeellijst
dialog-search-playlists = Zoek in je afspeellijsten
dialog-private-desc = Privé · alleen zichtbaar voor jou
dialog-playlist-name = Naam afspeellijst
dialog-description = Beschrijving
dialog-optional-description = Voeg een optionele beschrijving toe
dialog-visibility = Zichtbaarheid
dialog-private = Privé
dialog-unlisted = Verborgen
dialog-public = Openbaar
dialog-visibility-prompt = Ongewijzigd. Kies wie de afspeellijst mag zien.
dialog-turn-off = Uitschakelen
dialog-stop-collaboration = Samenwerking uitschakelen?
dialog-stop-collaboration-desc = Medewerkers worden uit de afspeellijst verwijderd. Hun nummers blijven staan.
dialog-collaboration-allow = Medewerkers kunnen nummers toevoegen.
dialog-collaboration-allow-private = Medewerkers kunnen nummers toevoegen. De privéafspeellijst wordt verborgen.
dialog-new-collaborators = Nieuwe medewerkers toestaan
dialog-new-collaborators-desc = Schakel uit om te voorkomen dat nieuwe mensen via de link meedoen.
dialog-copy-invite = Uitnodigingslink kopiëren
dialog-invite-copied = Link gekopieerd. Wie hem opent, kan nummers toevoegen.
dialog-invite-instructions = Stuur de link naar wie je wilt uitnodigen. Ze doen mee via YouTube Music.
dialog-invites-off = Nieuwe medewerkers kunnen niet meedoen. Sta nieuwe medewerkers toe voor een uitnodigingslink.
dialog-collaborators = Medewerkers
dialog-no-collaborators = Er doet nog niemand mee.
dialog-no-credits = YouTube Music heeft hier geen credits voor. Alleen nummers hebben ze, geen video’s.
dialog-credits-failed = Kan de credits niet laden.
dialog-delete-playlist-body = ‘{ $title }’ wordt uit je YouTube Music-bibliotheek verwijderd. Dit kan niet ongedaan worden gemaakt.
dialog-delete-upload-body = ‘{ $title }’ wordt uit je YouTube Music-uploads verwijderd. Dit kan niet ongedaan worden gemaakt.
dialog-download-count = Downloaden ({ $count })
dialog-edit-playlist = Afspeellijst bewerken
dialog-picture = Afbeelding
dialog-change-picture = Afbeelding wijzigen
dialog-remove-picture = Verwijderen
dialog-download-body = Nog te downloaden: { $count }. Downloads lopen op de achtergrond, te beginnen met het huidige nummer.
dialog-download-collection-body = Nog te downloaden uit ‘{ $title }’: { $count }. Downloads lopen op de achtergrond, te beginnen met het huidige nummer.
dialog-add-duplicates-title = Staat al in de afspeellijst
dialog-add-duplicates-some = Een deel van deze nummers staat al in ‘{ $title }’. Toch toevoegen?
dialog-add-duplicates-body =
    { $count ->
        [one] ‘{ $songs }’ staat al in ‘{ $title }’. Toch toevoegen?
       *[other] { $more ->
            [0] Deze { $count } nummers staan al in ‘{ $title }’: { $songs }. Toch toevoegen?
           *[other] Deze { $count } nummers staan al in ‘{ $title }’: { $songs } en nog { $more }. Toch toevoegen?
        }
    }
dialog-add-anyway = Toch toevoegen
dialog-skip-duplicates = Duplicaten overslaan
dialog-lyrics-title = Songtekst zoeken
dialog-lyrics-field-title = Titel
dialog-lyrics-hint-title = Titel van het nummer
dialog-lyrics-field-artist = Artiest
dialog-lyrics-hint-artist = Naam van de artiest
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Optioneel
dialog-lyrics-field-duration = Duur
dialog-lyrics-hint-duration = bijv. 3:45
dialog-lyrics-search = Zoeken
dialog-lyrics-import = Bestand importeren…
dialog-lyrics-searching = Zoeken…
dialog-lyrics-no-results = Geen songtekst gevonden. Pas de titel of artiest aan, of importeer een bestand.
dialog-lyrics-import-empty = Dat bestand bevat geen bruikbare songtekst.
dialog-lyrics-import-failed = Kan bestand niet lezen: { $error }
dialog-lyrics-import-too-large = Dat bestand is te groot voor songteksten (meer dan { $limit } MB).
dialog-lyrics-import-not-utf8 = Dat bestand is geen UTF-8- of UTF-16-tekst, dus kan het niet als songtekst worden gelezen.
dialog-lyrics-search-failed = De songtekstbronnen waren niet bereikbaar. Controleer je verbinding en probeer het opnieuw.
dialog-lyrics-file-filter = Songteksten
lyrics-source-local-file = Lokaal bestand
dialog-lyrics-lines =
    { $count ->
        [one] { $count } regel
       *[other] { $count } regels
    }
dialog-export-playlist = Afspeellijst exporteren
dialog-export-csv = Opslaan als CSV…
dialog-export-json = Opslaan als JSON…
dialog-export-extension = Gebruik de bestandsextensie .{ $extension } voor dit formaat.

dialog-move-downloads-title = ytm-rs heet nu Aeri
dialog-move-downloads-body = Je gedownloade muziek staat in de oude map. Naar de nieuwe verplaatsen?
dialog-move-downloads-from = Oude map
dialog-move-downloads-to = Nieuwe map
dialog-move-downloads = Naar Aeri verplaatsen
dialog-move-downloads-keep = Oude map houden
dialog-move-downloads-moving = Je muziek wordt verplaatst…
dialog-pair-phone-title = Telefoon koppelen
dialog-pair-phone-body = Open op je telefoon Instellingen › Computer en typ deze code. Hij werkt twee minuten.
dialog-pair-phone-left = Nog { $time }
dialog-pair-phone-out = Die code is verlopen.
dialog-pair-phone-new = Nieuwe code
dialog-pair-phone-address =
    { $count ->
        [one] Als je telefoon deze computer niet toont, typ daar dan dit adres: { $address }
       *[other] Als je telefoon deze computer niet toont, typ daar dan een van deze adressen: { $address }
    }
dialog-pair-phone-firewall = Als je telefoon geen verbinding kan maken, blokkeert de firewall van deze computer dit mogelijk. Sta TCP-poort { $port } toe vanaf je netwerk.
