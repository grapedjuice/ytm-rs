# Aeri para Android — fork personal (actualización manual)

Este directorio es un fork de [Aeri / ytm-rs](https://github.com/grapedjuice/ytm-rs)
sobre la rama Android de [jekooo2814/ytm-rs](https://github.com/jekooo2814/ytm-rs)
(`android-native-preview`, PR #1172), con estos cambios propios:

- **Aviso de actualización en el teléfono**: al arrancar (y cada 6 h) Aeri consulta
  los releases de GitHub de `grapedjuice/ytm-rs` y, si hay una versión más nueva que
  la base de este fork (`YTM_VERSION`), muestra el diálogo «Update available» con
  las notas y un enlace al release. En Android **no descarga ni instala nada**: la
  actualización es manual desde la computadora (`scripts/update-apk.sh`).
- Versión Android propia: `0.5.0-android.1` (`versionCode 500`), paquete
  `app.aerimusic.android`.
- `scripts/build-apk.sh`: compila el APK ARM64 (y con `--install` lo instala con
  `adb install -r`).
- `scripts/update-apk.sh`: busca el último release estable de upstream, hace merge
  en esta rama, recompila y (con `--install`) instala.

## Requisitos del teléfono

Android 8.0+ (API 26), ARM64 (arm64-v8a), OpenGL ES 3.0. Firma con clave de
desarrollo: el keystore es `android/debug.jks` (clave `debug`, contraseña
`android`; la crea `package.sh` si falta). **Conservar ese archivo** para que las
actualizaciones se instalen encima sin borrar datos (`adb install -r`).

## Compilar e instalar

```sh
scripts/build-apk.sh            # -> dist/Aeri-android-<versión>.apk
scripts/build-apk.sh --install  # compila y hace adb install -r (móvil con depuración USB)
```

Entorno usado: Rust con el target `aarch64-linux-android`, Android SDK en
`~/Android/Sdk` (platform 35, build-tools 35.0.0), NDK `27.0.12077973`, JDK 21 en
`~/.local/opt/jdk21`, `LIBCLANG_PATH=/usr/lib`.

## Actualizar desde la PC

Cuando Aeri muestre «Update available» (o cuando quieras):

```sh
scripts/update-apk.sh            # fetch upstream, merge del release nuevo, build
scripts/update-apk.sh --install  # además lo instala en el móvil conectado
```

El script hace `git fetch upstream --tags`, comprueba el último tag `vX.Y.Z`,
fusiona ese tag en la rama actual y llama a `build-apk.sh`. Si hay conflictos de
merge se detiene y no compila: resolverlos a mano y volver a ejecutar.

La versión base que se hornea en el APK (`YTM_VERSION`) se lee de `Cargo.toml`
(raíz). El comprobador de actualizaciones compara esa versión con el último
release estable de `grapedjuice/ytm-rs` en GitHub (límite de la API sin token:
60 consultas/hora por IP; `YTM_GITHUB_TOKEN` lo sube a 5.000/h).

## Notas

- El servidor de música, la API de YouTube Music y el inicio de sesión siguen
  siendo los de Aeri (cliente no oficial; sin anuncios). Si YouTube cambia algo,
  hace falta actualizar el fork (merge + rebuild).
- La app no se autodescarga en Android; el aviso solo enlaza a las notas/release.
- Base: commit `9f31d94` de `android-native-preview` (v0.5.0, 21-dic-2026).
