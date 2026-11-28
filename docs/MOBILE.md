# ytm-rs no celular

Este repositório é o **ytm-rs de PC** ([grapedjuice/ytm-rs](https://github.com/grapedjuice/ytm-rs), Rust + egui)
compilado para Android. A camada Android vem do port de [A7lI/ytm-rs-android](https://github.com/A7lI/ytm-rs-android).
A interface, o player, as letras, os temas e a conta são o mesmo código da versão de PC. Não é uma versão web.

## Conta Google

O login é igual ao do PC: o app abre a tela normal do Google (`accounts.google.com`, sessão do YouTube Music)
numa WebView do Android e guarda os cookies da sessão de forma criptografada no aparelho, com o Android Keystore.
Depois de logar, a conta continua conectada quando o app é fechado ou o celular é reiniciado.

Biblioteca, playlists, curtidas e histórico vêm da própria conta do YouTube Music. Por isso aparecem iguais no PC e no celular.
Configurações locais, como tema e equalizador, ficam em cada aparelho.

## Instalar (testadores)

1. Abra o link da release (`Releases` → a versão mais recente) e baixe o arquivo `.apk`.
2. No Android, toque no arquivo e permita "instalar apps desconhecidos" para o navegador ou o gerenciador de arquivos.
3. As atualizações instalam por cima e mantêm o login, porque toda versão é assinada com a mesma chave.

Requisitos: Android 8 ou mais novo, celular ARM64 (quase todos) ou emulador x86_64.

## Gerar uma versão (mantenedor)

- Todo push no `main` gera o APK como *artifact* do workflow **Android APK**.
- Para publicar uma release com link de download:

  ```sh
  git tag android-v0.4.0-1 && git push origin android-v0.4.0-1
  ```

  Ou rode o workflow manualmente em *Actions → Android APK → Run workflow* com **publish** marcado.
- Assinatura: os secrets `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASS` e `ANDROID_KEY_ALIAS`.
  Guarde o keystore fora do Git: sem ele não é possível publicar atualizações.
- ID do app: `com.ytmrs.music` (`YTM_APP_ID` no workflow).

## Atualizar a partir do PC (upstream)

```sh
git remote add upstream https://github.com/grapedjuice/ytm-rs.git
git fetch upstream
git merge upstream/main
```

O que é específico do Android fica atrás de `cfg(target_os = "android")`, em `src/android/` e em `android/`.
Isso mantém os merges pequenos.

## iOS: plano

O mesmo caminho do Android serve para o iOS: o código Rust compilado para `aarch64-apple-ios` e uma camada nativa pequena.

| Parte | Android (feito) | iOS (a fazer) |
| --- | --- | --- |
| Janela e desenho | eframe + winit NativeActivity, glow | eframe + winit UIKit, wgpu (Metal) |
| Login Google | WebView + CookieManager | WKWebView + WKHTTPCookieStore |
| Guardar a sessão | Android Keystore | Keychain (`keyring` apple-native) |
| Áudio em segundo plano | PlaybackService (foreground service) | AVAudioSession + `UIBackgroundModes=audio` |
| Controles na tela de bloqueio | MediaSession | MPNowPlayingInfoCenter + MPRemoteCommandCenter |
| Build | GitHub Actions, Ubuntu | GitHub Actions, macOS + Xcode |

Distribuição para testadores no iPhone:

- **TestFlight:** precisa do Apple Developer Program (US$ 99/ano), com até 10.000 testadores por link.
- **Sideload:** AltStore ou SideStore, sem conta paga. O app expira a cada 7 dias.
