//! Tool messages in English (default) and Brazilian Portuguese.
//!
//! The language comes from `--lang`, then `LC_ALL`/`LANG`, then English. Each
//! row carries both translations, so the catalog cannot drift: a missing
//! translation is a compile error, not a runtime gap.

use std::sync::OnceLock;

static LANG: OnceLock<Lang> = OnceLock::new();

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    En,
    PtBr,
}

pub fn init(flag: Option<&str>) {
    let non_empty = |value: Option<String>| value.filter(|text| !text.is_empty());
    let candidate = flag
        .map(str::to_string)
        .or_else(|| non_empty(std::env::var("LC_ALL").ok()))
        .or_else(|| non_empty(std::env::var("LANG").ok()))
        .unwrap_or_default()
        .to_lowercase();
    let lang = if candidate.starts_with("pt") {
        Lang::PtBr
    } else {
        Lang::En
    };
    let _ = LANG.set(lang);
}

fn lang() -> Lang {
    *LANG.get().unwrap_or(&Lang::En)
}

/// Returns the message for `key` in the active language.
/// Placeholders use `{0}`, `{1}`; callers replace them.
pub fn t(key: &str) -> &str {
    let row = TABLE.iter().find(|row| row.0 == key);
    match (row, lang()) {
        (Some(row), Lang::PtBr) => row.2,
        (Some(row), Lang::En) => row.1,
        (None, _) => key,
    }
}

type Row = (&'static str, &'static str, &'static str);

const TABLE: &[Row] = &[
    // init
    (
        "init.written",
        "sinete-app.toml written to {0}",
        "sinete-app.toml escrito em {0}",
    ),
    (
        "init.exists",
        "{0} already exists; use --force to overwrite",
        "{0} já existe; use --force para sobrescrever",
    ),
    (
        "init.no_version",
        "no version found in the iOS or Android project",
        "nenhuma versão encontrada no projeto iOS nem no Android",
    ),
    (
        "init.no_bundle",
        "CFBundleIdentifier not found in the pbxproj",
        "CFBundleIdentifier não encontrado no pbxproj",
    ),
    (
        "init.no_app_id",
        "applicationId not found in build.gradle",
        "applicationId não encontrado no build.gradle",
    ),
    (
        "init.no_project",
        "no iOS or Android project in {0}; sinete reads NitroUI and Flutter apps",
        "nenhum projeto iOS nem Android em {0} — sinete lê apps NitroUI e Flutter",
    ),
    (
        "init.no_native",
        "{0} is a Flutter package without ios/ or android/; there is no native identity to verify",
        "{0} é um pacote Flutter sem ios/ nem android/; não há identidade nativa para conferir",
    ),
    (
        "init.conflict_version",
        "version: {0} — the manifest holds one; `verify` reports the difference.",
        "versão: {0} — o manifesto guarda uma só; `verify` acusa a diferença.",
    ),
    (
        "init.scaffold_name",
        "name: '{0}' looks like the scaffold name; edit `app.name` for the product name.",
        "nome: '{0}' parece o nome do scaffold; edite `app.name` para o nome do produto.",
    ),
    // verify
    (
        "verify.missing",
        "{0} not found; run `sinete init` first",
        "{0} não encontrado; rode `sinete init` primeiro",
    ),
    (
        "verify.invalid",
        "invalid sinete-app.toml",
        "sinete-app.toml inválido",
    ),
    ("th.surface", "surface", "superfície"),
    ("th.manifest", "manifest", "manifesto"),
    ("th.project", "project", "projeto"),
    ("th.state", "state", "estado"),
    ("th.source", "source", "fonte"),
    ("state.differs", "DIFFERS", "DIFERE"),
    (
        "verify.green",
        "{0}/{1} surfaces agree.",
        "{0}/{1} superfícies concordam.",
    ),
    (
        "verify.red",
        "{0} of {1} surfaces diverge.",
        "{0} de {1} superfícies divergem.",
    ),
    // version
    (
        "version.semver",
        "version must be MAJOR.MINOR.PATCH (e.g. 1.2.0), got {0}",
        "versão deve ser MAJOR.MINOR.PATCH (ex.: 1.2.0), recebi {0}",
    ),
    (
        "version.build_warn",
        "warning: build {0} is not greater than the current {1}",
        "aviso: build {0} não é maior que o atual {1}",
    ),
    (
        "version.summary",
        "{0} version {1} → {2}, build {3} → {4}",
        "{0} versão {1} → {2}, build {3} → {4}",
    ),
    (
        "version.nothing",
        "nothing to change: everything is already {0} (build {1}).",
        "nada a mudar: tudo já estava em {0} (build {1}).",
    ),
    ("write", "write", "grava"),
    ("dry", "dry  ", "seco "),
    // i18n
    (
        "i18n.hint",
        "translate the name in [i18n.names]; until then every locale uses \"{0}\".",
        "traduza o nome em [i18n.names] do sinete-app.toml; sem isso todos os locales usam \"{0}\".",
    ),
    ("parity.equal", "equal", "iguais"),
    (
        "identity.nothing",
        "nothing to change: ids already match the manifest.",
        "nada a mudar: os ids já batem com o manifesto.",
    ),
    (
        "identity.warn",
        "apply done. A bundle id change invalidates signing and provisioning: ship a new build.",
        "aplicado. Mudar o bundle id invalida assinatura e provisioning: publique um build novo.",
    ),
    (
        "identity.drift_ios",
        "iOS bundle id differs between build configurations ({0}); normalize it by hand first",
        "bundle id do iOS difere entre configurações ({0}); normalize à mão antes",
    ),
    (
        "identity.drift_package",
        "no package directory for {0}; the project drifted, fix it by hand first",
        "não achei o diretório do pacote {0}; o projeto divergiu, corrija à mão antes",
    ),
    (
        "identity.restored",
        "failed after writing; the previous files were restored",
        "falhou depois de gravar; os arquivos anteriores foram restaurados",
    ),
    // generators
    (
        "gen.color",
        "color must be #RRGGBB, got {0}",
        "cor deve ser #RRGGBB, recebi {0}",
    ),
    (
        "gen.no_ios",
        "{0} has no ios/ folder",
        "{0} não tem pasta ios/",
    ),
    (
        "gen.no_app_folder",
        "no app folder in {0}",
        "nenhuma pasta de app em {0}",
    ),
    (
        "gen.no_catalog",
        "{0} does not exist; create the asset catalog first",
        "{0} não existe; crie o asset catalog primeiro",
    ),
    ("gen.no_res", "{0} does not exist", "{0} não existe"),
    ("gen.no_manifest", "{0} not found", "{0} não encontrado"),
    (
        "gen.no_activity",
        "MainActivity not found in {0}",
        "MainActivity não encontrada em {0}",
    ),
    (
        "gen.no_theme",
        "NitroUITheme not found in res/values*/styles.xml",
        "tema NitroUITheme não encontrado em res/values*/styles.xml",
    ),
    (
        "gen.icon_added",
        "android:icon added in {0}",
        "android:icon adicionado em {0}",
    ),
    (
        "gen.splash_theme",
        "NitroUISplashTheme in {0}",
        "NitroUISplashTheme em {0}",
    ),
    (
        "gen.activity_theme",
        "activity theme in {0}",
        "tema da activity em {0}",
    ),
    (
        "gen.plist",
        "UILaunchScreen in {0}",
        "UILaunchScreen em {0}",
    ),
    (
        "gen.mark",
        "mark: inform --mark or [assets].mark in sinete-app.toml",
        "mark: informe --mark ou [assets].mark no sinete-app.toml",
    ),
    (
        "gen.write_failed",
        "could not write {0}",
        "não consegui escrever {0}",
    ),
    (
        "gen.mark_open",
        "could not open {0}",
        "não consegui abrir {0}",
    ),
    ("s.ios_name", "ios  name", "ios  nome"),
    ("s.ios_version", "ios  version", "ios  versão"),
    ("s.and_name", "and  name", "and  nome"),
    ("s.and_version", "and  version", "and  versão"),
    ("s.ota_version", "ota  version", "ota  versão"),
    ("s.rel_name", "rel  name", "rel  nome"),
    ("s.i18n_ios", "i18n keys ios", "i18n chaves ios"),
    ("s.i18n_and", "i18n keys and", "i18n chaves and"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_both_languages() {
        for (key, en, pt) in TABLE {
            assert!(!key.is_empty());
            assert!(!en.is_empty(), "missing en for {key}");
            assert!(!pt.is_empty(), "missing pt-BR for {key}");
        }
    }

    #[test]
    fn unknown_key_falls_back_to_itself() {
        assert_eq!(t("nope.nothing"), "nope.nothing");
    }
}
