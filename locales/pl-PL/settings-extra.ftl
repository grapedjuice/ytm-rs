### Options and descriptions used in Settings.

extra-renderer-desc = Używa { $api } (wgpu) zamiast OpenGL. Zużywa około trzy razy więcej pamięci. Wypróbuj przy błędach obrazu w OpenGL. Jeśli { $api } nie ruszy, aplikacja wróci do OpenGL.
extra-channel-release-desc = Wersje stabilne nadają się do codziennego słuchania. Kompilacje nocne są eksperymentalne i mogą zawierać błędy.
extra-theme-accessible-name = Motyw: { $name }
extra-built-in = Wbudowany
extra-theme-author = Autor: { $name }
extra-theme-source = Źródło: { $source }
extra-system-shortcuts = Globalne skróty klawiszowe
extra-system-shortcuts-desc = Działają, gdy inne okno jest na wierzchu lub aplikacja jest zminimalizowana albo w zasobniku.
extra-shortcut-failed = Nie udało się zapisać skrótu
extra-shortcut-missing = Nie wykryto klawisza. Inna aplikacja może używać tego skrótu. Wypróbuj inny.
extra-shortcut-hold = Przytrzymaj także { $keys }, aby nie przechwytywać tekstu z innych aplikacji.
extra-shortcut-occupied = Skrót jest już przypisany do „{ $command }”.
extra-shortcut-press = Naciśnij nowy skrót.
extra-shortcut-wait = Oczekiwanie na klawisz
extra-shortcuts-wayland = Wayland nie pozwala wykrywać klawiszy w tle. Steruj Aeri skrótami multimedialnymi środowiska pulpitu.
extra-shortcuts-blocked = System nie pozwolił Aeri skonfigurować skrótów.
extra-unavailable-here = Tutaj niedostępne
extra-shortcut-app-conflict = Inna aplikacja może używać tego skrótu
extra-reset = Przywróć
extra-shortcut-clear = Wyczyść
extra-shortcuts-on = Używaj skrótów w całym systemie
extra-shortcuts-focused = Tylko gdy to okno jest na wierzchu
extra-shortcuts-focused-desc = Gdy inna aplikacja jest na wierzchu, to ona dostaje te klawisze. Pokazywanie i ukrywanie okna nadal działa.
themes-installed = Zainstalowano
themes-remove = Usuń
themes-update-available = Dostępna aktualizacja
themes-import = Importuj plik motywu
themes-top = Najpopularniejsze motywy społeczności
themes-browse = Przeglądaj wszystkie motywy
themes-downloads = { $count ->
    [one] 1 pobranie
    [few] { $count } pobrania
    [many] { $count } pobrań
   *[other] { $count } pobrania
    }
themes-by-and-downloads = autor: { $name } · { $downloads }
themes-link-install = Zainstaluj ten motyw
themes-applied = Zastosowano motyw { $name }
themes-installed-toast = Zainstalowano { $name }
themes-updated = { $name } jest aktualny
themes-updated-several =
    { $count ->
        [one] { $count } motyw jest aktualny
        [few] { $count } motywy są aktualne
        [many] { $count } motywów jest aktualnych
       *[other] { $count } motywów jest aktualnych
    }
themes-update-failed = Nie udało się zaktualizować { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Nie udało się zaktualizować { $count } motywu. { $reason }
        [few] Nie udało się zaktualizować { $count } motywów. { $reason }
        [many] Nie udało się zaktualizować { $count } motywów. { $reason }
       *[other] Nie udało się zaktualizować { $count } motywów. { $reason }
    }
themes-removed = Usunięto { $name }
themes-remove-failed = Nie udało się usunąć { $name }
themes-already-included = { $name } jest już dołączony
themes-failed-unreachable = Nie udało się połączyć ze stroną motywów. Sprawdź połączenie i spróbuj ponownie.
themes-failed-no-site = Instalowanie motywów ze strony nie jest jeszcze dostępne.
themes-failed-not-found = Nie znaleziono tego motywu. Mógł zostać usunięty.
themes-failed-newer = Ten motyw wymaga nowszej wersji Aeri.
themes-failed-invalid = To nie jest prawidłowy plik motywu.
themes-failed-save = Nie udało się zapisać motywu.
