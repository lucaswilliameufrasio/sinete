# sinete

Carimba e confere a identidade do app — nome, bundle id, application id, versão e build — em todas
as superfícies de um projeto nativo. Um manifesto (`sinete-app.toml`), um `verify` que compara tudo e sai
com código ≠ 0 quando diverge.

O nome: sinete é o anel que carimba o selo. A ideia é a mesma — a identidade é uma só e precisa
aparecer igual no Info.plist, no `build.gradle` e no `AndroidManifest`.

## Por que existe

O mesmo dado mora em quatro lugares e ninguém confere:

- iOS: `PRODUCT_BUNDLE_IDENTIFIER`, `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION` no `.pbxproj`,
  mais `CFBundleDisplayName` no `Info.plist`.
- Android: `namespace`, `applicationId`, `versionName`, `versionCode` no `build.gradle.kts`, mais
  `app_name` em `res/values/strings.xml`.

No primeiro app de teste, o `verify` já achou uma: o iOS dizia `1.0.0` e o Android `1.0`.

## Uso

```sh
sinete init .          # lê os projetos nativos e escreve sinete-app.toml
sinete verify .        # compara; exit 1 se alguma superfície divergir
sinete verify . --json # saída para CI
sinete version 1.2.0   # escreve iOS, Android, OTA e o manifesto de uma vez
sinete i18n .          # catálogos por locale (en padrão, pt-BR) + nome localizado
sinete identity .      # plano de bundle id/application id (dry-run)
sinete identity . --apply   # aplica, move o pacote (java/ ou kotlin/) e avisa sobre assinatura
sinete icons .         # AppIcon (iOS) + mipmap/adaptive (Android) a partir do mark
sinete splash .        # launch screen iOS + tema de splash Android 12
```

Os geradores leem `[assets]` do manifesto:

```toml
[assets]
mark = "caminho/para/mark.png"   # PNG com transparência
background = "#F7F1E4"
```

```
superfície       manifesto  projeto  estado  fonte
ios  bundle id   com.example.roletadebar com.example.roletadebar ok  ./ios/NitroUI.xcodeproj/project.pbxproj
and  versão      1.0.0      1.0      DIFERE  ./android/app/build.gradle.kts
```

## Idioma da ferramenta

As mensagens saem em **inglês por padrão** e em **pt-BR** quando o ambiente pede
(`LANG`/`LC_ALL`) ou quando você força:

```sh
sinete verify --lang pt-BR .
LANG=pt_BR.UTF-8 sinete verify .
```

O catálogo (`src/i18n.rs`) guarda as duas colunas na mesma linha da tabela, então tradução faltando é
erro de compilação — não existe texto sem par. Quem quiser outro idioma adiciona uma coluna de
mensagens; os **locales dos apps** já são livres (`pt-BR`, `es-AR`, `fr`…), com paridade de chaves no
`verify`.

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

## Escopo

`sinete` é **só para apps mobile**. O que ele confere é a identidade que existe em projeto nativo:
`Info.plist`/`.pbxproj` no iOS e `build.gradle`/`AndroidManifest`/`res/` no Android.

Fora de escopo, por decisão de produto:

- CLIs, serviços e bibliotecas (Rust, Go, Node): não têm app nativo; versão × tag × artefato é
  assunto de release (`cargo-dist` e o CLI de distribuição), não de identidade de app.
- Backends e sites: idem.
- Publicação em loja, assinatura e provisioning: o `sinete` avisa quando um id muda, mas não assina.

## Stacks suportadas

- **NitroUI** (este repositório é o teste): `app.json`, `ios/*.xcodeproj`, `android/app/build.gradle.kts`,
  `src/ota.ts`.
- **Flutter**: `pubspec.yaml` como fonte da versão (`x.y.z+build`), `ios/Runner`, `android/app/build.gradle*`
  (com `versionName`/`versionCode` derivados do pubspec), label no `AndroidManifest.xml`.

`verify` compara 13 superfícies no NitroUI (com OTA) e 9 no Flutter, sem julgar os placeholders do
Gradle que o Flutter gera (`flutter.versionName`).

## Estado

`init`/`verify` são read-only; `icons` e `splash` escrevem **só** assets gerados e as chaves de
launch/tema. Nenhum comando renomeia bundle id ainda.

Feito: manifesto + verify (13 superfícies: iOS, Android, OTA e paridade de i18n), ícones, splash,
`version`, `i18n` e `identity` (dry-run por padrão, `--apply` com snapshot e rollback, recusa em
drift), com as duas plataformas buildando. Release do binário via `cargo-dist` + `prepare-release`.

Próximo, em ordem de risco — detalhado em [`docs/roadmap.md`](docs/roadmap.md):

1. `sinete i18n` — catálogos `en` (padrão) e `pt-BR`, com paridade de chaves.
3. `sinete identity --dry-run` → `--apply` — nome e bundle id, com diff e recusa em drift.
4. Adapter Flutter (`pubspec.yaml` + `ios/Runner` + `android/app`).

## Release

- `dist-workspace.toml`: `cargo-dist` 0.32.0, mesmos targets do `tailmux` (macOS/Linux arm64+x86_64 e
  Windows x64), installers shell/powershell, `~/.local/bin`.
- `.github/workflows/prepare-release.yml`: `workflow_dispatch` com `version`, valida semver, gera
  `CHANGELOG.md` com `git-cliff`, sobe versão no `Cargo.toml`, regenera o lock e abre PR.
- `.github/workflows/release.yml`: gerado pelo `cargo-dist`, dispara na tag `v*`, monta artefatos e
  publica o GitHub Release.

> Push por SSH (`git@github.com:…`) aceita `.github/workflows/*` normalmente. Via HTTPS com o token
> OAuth do `gh`, o GitHub exige o escopo `workflow` (`gh auth refresh -h github.com -s workflow`).

## Instalar

```sh
cargo install --path .
```
