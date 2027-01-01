### Options and descriptions used in Settings.

extra-renderer-desc = OpenGL के बजाय { $api } (wgpu) का उपयोग करें। यह लगभग तीन गुना मेमोरी लेता है और यदि OpenGL गलत तरीके से खींचता है तो यह उपयोगी है। यदि { $api } प्रारंभ नहीं हो पाता है तो वापस OpenGL पर आ जाता है।
extra-channel-release-desc = स्थिर रिलीज़ प्रतिदिन सुनने के लिए तैयार हैं। रात्रिकालीन निर्माण प्रायोगिक हैं और टूट सकते हैं।
extra-theme-accessible-name = थीम: { $name }
extra-built-in = निर्मित
extra-theme-author = { $name } द्वारा
extra-theme-source = { $source } से
extra-system-shortcuts = सिस्टम-व्यापी शॉर्टकट
extra-system-shortcuts-desc = ये तब काम करते हैं जब कोई अन्य ऐप सामने हो, या विंडो छोटी हो या ट्रे में हो।
extra-shortcut-failed = उस शॉर्टकट को सहेजा नहीं जा सका
extra-shortcut-missing = कोई चाबी नहीं आई। हो सकता है कि कोई अन्य ऐप उस शॉर्टकट का उपयोग कर रहा हो, इसलिए कोई दूसरा शॉर्टकट आज़माएं।
extra-shortcut-hold = { $keys } को भी दबाए रखें, ताकि टाइपिंग अन्य ऐप्स से न ली जाए।
extra-shortcut-occupied = पहले से ही “{ $command }” को सौंपा गया है।
extra-shortcut-press = नया शॉर्टकट दबाएं।
extra-shortcut-wait = कुंजी की प्रतीक्षा में
extra-shortcuts-wayland = Wayland ऐप्स को पृष्ठभूमि में कुंजियाँ देखने नहीं देता। Aeri को नियंत्रित करने के लिए अपने डेस्कटॉप के मीडिया शॉर्टकट का उपयोग करें।
extra-shortcuts-blocked = सिस्टम Aeri को शॉर्टकट सेट करने नहीं देगा।
extra-unavailable-here = यहां उपलब्ध नहीं है
extra-shortcut-app-conflict = हो सकता है कि कोई अन्य ऐप इसका उपयोग कर रहा हो
extra-reset = रीसेट करें
extra-shortcut-clear = साफ़ करें
extra-shortcuts-on = सिस्टम-व्यापी शॉर्टकट इस्तेमाल करें
extra-shortcuts-focused = केवल जब यह विंडो सामने हो
extra-shortcuts-focused-desc = जब कोई और ऐप सामने हो, तो ये कुंजियाँ उसे मिलती हैं। विंडो दिखाना या छिपाना फिर भी काम करता है।
themes-installed = इंस्टॉल की गईं
themes-remove = हटाएँ
themes-update-available = अपडेट उपलब्ध है
themes-import = थीम फ़ाइल आयात करें
themes-community = समुदाय की थीम
themes-popular = लोकप्रिय
themes-new = नई
themes-show-more = और दिखाएँ
themes-all-installed = ये सभी आपके पास पहले से हैं।
themes-browse = सभी थीमें देखें
themes-downloads = { $count ->
    [one] { $count } डाउनलोड
   *[other] { $count } डाउनलोड
    }
themes-by-and-downloads = { $name } द्वारा · { $downloads }
themes-by-and-age = { $name } द्वारा · { $age }
themes-age-today = आज
themes-age-yesterday = कल
themes-age-days =
    { $count ->
        [one] { $count } दिन पहले
       *[other] { $count } दिन पहले
    }
themes-age-weeks =
    { $count ->
        [one] { $count } सप्ताह पहले
       *[other] { $count } सप्ताह पहले
    }
themes-age-months =
    { $count ->
        [one] { $count } महीना पहले
       *[other] { $count } महीने पहले
    }
themes-age-years =
    { $count ->
        [one] { $count } साल पहले
       *[other] { $count } साल पहले
    }
themes-link-install = यह थीम इंस्टॉल करें
themes-applied = थीम { $name } लागू की गई
themes-installed-toast = { $name } इंस्टॉल की गई
themes-updated = { $name } अप-टू-डेट है
themes-updated-several =
    { $count ->
        [one] { $count } थीम अप-टू-डेट है
       *[other] { $count } थीम अप-टू-डेट हैं
    }
themes-update-failed = { $name } को अपडेट नहीं किया जा सका। { $reason }
themes-update-failed-several =
    { $count ->
        [one] { $count } थीम को अपडेट नहीं किया जा सका। { $reason }
       *[other] { $count } थीम को अपडेट नहीं किया जा सका। { $reason }
    }
themes-removed = { $name } हटाई गई
themes-remove-failed = { $name } नहीं हटाई जा सकी
themes-already-included = { $name } पहले से शामिल है
themes-failed-unreachable = थीम साइट तक नहीं पहुँच सके। कनेक्शन जाँचें और फिर कोशिश करें।
themes-failed-no-site = साइट से थीमें इंस्टॉल करना अभी उपलब्ध नहीं है।
themes-failed-not-found = वह थीम नहीं मिली। हो सकता है उसे हटा दिया गया हो।
themes-failed-newer = इस थीम के लिए Aeri का नया संस्करण चाहिए।
themes-failed-invalid = यह मान्य थीम फ़ाइल नहीं है।
themes-failed-save = थीम सहेजी नहीं जा सकी।
