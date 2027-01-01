### Options and descriptions used in Settings.

extra-renderer-desc = OpenGL 대신 { $api }(wgpu)를 사용하세요. 메모리가 약 3배 정도 필요하며 OpenGL가 잘못 그리는 경우 유용합니다. { $api }를 시작할 수 없는 경우 OpenGL로 대체됩니다.
extra-channel-release-desc = 일상적인 청취를 위한 안정적인 릴리스가 준비되어 있습니다. Nightly 빌드는 실험적이므로 중단될 수 있습니다.
extra-theme-accessible-name = 테마: { $name }
extra-built-in = 내장
extra-theme-author = 작성자: { $name }
extra-theme-source = { $source }에서
extra-system-shortcuts = 시스템 전반에 걸친 단축키
extra-system-shortcuts-desc = 다른 앱이 앞에 있거나 창이 최소화되어 있거나 트레이에 있는 동안 작동합니다.
extra-shortcut-failed = 바로가기를 저장할 수 없습니다.
extra-shortcut-missing = 열쇠가 나오지 않았습니다. 다른 앱에서 해당 바로가기를 사용하고 있을 수 있으므로 다른 앱을 사용해 보세요.
extra-shortcut-hold = { $keys }도 잡아서 다른 앱에서 입력을 가져오지 않도록 하세요.
extra-shortcut-occupied = 이미 “{ $command }”에 할당되었습니다.
extra-shortcut-press = 새로운 단축키를 누르세요.
extra-shortcut-wait = 열쇠를 기다리는 중
extra-shortcuts-wayland = Wayland는 앱이 백그라운드에서 키를 감시하도록 허용하지 않습니다. 데스크탑의 미디어 바로가기를 사용하여 Aeri를 제어하세요.
extra-shortcuts-blocked = 시스템에서 Aeri가 바로가기를 설정할 수 없습니다.
extra-unavailable-here = 여기서는 이용할 수 없습니다
extra-shortcut-app-conflict = 다른 앱에서 이 앱을 사용 중일 수 있습니다.
extra-reset = 다시 놓기
extra-shortcut-clear = 지우기
extra-shortcuts-on = 시스템 전체 단축키 사용
extra-shortcuts-focused = 이 창이 앞에 있을 때만
extra-shortcuts-focused-desc = 다른 앱이 앞에 있으면 그 앱이 이 키를 받습니다. 창 표시/숨기기는 그대로 동작합니다.
themes-installed = 설치됨
themes-remove = 제거
themes-update-available = 업데이트 가능
themes-import = 테마 파일 가져오기
themes-community = 커뮤니티 테마
themes-popular = 인기
themes-new = 신규
themes-show-more = 더 보기
themes-all-installed = 이 테마들을 이미 모두 보유하고 있습니다.
themes-browse = 모든 테마 둘러보기
themes-downloads =
    { $count ->
        [one] 다운로드 1회
       *[other] 다운로드 { $count }회
    }
themes-by-and-downloads = { $name } 제작 · { $downloads }
themes-by-and-age = { $name } 제작 · { $age }
themes-age-today = 오늘
themes-age-yesterday = 어제
themes-age-days =
    { $count ->
        [one] { $count }일 전
       *[other] { $count }일 전
    }
themes-age-weeks =
    { $count ->
        [one] { $count }주 전
       *[other] { $count }주 전
    }
themes-age-months =
    { $count ->
        [one] { $count }개월 전
       *[other] { $count }개월 전
    }
themes-age-years =
    { $count ->
        [one] { $count }년 전
       *[other] { $count }년 전
    }
themes-link-install = 이 테마 설치
themes-applied = 테마 { $name }을(를) 적용했습니다
themes-installed-toast = { $name }을(를) 설치했습니다
themes-updated = { $name }이(가) 최신 상태입니다
themes-updated-several =
    { $count ->
        [one] 테마 { $count }개가 최신 상태입니다
       *[other] 테마 { $count }개가 최신 상태입니다
    }
themes-update-failed = { $name }을(를) 업데이트하지 못했습니다. { $reason }
themes-update-failed-several =
    { $count ->
        [one] 테마 { $count }개를 업데이트하지 못했습니다. { $reason }
       *[other] 테마 { $count }개를 업데이트하지 못했습니다. { $reason }
    }
themes-removed = { $name }을(를) 제거했습니다
themes-remove-failed = { $name }을(를) 제거하지 못했습니다
themes-already-included = { $name }은(는) 이미 포함되어 있습니다
themes-failed-unreachable = 테마 사이트에 연결하지 못했습니다. 연결을 확인한 뒤 다시 시도하세요.
themes-failed-no-site = 사이트에서 테마를 설치하는 기능은 아직 없습니다.
themes-failed-not-found = 그 테마를 찾지 못했습니다. 삭제되었을 수 있습니다.
themes-failed-newer = 이 테마에는 더 새로운 버전의 Aeri가 필요합니다.
themes-failed-invalid = 올바른 테마 파일이 아닙니다.
themes-failed-save = 테마를 저장하지 못했습니다.
