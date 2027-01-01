### Options and descriptions used in Settings.

extra-renderer-desc = OpenGL-ന് പകരം { $api } (wgpu) ഉപയോഗിക്കുക. ഇതിന് ഏകദേശം മൂന്നിരട്ടി മെമ്മറി വേണം, OpenGL തെറ്റായി വരയ്ക്കുന്നെങ്കിൽ ഉപകാരപ്പെടും. { $api } തുടങ്ങാനായില്ലെങ്കിൽ OpenGL-ലേക്ക് മടങ്ങും.
extra-channel-release-desc = സ്റ്റേബിൾ റിലീസുകൾ ദൈനംദിന ഉപയോഗത്തിന് തയ്യാറാണ്. നൈറ്റ്‌ലി ബിൽഡുകൾ പരീക്ഷണാത്മകമാണ്, തകരാറുണ്ടാകാം.
extra-theme-accessible-name = തീം: { $name }
extra-built-in = ആപ്പിനൊപ്പമുള്ളത്
extra-theme-author = നിർമ്മിച്ചത്: { $name }
extra-theme-source = ഉറവിടം: { $source }
extra-system-shortcuts = സിസ്റ്റത്തിലുടനീളമുള്ള കുറുക്കുവഴികൾ
extra-system-shortcuts-desc = മറ്റൊരു ആപ്പ് മുന്നിലായിരിക്കുമ്പോഴും, വിൻഡോ ചെറുതാക്കിയിരിക്കുമ്പോഴും ട്രേയിലായിരിക്കുമ്പോഴും ഇവ പ്രവർത്തിക്കും.
extra-shortcut-failed = ആ കുറുക്കുവഴി സേവ് ചെയ്യാനായില്ല
extra-shortcut-missing = കീ ഒന്നും ലഭിച്ചില്ല. മറ്റൊരു ആപ്പ് ആ കുറുക്കുവഴി ഉപയോഗിക്കുന്നുണ്ടാകാം, അതിനാൽ വേറൊന്ന് പരീക്ഷിക്കുക.
extra-shortcut-hold = മറ്റ് ആപ്പുകളിലെ ടൈപ്പിംഗിനെ ബാധിക്കാതിരിക്കാൻ { $keys } കൂടി അമർത്തിപ്പിടിക്കുക.
extra-shortcut-occupied = “{ $command }” എന്നതിന് ഇതിനകം നൽകിയിട്ടുണ്ട്.
extra-shortcut-press = പുതിയ കുറുക്കുവഴി അമർത്തുക.
extra-shortcut-wait = കീ അമർത്താൻ കാത്തിരിക്കുന്നു
extra-shortcuts-wayland = പശ്ചാത്തലത്തിൽ കീകൾ ശ്രദ്ധിക്കാൻ Wayland ആപ്പുകളെ അനുവദിക്കുന്നില്ല. Aeri നിയന്ത്രിക്കാൻ നിങ്ങളുടെ ഡെസ്ക്ടോപ്പിന്റെ മീഡിയ കുറുക്കുവഴികൾ ഉപയോഗിക്കുക.
extra-shortcuts-blocked = കുറുക്കുവഴികൾ സജ്ജമാക്കാൻ സിസ്റ്റം Aeri-യെ അനുവദിച്ചില്ല.
extra-unavailable-here = ഇവിടെ ലഭ്യമല്ല
extra-shortcut-app-conflict = മറ്റൊരു ആപ്പ് ഇത് ഉപയോഗിക്കുന്നുണ്ടാകാം
extra-reset = റീസെറ്റ് ചെയ്യുക
extra-shortcut-clear = മായ്ക്കുക
extra-shortcuts-on = സിസ്റ്റത്തിലുടനീളമുള്ള കുറുക്കുവഴികൾ ഉപയോഗിക്കുക
extra-shortcuts-focused = ഈ വിൻഡോ മുന്നിലായിരിക്കുമ്പോൾ മാത്രം
extra-shortcuts-focused-desc = മറ്റൊരു ആപ്പ് മുന്നിലായിരിക്കുമ്പോൾ ഈ കീകൾ അതിന് ലഭിക്കും. "വിൻഡോ കാണിക്കുക അല്ലെങ്കിൽ മറയ്ക്കുക" അപ്പോഴും പ്രവർത്തിക്കും.
themes-installed = ഇൻസ്റ്റാൾ ചെയ്തവ
themes-remove = നീക്കുക
# On an installed theme's card.
themes-update-available = അപ്‌ഡേറ്റ് ലഭ്യമാണ്
themes-import = തീം ഫയൽ ഇംപോർട്ട് ചെയ്യുക
themes-community = കമ്മ്യൂണിറ്റിയിൽ നിന്നുള്ള തീമുകൾ
# The two lists of them: the most downloaded and the newest.
themes-popular = ജനപ്രിയം
themes-new = പുതിയവ
themes-show-more = കൂടുതൽ കാണിക്കുക
themes-all-installed = ഇവയെല്ലാം നിങ്ങൾക്ക് ഇതിനകം ഉണ്ട്.
themes-browse = എല്ലാ തീമുകളും കാണുക
themes-downloads =
    { $count ->
        [one] 1 ഡൗൺലോഡ്
       *[other] { $count } ഡൗൺലോഡുകൾ
    }
themes-by-and-downloads = നിർമ്മിച്ചത്: { $name } · { $downloads }
# { $age }: how long a theme has been out, one of the themes-age- messages.
themes-by-and-age = നിർമ്മിച്ചത്: { $name } · { $age }
themes-age-today = ഇന്ന്
themes-age-yesterday = ഇന്നലെ
themes-age-days =
    { $count ->
        [one] { $count } ദിവസം മുമ്പ്
       *[other] { $count } ദിവസം മുമ്പ്
    }
themes-age-weeks =
    { $count ->
        [one] { $count } ആഴ്ച മുമ്പ്
       *[other] { $count } ആഴ്ച മുമ്പ്
    }
themes-age-months =
    { $count ->
        [one] { $count } മാസം മുമ്പ്
       *[other] { $count } മാസം മുമ്പ്
    }
themes-age-years =
    { $count ->
        [one] { $count } വർഷം മുമ്പ്
       *[other] { $count } വർഷം മുമ്പ്
    }
themes-link-install = ഈ തീം ഇൻസ്റ്റാൾ ചെയ്യുക
themes-applied = { $name } എന്ന തീം പ്രയോഗിച്ചു
themes-installed-toast = { $name } ഇൻസ്റ്റാൾ ചെയ്തു
themes-updated = { $name } അപ്‌ഡേറ്റ് ചെയ്തു
themes-updated-several =
    { $count ->
        [one] { $count } തീം അപ്‌ഡേറ്റ് ചെയ്തു
       *[other] { $count } തീമുകൾ അപ്‌ഡേറ്റ് ചെയ്തു
    }
# { $reason }: a sentence saying why, one of the themes-failed- messages.
themes-update-failed = { $name } അപ്‌ഡേറ്റ് ചെയ്യാനായില്ല. { $reason }
themes-update-failed-several =
    { $count ->
        [one] { $count } തീം അപ്‌ഡേറ്റ് ചെയ്യാനായില്ല. { $reason }
       *[other] { $count } തീമുകൾ അപ്‌ഡേറ്റ് ചെയ്യാനായില്ല. { $reason }
    }
themes-removed = { $name } നീക്കി
themes-remove-failed = { $name } നീക്കാനായില്ല
themes-already-included = { $name } ഇതിനകം ആപ്പിലുണ്ട്
themes-failed-unreachable = തീം സൈറ്റിലേക്ക് കണക്റ്റ് ചെയ്യാനായില്ല. നിങ്ങളുടെ കണക്ഷൻ പരിശോധിച്ച് വീണ്ടും ശ്രമിക്കുക.
themes-failed-no-site = സൈറ്റിൽ നിന്ന് തീമുകൾ ഇൻസ്റ്റാൾ ചെയ്യുന്നത് ഇതുവരെ ലഭ്യമല്ല.
themes-failed-not-found = ആ തീം കണ്ടെത്തിയില്ല. അത് നീക്കം ചെയ്തിരിക്കാം.
themes-failed-newer = ഈ തീമിന് Aeri-യുടെ പുതിയ പതിപ്പ് വേണം.
themes-failed-invalid = അത് സാധുവായ ഒരു തീം ഫയലല്ല.
themes-failed-save = തീം സേവ് ചെയ്യാനായില്ല.
