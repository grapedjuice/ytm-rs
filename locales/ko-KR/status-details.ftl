### App interface.

status-upload-complete = 업로드가 완료되었습니다({ $count }). YouTube Music는 트랙을 처리하는 데 1분 정도 걸릴 수 있습니다.
status-upload-failed = 업로드 실패: { $details }
status-upload-partial = 업로드됨: { $count }. 실패: { $details }
status-upload-duplicate = { $name } (이미 업로드됨)
status-waiting-transfer = 좋아요 표시한 음악에 추가가 완료되기를 기다리는 중…
status-liking-progress = 좋아요 추가하기: { $total }의 { $done }…
status-unliking-progress = 좋아요 제거: { $total }의 { $done }…
status-playlist-created = 재생목록이 생성되었습니다.
status-new-playlist-tracks = 새 재생 목록에 트랙이 추가되었습니다: { $count }
status-playlist-added = 재생목록에 추가되었습니다
status-added-playlists =
    { $count ->
        [one] 재생목록에 추가했습니다
       *[other] 재생목록 { $count }개에 추가했습니다
    }
status-removed-playlists =
    { $count ->
        [one] 재생목록에서 삭제했습니다
       *[other] 재생목록 { $count }개에서 삭제했습니다
    }
status-saved-to = { $playlist }에 저장됨
status-playlist-updated = 재생목록이 업데이트되었습니다.
status-playlists-updated = 재생목록을 업데이트했습니다
status-picture-unreadable = 해당 이미지를 읽을 수 없습니다. JPEG, PNG 또는 WebP를 사용해 보세요.
status-playlist-sorted = 재생목록이 정렬되었습니다.
status-playlist-sort-failed = 재생목록을 정렬할 수 없습니다.
status-playlist-move-failed = YouTube Music는 그런 움직임을 취하지 않았습니다
status-library-saved = 라이브러리에 저장되었습니다
status-library-removed = 라이브러리에서 제거되었습니다.
status-speed-dial-pinned = “다시 들어보세요”에 고정했습니다
status-speed-dial-unpinned = “다시 들어보세요”에서 고정을 해제했습니다
status-not-interested = 홈에서 제거됨
status-artist-hidden = { $name }이(가) 숨겨졌습니다. 설정 › 콘텐츠 및 등급에서 다시 표시할 수 있습니다.
status-hidden-from-sidebar = 사이드바에서 숨겼습니다. 보관함 › 재생목록의 해당 메뉴에서 다시 표시할 수 있습니다.
status-unsubscribed = 구독 취소됨
status-subscribe-failed = 구독할 수 없습니다
status-unsubscribe-failed = 구독을 취소할 수 없습니다.
status-like-success = 좋아요 추가됨: { $count }
status-like-refused = YouTube Music는 변경 사항을 수락하지 않았습니다. 잠시 후에 다시 시도해 보세요.
status-refused-count = YouTube Music 거부됨: { $count }
status-removed-liked = 좋아요 표시한 노래에서 삭제되었습니다.
status-download-batch = 트랙 다운로드 중: { $count }
status-download-collection = “{ $title }”에서 다운로드: { $count }
status-download-stopped = 다운로드 중지됨{ $name }: { $songs }가 저장됨
status-download-already = 이미 다운로드됨
status-download-name-already = “{ $title }”는 이미 다운로드되었습니다.
status-download-done = 다운로드됨{ $name }: { $songs }
status-download-already-count = { $count }가 이미 있습니다
status-download-fail-count = { $count }를 다운로드할 수 없습니다. ({ $details })
status-play-premium = “{ $title }”에는 YouTube Music Premium가 필요합니다.
status-play-sign-in = “{ $title }”를 플레이하려면 로그인하세요.
status-age-restricted = 연령 제한이 있습니다
status-upload-premium = 업로드한 곡은 이 앱에서 당분간 YouTube Music Premium이 필요합니다
status-songs = 노래 { $count }곡
status-episodes = 에피소드 { $count }개
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown }회 재생
status-subscribers = 구독자 { $shown }명
status-monthly-audience = { $count ->
    [one] 월간 청취자 { $shown }명
   *[other] 월간 청취자 { $shown }명
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = 아티스트 보기
discord-view-album = 앨범 보기
status-kept-downloaded = 다운로드 유지: 이 재생목록에 추가되는 곡도 다운로드됩니다
status-not-kept-downloaded = 더 이상 다운로드를 유지하지 않습니다. 이미 받은 곡은 남습니다
status-kept-cleaned-up = { $count ->
    [one] 유지 중인 재생목록에서 빠진 곡 1곡을 삭제했습니다
   *[other] 유지 중인 재생목록에서 빠진 곡 { $count }곡을 삭제했습니다
    }
status-resumed-at = 멈춘 곳, { $time }부터 이어서
status-settings-exported = 설정을 내보냈습니다
status-settings-export-failed = 설정을 내보내지 못했습니다: { $error }
status-settings-imported = 설정을 가져왔습니다. 다시 시작하는 중…
status-settings-not-a-settings-file = 이 앱의 설정 파일이 아니거나 손상되었습니다. 아무것도 바꾸지 않았습니다.
status-settings-from-newer-app = 그 설정은 더 새로운 버전의 앱에서 왔습니다. 먼저 앱을 업데이트하세요. 아무것도 바꾸지 않았습니다.
status-settings-file-empty = 그 설정 파일에 설정이 없습니다. 아무것도 바꾸지 않았습니다.
status-settings-file-unreadable = 그 파일을 읽지 못했습니다. 아무것도 바꾸지 않았습니다.
status-settings-bad-value = 그 설정 파일에 “{ $setting }”에 쓸 수 없는 값이 있습니다. 아무것도 바꾸지 않았습니다.

status-downloads-moved = 이제 음악이 Aeri 폴더에 있습니다
status-downloads-moved-but = 파일 { $count }개를 옮기지 못해 아직 이전 폴더에 있습니다
status-downloads-not-moved = 음악을 옮기지 못했습니다. 아직 이전 폴더에 있습니다.
