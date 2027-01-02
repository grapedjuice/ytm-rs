### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = 리캡

## The page.

recap-7-days = 7일
recap-30-days = 30일
recap-this-year = 올해
recap-all-time = 전체 기간
recap-this-account = 이 계정
recap-this-computer = 이 PC의 모든 사용자
recap-play-story = 스토리 재생
recap-share-card = 카드 공유
recap-error = 청취 기록을 읽을 수 없습니다
recap-history-updating = 청취 기록을 업데이트하는 중입니다. 잠시 후 다시 시도하세요.
recap-empty = 이 기간에 아직 재생한 곡이 없습니다
recap-empty-all = 아직 재생한 곡이 없습니다
recap-empty-desc = 이 컴퓨터에서 음악을 들으면 리캡이 채워집니다. 30초 이상의 곡을 절반 또는 4분 이상 들으면 1회 재생으로 집계됩니다.
recap-empty-go = 재생할 음악 찾기

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1분
       *[other] { $n }분
    }
recap-led-by = 의 음악, 1위는 { $artist }.
recap-of-music = 의 음악.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    { $song }을(를) { $plays ->
        [one] 한 번
       *[other] { $shown }번
    } 다시 들었습니다.
recap-a-day = 하루 { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $period ->
        [week] 이전 7일보다
        [month] 이전 30일보다
       *[year] 작년 이맘때보다
    } { $share } 더 많음
recap-less-than =
    { $period ->
        [week] 이전 7일보다
        [month] 이전 30일보다
       *[year] 작년 이맘때보다
    } { $share } 더 적음
# $times: 2, 3 or 4.
recap-times-as-much =
    { $period ->
        [week] 이전 7일의
        [month] 이전 30일의
       *[year] 작년 이맘때의
    } 약 { $times ->
        [2] 2배
       *[other] { $times }배
    }
recap-same-as =
    { $period ->
        [week] 이전 7일과
        [month] 이전 30일과
       *[year] 작년 이맘때와
    } 거의 비슷함
recap-active-days =
    { $days ->
        [one] 1일 중
       *[other] { $days }일 중
    } { $active }일 음악 감상
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = 일별
recap-by-week = 주별
recap-by-month = 월별
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = 주로 { $name }
recap-nothing = 재생 없음
recap-heard-through = 건너뛴 적 없음
recap-heard-through-note = { $plays }회 이상 재생했고 매번 끝까지 들은 곡
recap-when = 주로 듣는 시간
recap-peak-hours = 피크 시간대
recap-biggest-day = 가장 많이 들은 날
recap-longest-streak = 최장 연속 기록
recap-longest-streak-tip =
    음악을 연속으로 들은 일수입니다. 현재: { $n ->
        [one] 1일
       *[other] { $n }일
    }
recap-finish-rate = 끝까지 재생
recap-finish-rate-tip = 곡의 끝까지 도달한 재생 비율
recap-skip-rate = 건너뜀
recap-skip-rate-tip = 30초 이내에 넘어간 재생 비율
recap-started-from = 주로 시작한 곳
recap-monday = 월요일
recap-tuesday = 화요일
recap-wednesday = 수요일
recap-thursday = 목요일
recap-friday = 금요일
recap-saturday = 토요일
recap-sunday = 일요일
recap-mon = 월
recap-tue = 화
recap-wed = 수
recap-thu = 목
recap-fri = 금
recap-sat = 토
recap-sun = 일
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1곡
       *[other] { $shown }곡
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m }분
recap-hours-minutes-short = { $h }시간 { $m }분
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1회 재생
       *[other] { $shown }회 재생
    }
recap-days =
    { $n ->
        [one] 1일
       *[other] { $n }일
    }
recap-month-1 = 1월
recap-month-2 = 2월
recap-month-3 = 3월
recap-month-4 = 4월
recap-month-5 = 5월
recap-month-6 = 6월
recap-month-7 = 7월
recap-month-8 = 8월
recap-month-9 = 9월
recap-month-10 = 10월
recap-month-11 = 11월
recap-month-12 = 12월
recap-date = { $month } { $day }일
recap-date-year = { $year }년 { $month } { $day }일
recap-date-range = { $from } – { $to }
recap-hour-am = 오전 { $h }시
recap-hour-pm = 오후 { $h }시
recap-period-week = 최근 7일
recap-period-month = 최근 30일
recap-period-all = 전체 기간
recap-source-album = 앨범
recap-source-playlist = 재생목록
recap-source-artist = 아티스트
recap-source-queue = 대기줄
recap-source-history = 기록
recap-source-downloads = 다운로드
recap-source-uploads = 업로드
recap-source-other = 기타

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = 스타일
recap-format-discord = Discord
recap-format-cassette = 카세트
recap-format-poster = 페스티벌
recap-format-mosaic = 커버 맵
recap-format-fingerprint = 레코드
recap-look-cover = 커버 색상
recap-look-paper = 따뜻한 종이
recap-look-obsidian = 옵시디언 모노
recap-look-emerald = 딥 에메랄드
recap-card-hours =
    { $hours ->
        [one] 1시간
       *[other] { $shown }시간
    }
recap-card-hours-short = { $hours }시간
recap-card-side-a = A면
recap-card-side-b = B면
recap-card-heard-in = { $time } 감상 · { $period }
recap-card-blank-tape = 이 테이프에는 아직 아무것도 없습니다
recap-top-artists = 인기 아티스트
recap-top-songs = 인기 곡
recap-card-led-by = 1위 { $artist }
recap-card-record = 요일별 음반 홈, 많이 들은 시간대일수록 두꺼워집니다
recap-card-loudest = { $hour }에 가장 활발
recap-hours-unit =
    { $n ->
        [one] 시간
       *[other] 시간
    }
recap-minutes-unit =
    { $n ->
        [one] 분
       *[other] 분
    }
recap-card-heard-to-end = 끝까지 감상함

## The story.

recap-slide-time = 감상 시간
recap-slide-artist = 1위 아티스트
recap-slide-rhythm = 나의 리듬
recap-slide-top = 톱 5
recap-story-time-kicker =
    { $period ->
        [week] 최근 7일 동안 들은 시간
        [month] 최근 30일 동안 들은 시간
        [year] { $year }년에 들은 시간
       *[all] 지금까지 들은 시간
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] 시간
       *[other] 시간
    } { $m ->
        [one] 1분
       *[other] { $m }분
    }
recap-story-time-line =
    하루 평균 { $daily }이며, { $days ->
        [one] 1일 중
       *[other] { $days }일 중
    } { $active }일 음악을 들었습니다.
recap-story-no-artist = 아직 눈에 띄는 아티스트가 없습니다. 계속 들어 보세요.
recap-story-artist-share =
    { $period ->
        [week] 최근 7일 동안
        [month] 최근 30일 동안
        [year] { $year }년에
       *[all] 지금까지
    } 들은 전체 음악의 { $share }입니다.
recap-story-top-song =
    가장 많이 들은 곡: { $title } ({ $plays ->
        [one] 1회
       *[other] { $plays }회
    })
recap-story-stride = 가장 많이 듣는 시간
recap-story-no-rhythm = 조금 더 들으면 나만의 리듬이 나타납니다.
recap-story-late = 늦은 밤, 오후 10시~오전 4시
recap-story-daytime = 낮 시간, 오전 8시~오후 6시
recap-story-in-full =
    { $period ->
        [week] 최근 7일 전체 요약
        [month] 최근 30일 전체 요약
        [year] { $year }년 전체 요약
       *[all] 전체 청취 요약
    }
recap-story-with-2 = { $a }와(과) { $b }이(가) 이끌었습니다.
recap-story-with-3 = { $a }, { $b }, { $c }이(가) 이끌었습니다.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = 이전 슬라이드
recap-story-next = 다음 슬라이드
recap-story-close = 닫기
recap-save-slide = 슬라이드를 PNG로 저장

## Saving pictures.

recap-copy-png = PNG 복사
recap-save-png = PNG 저장
recap-save-as = 다른 이름으로 저장…
recap-save-note = PNG 저장은 이미지를 사진 폴더에 저장합니다.
recap-saving = 저장 중…
recap-making = 이미지 생성 중…
recap-copied = 이미지가 복사되었습니다
recap-saved = { $name } 저장됨
recap-save-failed = 이미지를 저장할 수 없습니다: { $error }
recap-no-pictures-folder = 사진 폴더가 없습니다
