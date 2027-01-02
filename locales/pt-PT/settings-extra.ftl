### Options and descriptions used in Settings.

extra-renderer-desc = Usa { $api } (wgpu) no lugar de OpenGL. Usa cerca de três vezes mais memória. Experimente se houver problemas na imagem com OpenGL. Se { $api } não iniciar, o aplicação volta para OpenGL.
extra-channel-release-desc = Versões estáveis estão prontas para uso diário. Compilações noturnas são experimentais e podem falhar.
extra-theme-accessible-name = Tema: { $name }
extra-built-in = Integrado
extra-theme-author = por { $name }
extra-theme-source = De { $source }
extra-system-shortcuts = Atalhos globais
extra-system-shortcuts-desc = Funcionam com outra aplicação em primeiro plano ou com a janela minimizada ou no tabuleiro.
extra-shortcut-failed = Não foi possível guardar o atalho
extra-shortcut-missing = Nenhuma tecla detectada. Outro aplicação talvez use esse atalho. Tente outro.
extra-shortcut-hold = Segure também { $keys } para não interferir na digitação em outros aplicações.
extra-shortcut-occupied = Já atribuído a «{ $command }».
extra-shortcut-press = Pressione o novo atalho.
extra-shortcut-wait = A aguardar uma tecla
extra-shortcuts-wayland = Wayland impede detectar teclas em segundo plano. Use os atalhos de multimédia do sistema para controlar o Aeri.
extra-shortcuts-blocked = O sistema não permitiu configurar os atalhos do Aeri.
extra-unavailable-here = Não disponível aqui
extra-shortcut-app-conflict = Outro aplicação pode estar a usar
extra-reset = Redefinir
extra-shortcut-clear = Limpar
extra-shortcuts-on = Usar atalhos em todo o sistema
extra-shortcuts-focused = Só enquanto esta janela estiver à frente
extra-shortcuts-focused-desc = Quando outra aplicação estiver à frente, recebe estas teclas. Mostrar ou ocultar a janela continua a funcionar.
themes-installed = Instalado
themes-remove = Remover
themes-update-available = Atualização disponível
themes-import = Importar ficheiro de tema
themes-community = Temas da comunidade
themes-popular = Populares
themes-new = Novos
themes-show-more = Mostrar mais
themes-all-installed = Já tem todos estes temas.
themes-browse = Ver todos os temas
themes-downloads = { $count ->
    [one] 1 transferência
   *[other] { $count } transferências
    }
themes-by-and-downloads = por { $name } · { $downloads }
themes-by-and-age = por { $name } · { $age }
themes-age-today = hoje
themes-age-yesterday = ontem
themes-age-days =
    { $count ->
        [one] há { $count } dia
       *[other] há { $count } dias
    }
themes-age-weeks =
    { $count ->
        [one] há { $count } semana
       *[other] há { $count } semanas
    }
themes-age-months =
    { $count ->
        [one] há { $count } mês
       *[other] há { $count } meses
    }
themes-age-years =
    { $count ->
        [one] há { $count } ano
       *[other] há { $count } anos
    }
themes-link-install = Instalar este tema
themes-applied = Tema { $name } aplicado
themes-installed-toast = { $name } instalado
themes-updated = { $name } está atualizado
themes-updated-several =
    { $count ->
        [one] { $count } tema está atualizado
       *[other] { $count } temas estão atualizados
    }
themes-update-failed = Não foi possível atualizar { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Não foi possível atualizar { $count } tema. { $reason }
       *[other] Não foi possível atualizar { $count } temas. { $reason }
    }
themes-removed = { $name } removido
themes-remove-failed = Não foi possível remover { $name }
themes-already-included = { $name } já está incluído
themes-failed-unreachable = Não foi possível contactar o sítio de temas. Verifique a ligação e tente novamente.
themes-failed-no-site = Ainda não é possível instalar temas a partir do sítio.
themes-failed-not-found = Esse tema não foi encontrado. Pode ter sido removido.
themes-failed-newer = Este tema precisa de uma versão mais recente do Aeri.
themes-failed-invalid = Esse não é um ficheiro de tema válido.
themes-failed-save = Não foi possível guardar o tema.
