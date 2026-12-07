# Roadmap e regras

Este documento junta o que falta no `sinete` e as convenções que já existem nos outros repositórios,
para a ferramenta não inventar um caminho paralelo. Referências citadas foram lidas no dia
2026-12-06.

## 1. Toolchain com mise

Cada repositório fixa as ferramentas que usa e ninguém depende de instalação global:

```toml
# mise.toml
[tools]
rust = "1.99.1"
```

- `mise install` no checkout; `mise exec -- <comando>` quando o binário não estiver ativo.
- Versão pinada é a **testada**, não "a última". Subir versão é uma mudança com evidência
  (`docs/stack-upgrade` style: antes/depois, build rodando).
- Node, bun, Java (17 para Android), Rust, Go, Ruby (fastlane) entram no `mise.toml` de cada projeto.
- CI nunca instala por fora: usa a mesma versão do `mise.toml` (action `jdx/mise-action` pinada por
  SHA, como as demais actions do repositório).

## 2. i18n: inglês padrão, pt-BR como segundo idioma

Regra do produto: **`en` é o idioma padrão**; `pt-BR` é tradução. O idioma do aparelho decide; se
não houver tradução, cai no padrão.

- Cadeia de resolução: locale do dispositivo → `pt-BR` (se `pt*`) → `en`.
- iOS: `en.lproj/InfoPlist.strings` e `en.lproj/Localizable.strings`; `pt-BR.lproj/` equivalente.
  Nome do app localizado em `CFBundleDisplayName` dentro do `InfoPlist.strings`.
- Android: `res/values/strings.xml` = inglês (padrão); `res/values-pt-rBR/strings.xml` = pt-BR.
- Web (SvelteKit/paraglide): `messages/en.json` + `messages/pt-br.json`. Confira o `baseLocale`
  configurado: projetos antigos podem ter `pt-br` como base; para os apps novos o padrão é `en`.
- Manifesto:
  ```toml
  [i18n]
  default = "en"
  locales = ["en", "pt-BR"]
  ```
- `sinete i18n` (a implementar): cria os arquivos por plataforma a partir do manifesto e **verifica
  paridade de chaves** entre locales — chave faltando é erro, chave sobrando é aviso.
- Regra de negócio: texto de UI nunca hardcoded fora do catálogo; nome do app é conteúdo localizado,
  não propriedade global.

## 3. Documentação

Cada repositório tem, no mínimo:

- `README.md`: o que é, para quem, como rodar, o que está validado e o que não está.
- `docs/`: contratos, decisões e runbooks. Passo a passo com comando copiável, saída esperada e o
  erro comum de cada passo.
- Regras de negócio e limites explícitos (o que a ferramenta **não** faz).

O padrão usado nos apps de teste deste projeto (README + docs + evidência com captura/medição) vale
para o `sinete`.

## 4. Release

Não criar um pipeline novo: já existe um CLI de distribuição (Go) que faz build e publicação de
Flutter, Expo, KMP e nativo, com `release.toml` por app e credenciais fora do repositório. `sinete` é
o dono da **identidade** (nome, ids, versão, icons, splash, i18n) e deve alimentar esse `release.toml`
em vez de competir com ele.

Para binário Rust (o caso do `sinete`), o padrão do repositório:

1. `prepare-release.yml` — `workflow_dispatch` com `version`, valida semver, gera changelog
   (`git-cliff`) e abre PR. É o único ponto que escreve versão.
2. `release.yml` — gerado por `cargo-dist`, dispara em tag `v*`, monta artefatos + hashes e publica
   o GitHub Release.
3. Actions pinadas por SHA; permissões mínimas por job; `concurrency` por ref.

Política de custo (vale para todos os repos): checks rodam **localmente** antes do push; no Actions
ficam só release/publish e o que depende de macOS/Windows. Nunca acompanhar CI em loop.

## 5. Escopo

`sinete` cobre **app mobile**: iOS e Android, nas stacks NitroUI e Flutter. CLI, serviço e biblioteca
ficam fora — neles não existe identidade nativa para conferir, e versão/tag pertence ao release
(`cargo-dist` e o CLI de distribuição). O binário do próprio `sinete` é Rust, mas isso é empacotamento da
ferramenta, não uma stack que ela suporte.

## 6. Regras de negócio

- Semver `MAJOR.MINOR.PATCH`; tag `v` + versão. Build number é inteiro crescente e separado.
- Uma única fonte de versão por app (`sinete-app.toml`); `sinete version` escreve nas plataformas,
  no `release.toml` do CLI de distribuição e no `APP_VERSION` do OTA.
- Changelog derivado de commits convencionais; nada de changelog escrito à mão em paralelo.
- Bundle id/application id mudam só com `--apply` explícito, com diff e recusa em drift.
- Nada de segredo em repositório; `release.toml` é livre de credenciais.
- Toda entrega diz o que foi validado, onde está a evidência e o que ficou fora.

## 7. Ordem de execução

1. `sinete icons`, `sinete splash`, `sinete version`, `sinete i18n` e `sinete identity` — feitos,
   com rollback em falha parcial e recusa quando o projeto já divergiu; geram iOS (AppIcon, colorset, imageset,
   `UILaunchScreen`) e Android (mipmap, adaptive icon, `NitroUISplashTheme`) a partir de um mark.
2. Leitura/escrita do `release.toml` do CLI de distribuição (version já escreve nas plataformas).
3. ~~Workflows de release~~ — feitos (`prepare-release` + `release` do cargo-dist).
