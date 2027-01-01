### The short notices at the bottom of the window.

# After unliking several songs at once; Undo sits beside it.
likes-removed = { $count ->
    [one] { $count } ലൈക്ക് നീക്കി
   *[other] { $count } ലൈക്കുകൾ നീക്കി
}

# An AirPlay or Chromecast speaker picked as the output device wouldn't play; the music
# stays on this computer. { $reason } is one of the airplay- or cast- lines below.
airplay-couldnt-play = { $name } എന്നതിൽ പ്ലേ ചെയ്യാനായില്ല: { $reason }
airplay-unreachable = അതിലേക്ക് കണക്റ്റ് ചെയ്യാനായില്ല
airplay-busy = അത് മറ്റൊരു ഉപകരണത്തിൽ നിന്ന് പ്ലേ ചെയ്യുകയാണ്
airplay-needs-pairing = അതിന് പാസ്‌വേഡോ പെയറിങ്ങോ വേണം, ഇവ ഇതുവരെ പിന്തുണയ്ക്കുന്നില്ല
airplay-pairing-refused = അത് പെയർ ചെയ്യാൻ സമ്മതിച്ചില്ല (Apple TV-യിൽ Settings › AirPlay and HomeKit › Allow Access എന്നത് ഇതേ നെറ്റ്‌വർക്കിലുള്ള ആർക്കും എന്നാക്കണം)
airplay-no-clock = അത് അതിന്റെ ക്ലോക്ക് അയച്ചില്ല (ഫയർവാൾ UDP പോർട്ടുകൾ 319, 320 തടയുന്നുണ്ടാകാം)
airplay-clock-ports = അതിന്റെ ക്ലോക്ക് വരുന്ന UDP പോർട്ടുകൾ 319, 320 മറ്റൊരു ആപ്പ് ഉപയോഗിക്കുന്നു (മറ്റൊരു AirPlay ആപ്പ് അല്ലെങ്കിൽ PTP സേവനം)
# "sysctl …" and "CAP_NET_BIND_SERVICE" are a command and a Linux name: keep them as they are.
airplay-clock-ports-linux = അതിന്റെ ക്ലോക്ക് വരുന്ന UDP പോർട്ടുകൾ 319, 320 Linux റൂട്ടിന് മാത്രമായി വെച്ചിരിക്കുന്നു ("sudo sysctl net.ipv4.ip_unprivileged_port_start=319" ഉപയോഗിച്ച് അനുവദിക്കുക, അല്ലെങ്കിൽ ആപ്പിന് CAP_NET_BIND_SERVICE നൽകുക), അല്ലെങ്കിൽ മറ്റൊരു ആപ്പ് അവ ഉപയോഗിക്കുന്നു
airplay-failed = എന്തോ കുഴപ്പമുണ്ടായി
# The AirPlay speaker playing hung up (turned off, or another device took it over).
airplay-lost = AirPlay സ്പീക്കറുമായുള്ള കണക്ഷൻ നഷ്ടമായി
# Why a Chromecast (Google Cast) speaker wouldn't play, as the airplay- lines above.
cast-refused = അത് പ്ലേ ചെയ്തു തുടങ്ങുന്നില്ല (സ്റ്റീരിയോ ജോഡിയിലോ ഗ്രൂപ്പിലോ ആണെങ്കിൽ, പകരം അത് തിരഞ്ഞെടുക്കുക)
cast-unreachable = അതിന് ഈ കമ്പ്യൂട്ടറിലേക്ക് കണക്റ്റ് ചെയ്യാനായില്ല (ഫയർവാൾ തടയുന്നുണ്ടാകാം)
# The Chromecast speaker playing hung up (turned off, or another device took it over).
cast-lost = Chromecast സ്പീക്കറുമായുള്ള കണക്ഷൻ നഷ്ടമായി

## Recognize song: the card by the player bar while it listens to what the computer
## plays, and with what Shazam heard.

# The card's window title. Experimental: it uses an unofficial Shazam service.
recognize-overline = പാട്ട് തിരിച്ചറിയുക · പരീക്ഷണാത്മകം
# The command: in the tray menu, the shortcuts, the palette, and on the search box.
recognize-song = പാട്ട് തിരിച്ചറിയുക
recognize-experimental = പരീക്ഷണാത്മകം
recognize-waiting = ശബ്ദത്തിനായി കാത്തിരിക്കുന്നു…
recognize-waiting-line = മറ്റൊരു ആപ്പിൽ പാട്ട് പ്ലേ ചെയ്യുക
recognize-listening = കേൾക്കുന്നു…
recognize-listening-line = കേൾക്കുന്നുണ്ട്, പ്ലേ ചെയ്യുന്നത് തുടരുക
recognize-identifying = തിരിച്ചറിയുന്നു…
recognize-identifying-line = Shazam-നോട് ചോദിക്കുന്നു
recognize-no-match = കണ്ടെത്തിയില്ല
recognize-no-match-line = ഈ പാട്ട് Shazam-ന് അറിയില്ല
recognize-failed = തിരിച്ചറിയാനായില്ല
recognize-unsupported = ഈ കമ്പ്യൂട്ടറിൽ പ്ലേ ചെയ്യുന്ന ശബ്ദം റെക്കോർഡ് ചെയ്യാനാവില്ല
recognize-headset-output = ഹെഡ്‌സെറ്റിലെ ശബ്ദം കേൾക്കാനാവില്ല. ശബ്ദം സ്പീക്കറിലേക്ക് മാറ്റി വീണ്ടും ശ്രമിക്കുക.
recognize-no-device = കേൾക്കാൻ ശബ്ദ ഔട്ട്പുട്ട് ഒന്നുമില്ല
recognize-nothing-playing = ഒന്നും പ്ലേ ചെയ്യുന്നില്ല
recognize-device-changed = ശബ്ദ ഔട്ട്പുട്ട് മാറി. വീണ്ടും ശ്രമിക്കുക.
recognize-offline = Shazam-ലേക്ക് കണക്റ്റ് ചെയ്യാനായില്ല. നിങ്ങളുടെ കണക്ഷൻ പരിശോധിക്കുക.
recognize-no-answer = Shazam പ്രതികരിച്ചില്ല. അല്പം കഴിഞ്ഞ് വീണ്ടും ശ്രമിക്കുക.
recognize-rate-limited = { $secs ->
    [one] Shazam-ന് ഒരു ഇടവേള വേണം. { $secs } സെക്കൻഡ് കഴിഞ്ഞ് വീണ്ടും ശ്രമിക്കുക.
   *[other] Shazam-ന് ഒരു ഇടവേള വേണം. { $secs } സെക്കൻഡ് കഴിഞ്ഞ് വീണ്ടും ശ്രമിക്കുക.
}
# Buttons on the card.
recognize-playing = ഇപ്പോൾ പ്ലേ ചെയ്യുന്നത്
recognize-play = പ്ലേ ചെയ്യുക
recognize-playlist = പ്ലേലിസ്റ്റിൽ ചേർക്കുക
recognize-cancel = റദ്ദാക്കുക
recognize-dismiss = ഒഴിവാക്കുക
toast-lyrics-saved = വരികൾ സേവ് ചെയ്തു
toast-lyrics-reset-failed = വരികൾ റീസെറ്റ് ചെയ്യാനായില്ല
