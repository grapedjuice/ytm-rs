### Options and descriptions used in Settings.

extra-renderer-desc = Folosește { $api } (wgpu) în loc de OpenGL. Consumă de aproximativ trei ori mai multă memorie și este util dacă OpenGL afișează incorect interfața. Dacă { $api } nu pornește, se revine la OpenGL.
extra-channel-release-desc = Versiunile stabile sunt potrivite pentru utilizarea zilnică. Versiunile Nightly sunt experimentale și pot avea erori.
extra-theme-accessible-name = Temă: { $name }
extra-built-in = Încorporată
extra-theme-author = de { $name }
extra-theme-source = Din { $source }
extra-system-shortcuts = Comenzi rapide globale
extra-system-shortcuts-desc = Funcționează și când altă aplicație este în prim-plan sau când fereastra este minimizată ori se află în zona de notificare.
extra-shortcut-failed = Nu s-a putut salva comanda rapidă
extra-shortcut-missing = Nu s-a detectat nicio tastă. E posibil ca altă aplicație să folosească deja comanda rapidă. Încearcă alta.
extra-shortcut-hold = Ține apăsate și tastele { $keys } pentru a nu intercepta ce scrii în alte aplicații.
extra-shortcut-occupied = Comanda este deja atribuită acțiunii „{ $command }”.
extra-shortcut-press = Apasă noua combinație de taste.
extra-shortcut-wait = Se așteaptă apăsarea unei taste
extra-shortcuts-wayland = Wayland nu permite aplicațiilor să detecteze tastele apăsate în fundal. Folosește comenzile multimedia ale mediului desktop pentru a controla Aeri.
extra-shortcuts-blocked = Sistemul nu a permis aplicației Aeri să configureze comenzile rapide.
extra-unavailable-here = Indisponibil aici
extra-shortcut-app-conflict = Este posibil să fie folosită de altă aplicație
extra-reset = Resetează
extra-shortcut-clear = Șterge
extra-shortcuts-on = Folosește comenzi rapide globale
extra-shortcuts-focused = Doar când fereastra este în prim-plan
extra-shortcuts-focused-desc = Când altă aplicație este în prim-plan, aceasta primește comenzile. Comanda de afișare sau ascundere a ferestrei funcționează în continuare.
themes-installed = Instalate
themes-remove = Elimină
themes-update-available = Actualizare disponibilă
themes-import = Importă o temă din fișier
themes-community = Teme din comunitate
themes-popular = Populare
themes-new = Noi
themes-show-more = Afișează mai multe
themes-all-installed = Le ai deja pe toate.
themes-browse = Vezi toate temele
themes-downloads = { $count ->
        [one] O descărcare
        [few] { $count } descărcări
       *[other] { $count } de descărcări
    }
themes-by-and-downloads = de { $name } · { $downloads }
themes-by-and-age = de { $name } · { $age }
themes-age-today = azi
themes-age-yesterday = ieri
themes-age-days =
    { RO_PLURAL($count) ->
        [one] acum { $count } zi
        [few] acum { $count } zile
       *[other] acum { $count } de zile
    }
themes-age-weeks =
    { RO_PLURAL($count) ->
        [one] acum { $count } săptămână
        [few] acum { $count } săptămâni
       *[other] acum { $count } de săptămâni
    }
themes-age-months =
    { RO_PLURAL($count) ->
        [one] acum { $count } lună
        [few] acum { $count } luni
       *[other] acum { $count } de luni
    }
themes-age-years =
    { RO_PLURAL($count) ->
        [one] acum { $count } an
        [few] acum { $count } ani
       *[other] acum { $count } de ani
    }
themes-link-install = Instalează această temă
themes-applied = S-a aplicat tema „{ $name }”
themes-installed-toast = S-a instalat tema „{ $name }”
themes-updated = { $name } este la zi
themes-updated-several =
    { RO_PLURAL($count) ->
        [one] { $count } temă este la zi
        [few] { $count } teme sunt la zi
       *[other] { $count } de teme sunt la zi
    }
themes-update-failed = Nu s-a putut actualiza { $name }. { $reason }
themes-update-failed-several =
    { RO_PLURAL($count) ->
        [one] Nu s-a putut actualiza { $count } temă. { $reason }
        [few] Nu s-au putut actualiza { $count } teme. { $reason }
       *[other] Nu s-au putut actualiza { $count } de teme. { $reason }
    }
themes-removed = S-a eliminat tema „{ $name }”
themes-remove-failed = Nu s-a putut elimina tema „{ $name }”
themes-already-included = Tema „{ $name }” este deja inclusă
themes-failed-unreachable = Nu s-a putut accesa site-ul de teme. Verifică conexiunea și încearcă din nou.
themes-failed-no-site = Instalarea temelor de pe site nu este încă disponibilă.
themes-failed-not-found = Tema nu a fost găsită. Este posibil să fi fost eliminată.
themes-failed-newer = Această temă necesită o versiune mai nouă de Aeri.
themes-failed-invalid = Fișierul nu conține o temă validă.
themes-failed-save = Nu s-a putut salva tema.
