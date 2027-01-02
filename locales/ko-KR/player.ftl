### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. 남은 시간 표시
player-time-show-length = { $time }. 곡 길이 표시
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, 성인용
player-live = 실시간

# From the interface-wide catalog (#228).
player-full-screen = 전체 화면
player-exit-full-screen = 전체 화면 종료
player-pip = PIP(Picture in Picture)
player-with-shortcut = { $action } ({ $key })
player-fit-video = 화면에 맞춤
player-fill-video = 화면을 가득 채우세요
player-comments = 댓글
player-likes = 좋아요 · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = 가장 많이 다시 들은 구간
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = 가장 많이 다시 들은 구간 · { $time }
player-related = 관련 항목
player-loading-related = 관련 항목 불러오는 중…
player-no-related = 이 곡과 관련된 항목이 없습니다
player-related-load-failed = 관련 음악을 불러올 수 없습니다
player-no-lyrics = 이 노래에는 가사가 없습니다.
player-video-lyrics = 가사가 노래에 맞춰져 있음: 노래로 전환
player-loading-lyrics = 가사 불러오는 중…
player-resume-autoscroll = 자동 스크롤 재개
player-lyrics-unsynced = 이 가사는 동기화되지 않습니다
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = 줄 복사
player-copy-lyrics = 가사 복사
player-lyric-line-copied = 줄이 복사되었습니다
player-lyrics-copied = 가사가 복사되었습니다
player-sync-syllable = 음절 동기화됨
player-sync-word = 워드 동기화됨
player-sync-line = 라인 동기화됨
player-sync-none = 동기화되지 않음
player-lyrics-source = 가사 출처
player-only-lyrics-source = 가사 출처 · 하나만 검색됨
player-lyrics-source-name = 가사 출처: { $name }
player-lyrics-original-retimed = 원곡 기준으로 타이밍 조정됨
player-lyrics-from-unison = Unison의 가사
player-lyrics-submitted-by = { $name } 님이 제출
# Under the lyrics, who wrote the song.
player-lyrics-written-by = 작사: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = 작사: { $names } 및 { $last }
player-timing = 타이밍
player-lyrics-later = 나중에 가사(+0.1초)
player-lyrics-earlier = 이전 가사(−0.1초)
player-timing-reset = 이 노래의 가사 타이밍입니다. 재설정하려면 두 번 클릭하세요.
player-translation-language = 번역 · { $language }
player-nothing-playing = 재생 중인 항목이 없습니다.
player-full-window = 전체창
player-more = 더보기
player-less = 덜
player-volume-level = 볼륨 { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $pitch }반음
player-reverb-amount = 리버브 { $percent }%
player-bass-amount = 저음 +{ $percent }%
player-vibe-slowed = 느리게
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = 빠르게
player-sound-saved = 이 곡에 저장됨
player-remember-song = 이 곡에 기억하기
player-playing-playlist = 재생목록에서 재생 중
player-playing-album = 앨범에서 재생 중
player-playing-artist = 아티스트의 재생
player-playing-podcast = 팟캐스트에서 재생 중
player-playing-library = 보관함에서 재생 중
player-playing-search = 검색에서 재생 중
player-playing-radio = 라디오에서 재생 중
player-playing-from = 재생 위치
player-reshuffle = 다시 섞기
player-shuffle-on = 셔플 켜기
player-shuffle-off = 셔플 끄기
player-repeat-off = 반복 안함
player-repeat-all = 모두 반복
player-repeat-one = 이 노래를 반복해 보세요
player-hide-queue = 대기열 숨기기
player-show-queue = 대기열 표시
player-play-item = { $title } 플레이
player-pause-item = 일시정지 { $title }
player-next-song = 다음곡
player-previous-song = 이전곡
player-added-by = { $name }에 의해 추가됨
player-play-next = 다음 플레이
player-start-radio = 라디오 시작
player-go-to-album = 앨범 바로가기
player-go-to-artist = 아티스트로 이동
player-sleep-timer = 취침 타이머
player-sleep-off = 끄기
player-sleep-minutes = { $minutes }분
player-sleep-song-end = 곡 끝
player-search-lyrics = 가사 검색…
player-reset-lyrics = 자동 가사로 되돌리기
np-look-theme = 커버
np-look-record = 레코드
np-look-poster = 포스터
np-look-words = 가사만
np-look-previous = 이전 스타일
np-look-next = 다음 스타일
# Sing: turns the singer down so you can sing along
sing = 따라 부르기
sing-tip = 따라 부르기: 가수 목소리를 낮춥니다
sing-unavailable = 팟캐스트, 실시간 스트림, 길이를 알 수 없는 트랙에서는 따라 부르기를 쓸 수 없습니다
sing-intro = 따라 부르기는 어떤 곡이든 가수 목소리를 낮춰 따라 부를 수 있게 합니다.
sing-download = 한 번만 { $size }를 다운로드하면 됩니다.
sing-local = 이 컴퓨터에서 실행되며, 어디로도 보내지 않습니다.
sing-off-idle = 꺼져 있는 동안에는 아무것도 실행되지 않습니다.
sing-install = 다운로드
sing-downloading = { $total } 중 { $done } 다운로드 중
sing-cancel = 취소
sing-install-failed = 다운로드가 끝나지 않았습니다: { $error }
sing-damaged = 따라 부르기 파일 일부가 손상되었습니다. 다시 다운로드해 복구하세요.
sing-turn-on = 켜기
sing-turn-off = 끄기
sing-reset = 재설정
sing-vocals = 보컬
sing-preparing = 보컬을 준비하는 중…
sing-full = 보컬 그대로: 아무것도 실행되지 않습니다.
sing-failed = 따라 부르기가 멈췄습니다: { $error }
sing-out-of-step = 보컬이 이 곡과 맞지 않아 원래대로 재생합니다.
sing-jam = 이 소리는 본인만 들으며, 함께 듣기의 다른 사람은 듣지 않습니다.
sing-model = 어떤 보컬
sing-model-all = 모든 보컬
sing-model-lead = 메인 보컬만
sing-model-all-desc = 코러스를 포함해 모든 목소리를 뺍니다.
sing-model-lead-desc = 코러스와 화음을 남깁니다. 겹쳐 녹음된 메인 보컬은 남을 수 있습니다.
