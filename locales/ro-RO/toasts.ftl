### The short notices at the bottom of the window.

# After unliking several songs at once; Undo sits beside it.
likes-removed = { RO_PLURAL($count) ->
    [one] Ai retras o apreciere
    [few] Ai retras { $count } aprecieri
   *[other] Ai retras { $count } de aprecieri
}

# An AirPlay or Chromecast speaker picked as the output device wouldn't play; the music
# stays on this computer. { $reason } is one of the airplay- or cast- lines below,
# starting in lower case.
airplay-couldnt-play = Redarea pe { $name } a eșuat: { $reason }
airplay-unreachable = dispozitivul nu a putut fi contactat
airplay-busy = dispozitivul redă deja de pe alt dispozitiv
airplay-needs-pairing = necesită o parolă sau asocierea, opțiuni încă indisponibile
airplay-pairing-refused = asocierea a eșuat (pe Apple TV, în Configurări › AirPlay și HomeKit › Permite accesul, alege toate persoanele din aceeași rețea)
airplay-no-clock = nu a trimis datele de sincronizare (este posibil ca un firewall să blocheze porturile UDP 319 și 320)
airplay-clock-ports = datele de sincronizare sosesc pe porturile UDP 319 și 320, folosite de altă aplicație AirPlay sau de un serviciu PTP
# "sysctl …" and "CAP_NET_BIND_SERVICE" are a command and a Linux name: keep them as they are.
airplay-clock-ports-linux = datele de sincronizare sosesc pe porturile UDP 319 și 320, rezervate de Linux pentru root (permite accesul cu „sudo sysctl net.ipv4.ip_unprivileged_port_start=319” sau acordă aplicației CAP_NET_BIND_SERVICE) ori folosite de altă aplicație
airplay-failed = a apărut o eroare
# The AirPlay speaker playing hung up (turned off, or another device took it over).
airplay-lost = S-a pierdut conexiunea cu boxa AirPlay
# Why a Chromecast (Google Cast) speaker wouldn't play, as the airplay- lines above.
cast-refused = redarea nu pornește (dacă boxa face parte dintr-o pereche stereo sau dintr-un grup, selectează perechea sau grupul)
cast-unreachable = nu s-a putut conecta la acest computer (este posibil ca un firewall să blocheze conexiunea)
# The Chromecast speaker playing hung up (turned off, or another device took it over).
cast-lost = S-a pierdut conexiunea cu boxa Chromecast
dlna-refused = nu vrea să redea de pe acest computer (dacă cere permisiunea pe ecranul lui, acceptă de acolo)
dlna-lost = Boxa DLNA a oprit redarea

## Recognize song: the card by the player bar while it listens to what the computer
## plays, and with what Shazam heard.

# The card's window title. Experimental: it uses an unofficial Shazam service.
recognize-overline = Identifică piesa · Experimental
# The command: in the tray menu, the shortcuts, the palette, and on the search box.
recognize-song = Identifică piesa
recognize-experimental = Experimental
recognize-waiting = Se așteaptă un sunet…
recognize-waiting-line = Redă piesa în altă aplicație
recognize-listening = Se ascultă…
recognize-listening-line = Se aude, lasă piesa să continue
recognize-identifying = Se identifică piesa…
recognize-identifying-line = Se consultă Shazam
recognize-no-match = Niciun rezultat
recognize-no-match-line = Shazam nu recunoaște această piesă
recognize-failed = Nu s-a putut identifica piesa
recognize-unsupported = Acest computer nu poate înregistra sunetul pe care îl redă
recognize-headset-output = Nu se poate capta sunetul din căști. Comută ieșirea audio pe difuzoare și încearcă din nou.
recognize-no-device = Nu există nicio ieșire audio disponibilă
recognize-nothing-playing = Nu se redă nimic
recognize-device-changed = Ieșirea audio s-a schimbat. Încearcă din nou.
recognize-offline = Nu se poate accesa Shazam. Verifică conexiunea.
recognize-no-answer = Shazam nu a răspuns. Încearcă din nou în câteva clipe.
recognize-rate-limited = { RO_PLURAL($secs) ->
    [one] Shazam are nevoie de o pauză. Încearcă din nou peste o secundă.
    [few] Shazam are nevoie de o pauză. Încearcă din nou peste { $secs } secunde.
   *[other] Shazam are nevoie de o pauză. Încearcă din nou peste { $secs } de secunde.
}
# Buttons on the card.
recognize-playing = În redare
recognize-play = Redă
recognize-playlist = Adaugă în playlist
recognize-cancel = Anulează
recognize-dismiss = Închide
toast-lyrics-saved = Versuri salvate
toast-lyrics-reset-failed = Nu s-au putut reseta versurile
