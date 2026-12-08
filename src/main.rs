use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use plist::Value;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod generate;
mod i18n;

use generate::{android_res, icons, ios_dir, splash};
use i18n::t;

/// Identity manifest. One file, read by `verify`, written by `init`.
#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    app: AppSection,
    ios: IosSection,
    android: AndroidSection,
    #[serde(default)]
    assets: AssetsSection,
    #[serde(default)]
    i18n: I18nSection,
}

#[derive(Debug, Serialize, Deserialize)]
struct I18nSection {
    /// Locale used when the device asks for something we do not ship.
    #[serde(default = "default_locale")]
    default: String,
    #[serde(default)]
    locales: Vec<String>,
    /// Localized display name per locale; falls back to [app].name.
    #[serde(default)]
    names: HashMap<String, String>,
}

impl Default for I18nSection {
    fn default() -> Self {
        Self {
            default: default_locale(),
            locales: vec![],
            names: HashMap::new(),
        }
    }
}

fn default_locale() -> String {
    "en".into()
}

#[derive(Debug, Serialize, Deserialize)]
struct AssetsSection {
    /// PNG with transparency used for icon and splash.
    #[serde(default)]
    mark: Option<String>,
    /// Brand background, `#RRGGBB`.
    #[serde(default = "default_background")]
    background: String,
}

impl Default for AssetsSection {
    fn default() -> Self {
        Self {
            mark: None,
            background: default_background(),
        }
    }
}

fn default_background() -> String {
    "#F7F1E4".into()
}

impl Manifest {
    /// Used by generators when the manifest is not there yet.
    fn fallback() -> Self {
        Self {
            app: AppSection {
                name: String::new(),
                slug: String::new(),
                version: "0.0.0".into(),
                build: 0,
            },
            ios: IosSection {
                bundle_id: String::new(),
                display_name: String::new(),
            },
            android: AndroidSection {
                application_id: String::new(),
                namespace: String::new(),
                display_name: String::new(),
            },
            assets: AssetsSection::default(),
            i18n: I18nSection::default(),
        }
    }
}

fn load_manifest(path: &Path) -> Result<Manifest> {
    let file = path.join("sinete-app.toml");
    let raw = fs::read_to_string(&file)
        .with_context(|| t("verify.missing").replace("{0}", &file.display().to_string()))?;
    toml::from_str(&raw).context(t("verify.invalid"))
}

#[derive(Debug, Serialize, Deserialize)]
struct AppSection {
    name: String,
    slug: String,
    version: String,
    build: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct IosSection {
    bundle_id: String,
    display_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct AndroidSection {
    application_id: String,
    namespace: String,
    display_name: String,
}

/// Everything read from the native projects, with the file it came from.
#[derive(Debug, Default)]
struct Detected {
    ios_project: Option<PathBuf>,
    ios_info: Option<PathBuf>,
    ios_bundle_id: Option<String>,
    ios_version: Option<String>,
    ios_build: Option<String>,
    ios_display_name: Option<String>,
    gradle: Option<PathBuf>,
    android_app_id: Option<String>,
    android_namespace: Option<String>,
    android_version: Option<String>,
    android_build: Option<String>,
    strings: Option<PathBuf>,
    android_label: Option<String>,
    ota: Option<PathBuf>,
    ota_version: Option<String>,
    ota_native: Option<String>,
    pubspec: Option<PathBuf>,
    pubspec_version: Option<String>,
    pubspec_build: Option<String>,
    pubspec_name: Option<String>,
    release: Option<PathBuf>,
    release_name: Option<String>,
    release_ios_id: Option<String>,
    release_android_id: Option<String>,
}

/// The parts of the distribution CLI's release.toml that carry identity.
#[derive(Debug, Default, Deserialize)]
struct ReleaseToml {
    #[serde(default)]
    app: ReleaseApp,
    #[serde(default)]
    android: ReleaseAndroid,
    #[serde(default)]
    ios: ReleaseIos,
}

#[derive(Debug, Default, Deserialize)]
struct ReleaseApp {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ReleaseAndroid {
    #[serde(default)]
    package_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ReleaseIos {
    #[serde(default)]
    bundle_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct Check {
    surface: String,
    manifest: String,
    project: String,
    ok: bool,
    source: String,
}

#[derive(Parser)]
#[command(
    name = "sinete",
    version,
    about = "Stamps app identity across native projects and verifies every surface agrees"
)]
struct Cli {
    /// Output language: en or pt-BR (defaults to the system locale)
    #[arg(long, global = true, value_name = "en|pt-BR")]
    lang: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read the native projects and write sinete-app.toml from what they say today
    Init {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Overwrite an existing sinete-app.toml
        #[arg(long)]
        force: bool,
    },
    /// Generate AppIcon / adaptive icon from the mark in the manifest
    Icons {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// PNG with transparency; overrides [assets] mark
        #[arg(long)]
        mark: Option<PathBuf>,
        /// Brand background, #RRGGBB; overrides [assets] background
        #[arg(long)]
        background: Option<String>,
    },
    /// Generate the launch screen assets (iOS catalog, Android 12 theme)
    Splash {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        mark: Option<PathBuf>,
        #[arg(long)]
        background: Option<String>,
    },
    /// Write one version everywhere: iOS, Android, OTA client and the manifest
    Version {
        /// Semver, e.g. 1.2.0
        version: String,
        /// Build number; defaults to the current + 1
        #[arg(long)]
        build: Option<u64>,
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Show the changes without writing
        #[arg(long)]
        dry_run: bool,
    },
    /// Align bundle id / application id with the manifest (dry-run by default)
    Identity {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Write the changes; without it only the plan is printed
        #[arg(long)]
        apply: bool,
    },
    /// Scaffold per-locale name catalogs on iOS and Android
    I18n {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Compare sinete-app.toml against every surface; exits 1 on divergence
    Verify {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Machine-readable output
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("sinete: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    i18n::init(cli.lang.as_deref());
    match cli.command {
        Command::Init { path, force } => init(&path, force),
        Command::Icons {
            path,
            mark,
            background,
        } => {
            icons(&path, mark, background)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Splash {
            path,
            mark,
            background,
        } => {
            splash(&path, mark, background)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Version {
            version: next,
            build,
            path,
            dry_run,
        } => version(&path, &next, build, dry_run),
        Command::Identity { path, apply } => identity(&path, apply),
        Command::I18n { path } => i18n(&path),
        Command::Verify { path, json } => verify(&path, json),
    }
}

fn init(path: &Path, force: bool) -> Result<ExitCode> {
    let detected = detect(path)?;
    let manifest_path = path.join("sinete-app.toml");
    if manifest_path.exists() && !force {
        bail!(
            "{}",
            t("init.exists").replace("{0}", &manifest_path.display().to_string())
        );
    }

    let slug = detected
        .pubspec_name
        .clone()
        .or_else(|| {
            path.canonicalize().ok().and_then(|absolute| {
                absolute
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
            })
        })
        .unwrap_or_else(|| "app".into())
        .to_lowercase()
        .replace(['_', ' '], "-");

    let manifest = Manifest {
        app: AppSection {
            name: detected
                .ios_display_name
                .clone()
                .or_else(|| detected.android_label.clone())
                .unwrap_or_else(|| slug.clone()),
            slug,
            version: detected
                .pubspec_version
                .clone()
                .or_else(|| detected.ios_version.clone())
                .or_else(|| detected.android_version.clone())
                .context(t("init.no_version"))?,
            build: detected
                .pubspec_build
                .clone()
                .or_else(|| detected.ios_build.clone())
                .or_else(|| detected.android_build.clone())
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(1),
        },
        ios: IosSection {
            bundle_id: detected
                .ios_bundle_id
                .clone()
                .context(t("init.no_bundle"))?,
            display_name: detected.ios_display_name.clone().unwrap_or_default(),
        },
        android: AndroidSection {
            application_id: detected
                .android_app_id
                .clone()
                .context(t("init.no_app_id"))?,
            namespace: detected.android_namespace.clone().unwrap_or_default(),
            display_name: detected.android_label.clone().unwrap_or_default(),
        },
        assets: AssetsSection::default(),
        i18n: I18nSection {
            default: "en".into(),
            locales: vec!["en".into(), "pt-BR".into()],
            names: HashMap::new(),
        },
    };

    let text = toml::to_string_pretty(&manifest)?;
    fs::write(
        &manifest_path,
        format!("# Identidade do app. Edite aqui; `sinete verify` confere as superfícies.\n{text}"),
    )
    .with_context(|| t("gen.write_failed").replace("{0}", &manifest_path.display().to_string()))?;

    println!(
        "{}",
        t("init.written").replace("{0}", &manifest_path.display().to_string())
    );
    println!();
    report_conflicts(&detected);
    Ok(ExitCode::SUCCESS)
}

enum PlanItem {
    Write {
        path: PathBuf,
        content: String,
        label: String,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
        old_ns: String,
        new_ns: String,
    },
}

fn identity(path: &Path, apply: bool) -> Result<ExitCode> {
    let manifest = load_manifest(path)?;
    let detected = detect(path)?;

    // Drift: a project whose configurations already disagree is not safe to
    // bulk-replace; the operator normalizes it first.
    let mut ios_base: Option<String> = None;
    if let Some(pbx) = &detected.ios_project {
        let ids = distinct_values(pbx, r"PRODUCT_BUNDLE_IDENTIFIER = ([^;]+);")?;
        if let Some(base) = ids.iter().min_by_key(|id| id.len()) {
            // A test target usually carries `<app id>.RunnerTests`; that is a
            // derived id, not drift. Anything else is.
            let derived = |id: &String| id == base || id.starts_with(&format!("{base}."));
            if !ids.iter().all(derived) {
                bail!(
                    "{}",
                    t("identity.drift_ios").replace("{0}", &ids.join(", "))
                );
            }
            ios_base = Some(base.clone());
        }
    }

    let mut plan: Vec<PlanItem> = Vec::new();

    if let (Some(pbx), Some(base)) = (&detected.ios_project, ios_base.as_ref())
        && base != &manifest.ios.bundle_id
    {
        let text = fs::read_to_string(pbx)?;
        let regex = Regex::new(r"PRODUCT_BUNDLE_IDENTIFIER = ([^;]+);")?;
        // Keep derived suffixes (`<id>.RunnerTests`) pointing at the new base.
        let content = regex
            .replace_all(&text, |captures: &regex::Captures| {
                let current = &captures[1];
                let suffix = current.strip_prefix(base).unwrap_or("");
                format!(
                    "PRODUCT_BUNDLE_IDENTIFIER = {}{suffix};",
                    manifest.ios.bundle_id
                )
            })
            .to_string();
        plan.push(PlanItem::Write {
            path: pbx.clone(),
            content,
            label: format!("ios bundle id {base} → {}", manifest.ios.bundle_id),
        });
    }

    if let Some(gradle) = &detected.gradle {
        let old_id = detected.android_app_id.clone().unwrap_or_default();
        let old_ns = detected.android_namespace.clone().unwrap_or_default();
        let new_id = manifest.android.application_id.clone();
        let new_ns = manifest.android.namespace.clone();

        if old_id != new_id || old_ns != new_ns {
            let mut text = fs::read_to_string(gradle)?;
            for (pattern, value) in [
                (
                    r#"applicationId\s*=\s*"[^"]*""#,
                    format!(r#"applicationId = "{new_id}""#),
                ),
                (
                    r#"namespace\s*=\s*"[^"]*""#,
                    format!(r#"namespace = "{new_ns}""#),
                ),
            ] {
                text = Regex::new(pattern)?
                    .replace_all(&text, value.as_str())
                    .to_string();
            }
            plan.push(PlanItem::Write {
                path: gradle.clone(),
                content: text,
                label: format!("android {old_id} ({old_ns}) → {new_id} ({new_ns})"),
            });
        }

        if old_ns != new_ns {
            let root = package_root(path);
            let from = root.join(old_ns.replace('.', "/"));
            let to = root.join(new_ns.replace('.', "/"));
            if !from.exists() {
                bail!("{}", t("identity.drift_package").replace("{0}", &old_ns));
            }
            if to.exists() {
                bail!(
                    "{} já existe; resolva o conflito de pacote à mão",
                    to.display()
                );
            }
            plan.push(PlanItem::Move {
                from,
                to,
                old_ns: old_ns.clone(),
                new_ns: new_ns.clone(),
            });

            let manifest_path = path.join("android/app/src/main/AndroidManifest.xml");
            if manifest_path.exists() {
                let xml = fs::read_to_string(&manifest_path)?;
                if xml.contains(&format!("android:name=\"{old_ns}")) {
                    plan.push(PlanItem::Write {
                        path: manifest_path,
                        content: xml.replace(&old_ns, &new_ns),
                        label: "android:name".into(),
                    });
                }
            }
        }
    }

    if let Some(release) = &detected.release {
        let text = fs::read_to_string(release)?;
        let mut next = text.clone();
        if detected.release_ios_id.as_deref() != Some(manifest.ios.bundle_id.as_str()) {
            next = Regex::new(r#"bundle_id = "[^"]*""#)?
                .replace_all(
                    &next,
                    format!(r#"bundle_id = "{}""#, manifest.ios.bundle_id),
                )
                .to_string();
        }
        if detected.release_android_id.as_deref() != Some(manifest.android.application_id.as_str())
        {
            next = Regex::new(r#"package_name = "[^"]*""#)?
                .replace_all(
                    &next,
                    format!(r#"package_name = "{}""#, manifest.android.application_id),
                )
                .to_string();
        }
        if next != text {
            plan.push(PlanItem::Write {
                path: release.clone(),
                content: next,
                label: "release.toml ids".into(),
            });
        }
    }

    if plan.is_empty() {
        println!("{}", t("identity.nothing"));
        return Ok(ExitCode::SUCCESS);
    }

    if !apply {
        for item in &plan {
            match item {
                PlanItem::Write { path, label, .. } => {
                    println!("{} {}  {label}", t("dry"), path.display())
                }
                PlanItem::Move { from, to, .. } => {
                    println!("{} {} → {}", t("dry"), from.display(), to.display())
                }
            }
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut snapshots: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    let mut moves: Vec<(PathBuf, PathBuf, String, String)> = Vec::new();

    let outcome = (|| -> Result<()> {
        for item in &plan {
            match item {
                PlanItem::Write {
                    path,
                    content,
                    label,
                } => {
                    snapshots.push((path.clone(), fs::read(path).ok()));
                    fs::write(path, content)?;
                    println!("{} {}  {label}", t("write"), path.display());
                }
                PlanItem::Move {
                    from,
                    to,
                    old_ns,
                    new_ns,
                } => {
                    if let Some(parent) = to.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::rename(from, to)?;
                    moves.push((from.clone(), to.clone(), old_ns.clone(), new_ns.clone()));
                    rewrite_package(to, old_ns, new_ns)?;
                    println!("{} {} → {}", t("write"), from.display(), to.display());
                }
            }
        }
        Ok(())
    })();

    if let Err(error) = outcome {
        for (from, to, old_ns, new_ns) in moves.iter().rev() {
            if fs::rename(to, from).is_ok() {
                let _ = rewrite_package(from, new_ns, old_ns);
            }
        }
        for (path, original) in snapshots.iter().rev() {
            match original {
                Some(bytes) => {
                    let _ = fs::write(path, bytes);
                }
                None => {
                    let _ = fs::remove_file(path);
                }
            }
        }
        eprintln!("{}", t("identity.restored"));
        return Err(error);
    }

    println!("{}", t("identity.warn"));
    Ok(ExitCode::SUCCESS)
}

/// Flutter puts the Kotlin sources under `kotlin/`; NitroUI uses `java/`.
fn package_root(path: &Path) -> PathBuf {
    let base = path.join("android/app/src/main");
    let kotlin = base.join("kotlin");
    if kotlin.exists() {
        return kotlin;
    }
    base.join("java")
}

fn distinct_values(file: &Path, pattern: &str) -> Result<Vec<String>> {
    let text = fs::read_to_string(file)?;
    let regex = Regex::new(pattern)?;
    let mut values: Vec<String> = regex
        .captures_iter(&text)
        .filter_map(|captures| captures.get(1))
        .map(|value| value.as_str().to_string())
        .collect();
    values.sort();
    values.dedup();
    Ok(values)
}

fn rewrite_package(directory: &Path, old: &str, new: &str) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            rewrite_package(&path, old, new)?;
            continue;
        }
        let extension = path.extension().and_then(|value| value.to_str());
        if extension != Some("kt") && extension != Some("java") && extension != Some("xml") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        if text.contains(old) {
            fs::write(&path, text.replace(old, new))?;
        }
    }
    Ok(())
}

fn i18n(path: &Path) -> Result<ExitCode> {
    let manifest = load_manifest(path)?;
    let locales = if manifest.i18n.locales.is_empty() {
        vec![manifest.i18n.default.clone()]
    } else {
        manifest.i18n.locales.clone()
    };
    let name_for = |locale: &str| {
        manifest
            .i18n
            .names
            .get(locale)
            .cloned()
            .unwrap_or_else(|| manifest.app.name.clone())
    };

    let app_dir = ios_dir(path)?;
    let res = android_res(path)?;

    for locale in &locales {
        let name = name_for(locale);

        // iOS: InfoPlist.strings localizes the display name; Localizable.strings
        // carries UI keys and is created empty for later translation.
        let lproj = app_dir.join(format!("{locale}.lproj"));
        fs::create_dir_all(&lproj)?;
        let info = lproj.join("InfoPlist.strings");
        fs::write(
            &info,
            format!("/* Nome exibido */\n\"CFBundleDisplayName\" = \"{name}\";\n"),
        )?;
        println!("ios  {}", info.display());

        let localizable = lproj.join("Localizable.strings");
        if !localizable.exists() {
            fs::write(
                &localizable,
                "/* Chaves de UI deste app. `sinete verify` confere paridade entre locales. */\n",
            )?;
            println!("ios  {}", localizable.display());
        }

        // Android: values/ is the default locale; others get values-<tag>.
        let qualifier = android_qualifier(locale, &manifest.i18n.default);
        let directory = res.join(qualifier);
        fs::create_dir_all(&directory)?;
        let strings = directory.join("strings.xml");
        ensure_string(&strings, "app_name", &name)?;
        println!("and  {}", strings.display());
    }

    // The base surfaces (Info.plist, values/strings.xml) hold the default
    // locale's name; locale catalogs override it at runtime.
    let default_name = name_for(&manifest.i18n.default);
    let info = ios_dir(path)?.join("Info.plist");
    if info.exists()
        && let Ok(mut root) = plist::Value::from_file(&info)
        && let Some(dictionary) = root.as_dictionary_mut()
    {
        dictionary.insert(
            "CFBundleDisplayName".into(),
            plist::Value::String(default_name.clone()),
        );
        root.to_file_xml(&info)?;
        println!("ios  CFBundleDisplayName em {}", info.display());
    }
    let manifest_path = path.join("sinete-app.toml");
    let raw = fs::read_to_string(&manifest_path)?;
    let display = Regex::new(r#"display_name = "[^"]*""#)?;
    let updated = display
        .replace_all(&raw, format!("display_name = \"{default_name}\""))
        .to_string();
    if updated != raw {
        fs::write(&manifest_path, updated)?;
        println!("write {}", manifest_path.display());
    }

    if manifest.i18n.names.len() < locales.len() {
        println!();
        println!("{}", t("i18n.hint").replace("{0}", &manifest.app.name));
    }
    Ok(ExitCode::SUCCESS)
}

/// `pt-BR` → `values-pt-rBR`; the default locale uses plain `values`.
fn android_qualifier(locale: &str, default: &str) -> String {
    if locale == default {
        return "values".into();
    }
    let mut parts = locale.splitn(2, '-');
    let language = parts.next().unwrap_or(locale).to_lowercase();
    match parts.next() {
        Some(region) if !region.is_empty() => {
            format!("values-{language}-r{}", region.to_uppercase())
        }
        _ => format!("values-{language}"),
    }
}

fn ensure_string(path: &Path, key: &str, value: &str) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let mut text = if path.exists() {
        fs::read_to_string(path)?
    } else {
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n</resources>\n".to_string()
    };
    let entry = format!("    <string name=\"{key}\">{value}</string>");
    let existing = Regex::new(&format!(r#"\s*<string name="{key}">[^<]*</string>"#))?;
    text = if existing.is_match(&text) {
        existing
            .replace(&text, format!("\n{entry}").as_str())
            .to_string()
    } else {
        text.replacen("</resources>", &format!("{entry}\n</resources>"), 1)
    };
    fs::write(path, text)?;
    Ok(())
}

type LocaleKeyCounts = Vec<(String, usize)>;

fn locale_keys(path: &Path, manifest: &Manifest) -> Result<(LocaleKeyCounts, LocaleKeyCounts)> {
    let app_dir = ios_dir(path)?;
    let res = android_res(path)?;
    let mut ios = Vec::new();
    let mut android = Vec::new();
    for locale in &manifest.i18n.locales {
        let localizable = app_dir.join(format!("{locale}.lproj/Localizable.strings"));
        ios.push((
            locale.clone(),
            count_keys(&localizable, r#""([^"]+)"\s*="#)?,
        ));
        let strings = res
            .join(android_qualifier(locale, &manifest.i18n.default))
            .join("strings.xml");
        android.push((
            locale.clone(),
            count_keys(&strings, r#"<string name="([^"]+)""#)?,
        ));
    }
    Ok((ios, android))
}

fn count_keys(path: &Path, pattern: &str) -> Result<usize> {
    if !path.exists() {
        return Ok(0);
    }
    let text = fs::read_to_string(path)?;
    let regex = Regex::new(pattern)?;
    Ok(regex.captures_iter(&text).count())
}

fn parity_check(surface: &str, counts: &[(String, usize)], source: &Option<PathBuf>) -> Check {
    let summary = counts
        .iter()
        .map(|(locale, count)| format!("{locale}={count}"))
        .collect::<Vec<_>>()
        .join(" ");
    let first = counts.first().map(|(_, count)| *count).unwrap_or(0);
    let ok = counts.iter().all(|(_, count)| *count == first);
    Check {
        surface: surface.into(),
        manifest: t("parity.equal").into(),
        project: summary,
        ok,
        source: source
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(ausente)".into()),
    }
}

fn version(path: &Path, next: &str, build: Option<u64>, dry_run: bool) -> Result<ExitCode> {
    let semver = Regex::new(r"^\d+\.\d+\.\d+$")?;
    if !semver.is_match(next) {
        bail!("{}", t("version.semver").replace("{0}", next));
    }

    let mut manifest = load_manifest(path)?;
    let old_version = manifest.app.version.clone();
    let old_build = manifest.app.build;
    let new_build = build.unwrap_or(old_build + 1);
    if new_build <= old_build {
        eprintln!(
            "{}",
            t("version.build_warn")
                .replace("{0}", &new_build.to_string())
                .replace("{1}", &old_build.to_string())
        );
    }

    let detected = detect(path)?;
    let mut touched = 0;

    if let Some(pbx) = &detected.ios_project {
        touched += replace_in(
            pbx,
            &[
                (
                    r"MARKETING_VERSION = [^;]+;".into(),
                    format!("MARKETING_VERSION = {next};"),
                ),
                (
                    r"CURRENT_PROJECT_VERSION = [^;]+;".into(),
                    format!("CURRENT_PROJECT_VERSION = {new_build};"),
                ),
            ],
            dry_run,
        )?;
    }
    if let Some(gradle) = &detected.gradle {
        touched += replace_in(
            gradle,
            &[
                (
                    r#"versionName = "[^"]*""#.into(),
                    format!(r#"versionName = "{next}""#),
                ),
                (
                    r"versionCode = \d+".into(),
                    format!("versionCode = {new_build}"),
                ),
            ],
            dry_run,
        )?;
    }
    if detected.pubspec.is_some() {
        let pubspec = detected.pubspec.clone().unwrap();
        touched += replace_in(
            &pubspec,
            &[(
                r"(?m)^version:\s*\S+".into(),
                format!("version: {next}+{new_build}"),
            )],
            dry_run,
        )?;
    }
    if let Some(ota) = &detected.ota {
        touched += replace_in(
            ota,
            &[
                (r"version: '[^']*'".into(), format!("version: '{next}'")),
                (r"native: \d+".into(), format!("native: {new_build}")),
            ],
            dry_run,
        )?;
    }

    let manifest_path = path.join("sinete-app.toml");
    let raw = fs::read_to_string(&manifest_path)?;
    let updated = raw
        .replacen(
            &format!("version = \"{old_version}\""),
            &format!("version = \"{next}\""),
            1,
        )
        .replacen(
            &format!("build = {old_build}"),
            &format!("build = {new_build}"),
            1,
        );
    if updated != raw {
        if !dry_run {
            fs::write(&manifest_path, &updated)?;
        }
        println!(
            "{}",
            t("version.summary")
                .replace(
                    "{0}",
                    &format!(
                        "{} {}",
                        if dry_run { t("dry") } else { t("write") },
                        manifest_path.display()
                    )
                )
                .replace("{1}", &old_version)
                .replace("{2}", next)
                .replace("{3}", &old_build.to_string())
                .replace("{4}", &new_build.to_string())
        );
        touched += 1;
    }

    manifest.app.version = next.into();
    manifest.app.build = new_build;

    if touched == 0 {
        println!(
            "{}",
            t("version.nothing")
                .replace("{0}", next)
                .replace("{1}", &new_build.to_string())
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// Replaces every match of each pattern and prints what changed per file.
fn replace_in(file: &Path, pairs: &[(String, String)], dry_run: bool) -> Result<usize> {
    let original = fs::read_to_string(file)?;
    let mut text = original.clone();
    for (pattern, value) in pairs {
        let regex = Regex::new(pattern)?;
        text = regex.replace_all(&text, value.as_str()).to_string();
    }
    if text == original {
        return Ok(0);
    }
    if !dry_run {
        fs::write(file, &text)?;
    }
    println!(
        "{} {}",
        if dry_run { t("dry") } else { t("write") },
        file.display()
    );
    Ok(1)
}

fn verify(path: &Path, json: bool) -> Result<ExitCode> {
    let manifest =
        load_manifest(path).context(t("verify.missing").replace("{0}", "sinete-app.toml"))?;
    let detected = detect(path)?;

    let mut checks = vec![
        check(
            "ios  bundle id",
            &manifest.ios.bundle_id,
            &detected.ios_bundle_id,
            &detected.ios_project,
        ),
        check(
            t("s.ios_name"),
            &manifest.ios.display_name,
            &detected.ios_display_name,
            &detected.ios_info,
        ),
    ];

    // Flutter derives the native versions from pubspec, so the gradle values are
    // placeholders; only the pubspec pair is worth comparing.
    if detected.pubspec.is_some() {
        checks.push(check(
            "flutter versão",
            &manifest.app.version,
            &detected.pubspec_version,
            &detected.pubspec,
        ));
        checks.push(check(
            "flutter build",
            &manifest.app.build.to_string(),
            &detected.pubspec_build,
            &detected.pubspec,
        ));
    } else {
        checks.push(check(
            t("s.ios_version"),
            &manifest.app.version,
            &detected.ios_version,
            &detected.ios_project,
        ));
        checks.push(check(
            "ios  build",
            &manifest.app.build.to_string(),
            &detected.ios_build,
            &detected.ios_project,
        ));
    }

    checks.push(check(
        "and  app id",
        &manifest.android.application_id,
        &detected.android_app_id,
        &detected.gradle,
    ));
    checks.push(check(
        "and  namespace",
        &manifest.android.namespace,
        &detected.android_namespace,
        &detected.gradle,
    ));
    checks.push(check(
        t("s.and_name"),
        &manifest.android.display_name,
        &detected.android_label,
        &detected.strings,
    ));

    if detected.pubspec.is_none() {
        checks.push(check(
            t("s.and_version"),
            &manifest.app.version,
            &detected.android_version,
            &detected.gradle,
        ));
        checks.push(check(
            "and  build",
            &manifest.app.build.to_string(),
            &detected.android_build,
            &detected.gradle,
        ));
    }

    if detected.ota.is_some() {
        checks.push(check(
            t("s.ota_version"),
            &manifest.app.version,
            &detected.ota_version,
            &detected.ota,
        ));
        checks.push(check(
            "ota  native",
            &manifest.app.build.to_string(),
            &detected.ota_native,
            &detected.ota,
        ));
    }

    if !manifest.i18n.locales.is_empty()
        && let Ok((ios, android)) = locale_keys(path, &manifest)
    {
        let ios_source = ios_dir(path)
            .ok()
            .map(|dir| dir.join("Localizable.strings"));
        let android_source = android_res(path).ok().map(|res| res.join("strings.xml"));
        checks.push(parity_check(t("s.i18n_ios"), &ios, &ios_source));
        checks.push(parity_check(t("s.i18n_and"), &android, &android_source));
    }

    if detected.release.is_some() {
        checks.push(check(
            t("s.rel_name"),
            &manifest.app.name,
            &detected.release_name,
            &detected.release,
        ));
        checks.push(check(
            "rel  ios id",
            &manifest.ios.bundle_id,
            &detected.release_ios_id,
            &detected.release,
        ));
        checks.push(check(
            "rel  and id",
            &manifest.android.application_id,
            &detected.release_android_id,
            &detected.release,
        ));
    }

    let failures = checks.iter().filter(|check| !check.ok).count();

    if json {
        println!("{}", serde_json::to_string_pretty(&checks)?);
    } else {
        let surface_width = checks
            .iter()
            .map(|check| check.surface.len())
            .max()
            .unwrap_or(0)
            + 2;
        let manifest_width = checks
            .iter()
            .map(|check| check.manifest.len())
            .max()
            .unwrap_or(0)
            .max(10)
            + 2;
        let project_width = checks
            .iter()
            .map(|check| check.project.len())
            .max()
            .unwrap_or(0)
            .max(8)
            + 2;
        println!(
            "{:<surface_width$} {:<manifest_width$} {:<project_width$} {:<6} {}",
            t("th.surface"),
            t("th.manifest"),
            t("th.project"),
            t("th.state"),
            t("th.source")
        );
        for check in &checks {
            println!(
                "{:<surface_width$} {:<manifest_width$} {:<project_width$} {:<6} {}",
                check.surface,
                check.manifest,
                check.project,
                if check.ok { "ok" } else { t("state.differs") },
                check.source
            );
        }
        println!();
        if failures == 0 {
            println!(
                "{}",
                t("verify.green")
                    .replace("{0}", &checks.len().to_string())
                    .replace("{1}", &checks.len().to_string())
            );
        } else {
            println!(
                "{}",
                t("verify.red")
                    .replace("{0}", &failures.to_string())
                    .replace("{1}", &checks.len().to_string())
            );
        }
    }

    if failures > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn check(
    surface: &str,
    expected: &str,
    actual: &Option<String>,
    source: &Option<PathBuf>,
) -> Check {
    let actual_text = actual.clone().unwrap_or_else(|| "(ausente)".into());
    Check {
        surface: surface.into(),
        manifest: expected.into(),
        ok: actual.as_deref() == Some(expected),
        project: actual_text,
        source: source
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(missing)".into()),
    }
}

fn report_conflicts(detected: &Detected) {
    let version_pairs = [
        ("ios", detected.ios_version.clone()),
        ("android", detected.android_version.clone()),
    ];
    let values: Vec<_> = version_pairs
        .iter()
        .filter(|(_, value)| value.is_some())
        .map(|(platform, value)| format!("{platform} {}", value.clone().unwrap()))
        .collect();
    if values.len() > 1 {
        println!(
            "{}",
            t("init.conflict_version").replace("{0}", &values.join(", "))
        );
    }
    if detected
        .ios_display_name
        .as_deref()
        .map(|name| !name.contains(' '))
        .unwrap_or(false)
    {
        println!(
            "{}",
            t("init.scaffold_name").replace(
                "{0}",
                &detected.ios_display_name.clone().unwrap_or_default()
            )
        );
    }
}

fn detect(path: &Path) -> Result<Detected> {
    let mut detected = Detected::default();

    // iOS
    let ios_dir = path.join("ios");
    if let Some(project) = find_with_extension(&ios_dir, "xcodeproj")? {
        let pbx = project.join("project.pbxproj");
        if pbx.exists() {
            let text = fs::read_to_string(&pbx)?;
            detected.ios_bundle_id = first_setting(&text, "PRODUCT_BUNDLE_IDENTIFIER");
            detected.ios_version = first_setting(&text, "MARKETING_VERSION");
            detected.ios_build = first_setting(&text, "CURRENT_PROJECT_VERSION");
            detected.ios_project = Some(pbx);
        }
    }
    if let Some(info) = find_named(&ios_dir, "Info.plist")? {
        detected.ios_display_name = plist_string(&info, "CFBundleDisplayName");
        detected.ios_info = Some(info);
    }

    // Android
    let gradle = path.join("android/app/build.gradle.kts");
    if gradle.exists() {
        let text = fs::read_to_string(&gradle)?;
        detected.android_app_id = capture(&text, r#"applicationId\s*=\s*"([^"]+)""#);
        detected.android_namespace = capture(&text, r#"namespace\s*=\s*"([^"]+)""#);
        detected.android_version = capture(&text, r#"versionName\s*=\s*"([^"]+)""#);
        detected.android_build = capture(&text, r#"versionCode\s*=\s*(\d+)"#);
        detected.gradle = Some(gradle);
    }
    let strings = path.join("android/app/src/main/res/values/strings.xml");
    if strings.exists() {
        let text = fs::read_to_string(&strings)?;
        detected.android_label = capture(&text, r#"<string name="app_name">([^<]+)</string>"#);
        detected.strings = Some(strings);
    }

    let pubspec = path.join("pubspec.yaml");
    if pubspec.exists() {
        let text = fs::read_to_string(&pubspec)?;
        detected.pubspec_name = capture(&text, r"(?m)^name:\s*(\S+)");
        // Dart packages often omit the `+build`; a missing build is not a
        // reason to ignore the package entirely.
        if let Some(version) = capture(&text, r"(?m)^version:\s*(\d+\.\d+\.\d+)") {
            detected.pubspec_version = Some(version);
            detected.pubspec_build = capture(&text, r"(?m)^version:\s*\d+\.\d+\.\d+\+(\d+)");
            detected.pubspec = Some(pubspec);
        }
    }

    // Flutter puts the label inline in the manifest instead of values/strings.
    if detected.android_label.is_none() {
        let manifest_path = path.join("android/app/src/main/AndroidManifest.xml");
        if manifest_path.exists() {
            let xml = fs::read_to_string(&manifest_path)?;
            if let Some(label) = capture(&xml, r#"android:label="([^"]+)""#)
                && !label.starts_with("@string/")
            {
                detected.android_label = Some(label);
                detected.strings = Some(manifest_path);
            }
        }
    }

    let release_path = path.join("release.toml");
    if release_path.exists()
        && let Ok(text) = fs::read_to_string(&release_path)
        && let Ok(release) = toml::from_str::<ReleaseToml>(&text)
    {
        detected.release_name = release.app.name;
        detected.release_android_id = release.android.package_name;
        detected.release_ios_id = release.ios.bundle_id;
        detected.release = Some(release_path);
    }

    let ota = path.join("src/ota.ts");
    if ota.exists() {
        let text = fs::read_to_string(&ota)?;
        // `native:` and the quoted `version:` only exist in OTA_CONFIG, so a
        // plain search is safe here — matching the first `{` would stop early
        // at Platform.select({...}).
        detected.ota_version = capture(&text, r"version:\s*'([^']+)'");
        detected.ota_native = capture(&text, r"native:\s*(\d+)");
        detected.ota = Some(ota);
    }

    if detected.ios_project.is_none() && detected.gradle.is_none() {
        let key = if detected.pubspec.is_some() {
            "init.no_native"
        } else {
            "init.no_project"
        };
        bail!("{}", t(key).replace("{0}", &path.display().to_string()));
    }
    Ok(detected)
}

fn find_with_extension(directory: &Path, extension: &str) -> Result<Option<PathBuf>> {
    if !directory.exists() {
        return Ok(None);
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) == Some(extension) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn find_named(directory: &Path, name: &str) -> Result<Option<PathBuf>> {
    if !directory.exists() {
        return Ok(None);
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let candidate = entry.path().join(name);
        if candidate.exists() {
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

fn capture(text: &str, pattern: &str) -> Option<String> {
    let regex = Regex::new(pattern).ok()?;
    regex
        .captures(text)
        .and_then(|captures| captures.get(1))
        .map(|value| value.as_str().trim().to_string())
}

fn first_setting(text: &str, key: &str) -> Option<String> {
    capture(text, &format!(r"{key} = ([^;]+);"))
}

fn plist_string(path: &Path, key: &str) -> Option<String> {
    let value = Value::from_file(path).ok()?;
    value
        .as_dictionary()?
        .get(key)?
        .as_string()
        .map(|text| text.to_string())
}
