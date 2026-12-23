### App interface.

status-upload-complete = अपलोड पूर्ण ({ $count })। YouTube Music को ट्रैक संसाधित करने में एक मिनट लग सकता है।
status-upload-failed = अपलोड विफल: { $details }
status-upload-partial = अपलोड किया गया: { $count }। विफल: { $details }
status-upload-duplicate = { $name } (पहले से आपके अपलोड में है)
status-waiting-transfer = पसंदीदा संगीत में जोड़ने के लिए स्थानांतरण समाप्त होने की प्रतीक्षा की जा रही है...
status-liking-progress = पसंद जोड़ना: { $total } में से { $done }…
status-unliking-progress = पसंद हटाई जा रही है: { $total } में से { $done }…
status-playlist-created = प्लेलिस्ट बनाई गई
status-new-playlist-tracks = नई प्लेलिस्ट में ट्रैक जोड़े गए: { $count }
status-playlist-added = प्लेलिस्ट में जोड़ा गया
status-playlist-updated = प्लेलिस्ट अपडेट की गई
status-picture-unreadable = वह चित्र पढ़ा नहीं जा सका। JPEG, PNG या WebP आज़माएँ।
status-playlist-sorted = प्लेलिस्ट क्रमबद्ध
status-playlist-sort-failed = प्लेलिस्ट को सॉर्ट नहीं किया जा सका
status-playlist-move-failed = YouTube Music ने वह कदम नहीं उठाया
status-library-saved = पुस्तकालय में सहेजा गया
status-library-removed = लाइब्रेरी से हटा दिया गया
status-unsubscribed = सदस्यता समाप्त
status-subscribe-failed = सदस्यता नहीं ले सका
status-unsubscribe-failed = सदस्यता समाप्त नहीं की जा सकी
status-like-success = पसंद जोड़ी गईं: { $count }
status-like-refused = YouTube Music ने परिवर्तन स्वीकार नहीं किया। थोड़ी देर में पुनः प्रयास करें.
status-refused-count = YouTube Music ने इनकार कर दिया: { $count }
status-removed-liked = पसंद किए गए गानों से हटा दिया गया
status-download-batch = डाउनलोडिंग ट्रैक: { $count }
status-download-collection = “{ $title }” से डाउनलोडिंग: { $count }
status-download-stopped = डाउनलोड करना बंद कर दिया गया{ $name }: { $songs } सहेजा गया
status-download-already = पहले ही डाउनलोड किया जा चुका है
status-download-name-already = “{ $title }” पहले ही डाउनलोड हो चुका है
status-download-done = डाउनलोड किया गया{ $name }: { $songs }
status-download-already-count = { $count } पहले से ही मौजूद है
status-download-fail-count = { $count } डाउनलोड नहीं किया जा सका ({ $details })
status-play-premium = “{ $title }” को YouTube Music Premium की आवश्यकता है
status-play-sign-in = “{ $title }” खेलने के लिए साइन इन करें
status-age-restricted = यह आयु-प्रतिबंधित है
status-songs = { $count ->
    [one] { $count } गाना
   *[other] { $count } गाने
}
status-episodes = { $count } एपिसोड
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } बार चला
   *[other] { $shown } बार चला
}
status-subscribers = { $count ->
    [one] { $shown } सदस्य
   *[other] { $shown } सदस्य
}
status-download-quoted-title = “{ $title }”
discord-view-artist = कलाकार देखें
discord-view-album = एल्बम देखें
status-kept-downloaded = डाउनलोड रखा: इस प्लेलिस्ट में जोड़े गाने भी डाउनलोड होते हैं
status-not-kept-downloaded = अब डाउनलोड नहीं रखा जाता। जो गाने डाउनलोड हो चुके हैं, वे रहते हैं
status-resumed-at = जहाँ छोड़ा था, वहीं से, { $time } पर
status-downloads-moved = आपका संगीत अब Aeri फ़ोल्डर में है
status-downloads-moved-but = { $count ->
    [one] { $count } फ़ाइल नहीं ले जाई जा सकी और अब भी पुराने फ़ोल्डर में है
   *[other] { $count } फ़ाइलें नहीं ले जाई जा सकीं और अब भी पुराने फ़ोल्डर में हैं
}
status-downloads-not-moved = आपका संगीत नहीं ले जाया जा सका। वह अब भी पुराने फ़ोल्डर में है।
