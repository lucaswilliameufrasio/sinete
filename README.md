# sinete

Carimba e confere a identidade do app — nome, bundle id, application id, versão e build — em todas
as superfícies de um projeto nativo. Um manifesto (`app.toml`), um `verify` que compara tudo e sai
com código ≠ 0 quando diverge.

O nome: sinete é o anel que carimba o selo. A ideia é a mesma — a identidade é uma só e precisa
aparecer igual no Info.plist, no `build.gradle` e no `AndroidManifest`.

## Por que existe

O mesmo dado mora em quatro lugares e ninguém confere:

- iOS: `PRODUCT_BUNDLE_IDENTIFIER`, `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION` no `.pbxproj`,
  mais `CFBundleDisplayName` no `Info.plist`.
- Android: `namespace`, `applicationId`, `versionName`, `versionCode` no `build.gradle.kts`, mais
  `app_name` em `res/values/strings.xml`.

No `nitro-toys` o primeiro `verify` já achou uma: o iOS dizia `1.0.0` e o Android `1.0`.

## Uso

```sh
sinete init .          # lê os projetos nativos e escreve app.toml
sinete verify .        # compara; exit 1 se alguma superfície divergir
sinete verify . --json # saída para CI
```

```
superfície       manifesto  projeto  estado  fonte
ios  bundle id   com.example.roletadebar com.example.roletadebar ok  ./ios/NitroUI.xcodeproj/project.pbxproj
and  versão      1.0.0      1.0      DIFERE  ./android/app/build.gradle.kts
```

## Manifesto

```toml
[app]
name = "Roleta de Bar"
slug = "roleta"
version = "1.0.0"
build = 1

[ios]
bundle_id = "com.example.roletadebar"
display_name = "Roleta de Bar"

[android]
application_id = "com.example.roletadebar"
namespace = "com.example.roletadebar"
display_name = "Roleta de Bar"
```

O `init` escreve o que o projeto diz **hoje**, então o primeiro `verify` sai verde — e o relatório
de conflitos mostra onde as plataformas já discordam.

## Estado

Hoje `sinete` é **read-only**: `init` escreve só o `app.toml`, e `verify` nunca toca nos projetos.
Nada de `rename` mágico antes de existir diff, dry-run e verificação.

Próximo, em ordem de risco:

1. `sinete icons` e `sinete splash` — geram AppIcon/mipmap e a launch screen (iOS colorset+imageset,
   Android 12 tema+drawable) a partir de um mark só.
2. `sinete version 1.2.3 --build 42` — escreve nas duas plataformas e no `APP_VERSION` do OTA.
3. `sinete identity --dry-run` → `--apply` — nome e bundle id, com diff e recusa em drift.
4. Adapter Flutter (`pubspec.yaml` + `ios/Runner` + `android/app`).

## Instalar

```sh
cargo install --path .
```
