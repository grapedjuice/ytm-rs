### App interface.

window-update-ready = Atualização pronta

ui-off = Desativado
ui-none = Nenhum
ui-loud = Alto
ui-normal = Normal
ui-quiet = Baixo
ui-crossfeed-light = Leve
ui-crossfeed-medium = Médio
ui-crossfeed-strong = Forte
ui-mode-light = Claro
ui-mode-dark = Escuro
ui-system = Sistema
ui-theme = Tema
ui-from-file = De arquivo
ui-automatic = Automático
window-system-titlebar = Do sistema
window-app-titlebar = Do Aeri
window-minimize = Minimizar
window-maximize = Maximizar
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Configurações…
window-mac-window = Janela
window-mac-close = Fechar
window-restore = Restaurar
window-tray-hide = Ocultar Aeri
window-tray-show = Mostrar Aeri
window-quit = Sair
window-startup-error-title = O Aeri não conseguiu abrir
window-startup-error-log = Os detalhes foram gravados em { $path }.
window-update-available = Atualização disponível
window-release-available = Aeri { $version } está disponível
window-update-to = Reinicie para atualizar para Aeri { $version }
window-release-notes-github = Notas completas da versão no GitHub
window-current-version = A versão em uso.
window-loading-notes = Carregando notas da versão…
window-later = Mais tarde
window-updated = Atualizado para { $version }
window-what-changed = Veja o que mudou.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + { $count } outra alteração
   *[other] + { $count } outras alterações
}
window-dismiss = Dispensar
window-all-notes = Ver todas as notas
window-got-it = Entendi
window-installed-when-closed = A versão { $version } está pronta. Será instalada ao fechar o aplicativo.
window-notes-status = Você está na versão { $version }. { $step }
window-package-instructions = Baixe o novo pacote e instale com sudo pacman -U.
window-package-download = Baixe e abra o novo .deb para instalar.
window-package-rpm = Baixe o novo .rpm e instale-o sobre este, com sudo dnf install no Fedora ou sudo zypper install --oldpackage --allow-unsigned-rpm no openSUSE.
window-package-appimage = Baixe o novo AppImage e use-o no lugar deste.
window-package-flatpak = Esta cópia atualiza pelo Flatpak: rode flatpak update ou veja na sua loja de aplicativos.
window-keyboard-volume-up = Aumentar volume
window-keyboard-volume-down = Diminuir volume
widget-pin-playlist = Fixar playlist
widget-unpin-playlist = Desafixar playlist
widget-hide-from-sidebar = Ocultar da barra lateral
widget-show-in-sidebar = Mostrar na barra lateral
widget-pin-speed-dial = Fixar em Ouvir novamente
widget-unpin-speed-dial = Desafixar de Ouvir novamente
widget-not-interested = Não tenho interesse
widget-show-in-folder = Mostrar na pasta
widget-delete-download = Excluir da pasta de downloads
palette-pages = Páginas
palette-actions = Ações
palette-title = Paleta de comandos
palette-search = Buscar páginas, configurações, playlists e ações
palette-search-for = Buscar “{ $query }”
