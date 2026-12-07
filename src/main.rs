use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use plist::Value;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod generate;

use generate::{icons, splash};

/// Identity manifest. One file, read by `verify`, written by `init`.
#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    app: AppSection,
    ios: IosSection,
    android: AndroidSection,
    #[serde(default)]
    assets: AssetsSection,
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
        Self { mark: None, background: default_background() }
    }
}

fn default_background() -> String {
    "#F7F1E4".into()
}

impl Manifest {
    /// Used by generators when the manifest is not there yet.
    fn fallback() -> Self {
        Self {
            app: AppSection { name: String::new(), slug: String::new(), version: "0.0.0".into(), build: 0 },
            ios: IosSection { bundle_id: String::new(), display_name: String::new() },
            android: AndroidSection { application_id: String::new(), namespace: String::new(), display_name: String::new() },
            assets: AssetsSection::default(),
        }
    }
}

fn load_manifest(path: &Path) -> Result<Manifest> {
    let file = path.join("sinete-app.toml");
    let raw = fs::read_to_string(&file)
        .with_context(|| format!("{} não encontrado", file.display()))?;
    toml::from_str(&raw).context("sinete-app.toml inválido")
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
    match cli.command {
        Command::Init { path, force } => init(&path, force),
        Command::Icons { path, mark, background } => {
            icons(&path, mark, background)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Splash { path, mark, background } => {
            splash(&path, mark, background)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Version { version: next, build, path, dry_run } => version(&path, &next, build, dry_run),
        Command::Verify { path, json } => verify(&path, json),
    }
}

fn init(path: &Path, force: bool) -> Result<ExitCode> {
    let detected = detect(path)?;
    let manifest_path = path.join("sinete-app.toml");
    if manifest_path.exists() && !force {
        bail!("{} já existe; use --force para sobrescrever", manifest_path.display());
    }

    let slug = path
        .canonicalize()
        .ok()
        .and_then(|absolute| absolute.file_name().map(|name| name.to_string_lossy().to_string()))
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
                .ios_version
                .clone()
                .or_else(|| detected.android_version.clone())
                .context("nenhuma versão encontrada no projeto iOS nem no Android")?,
            build: detected
                .ios_build
                .clone()
                .or_else(|| detected.android_build.clone())
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(1),
        },
        ios: IosSection {
            bundle_id: detected.ios_bundle_id.clone().context("CFBundleIdentifier não encontrado (pbxproj)")?,
            display_name: detected.ios_display_name.clone().unwrap_or_default(),
        },
        android: AndroidSection {
            application_id: detected
                .android_app_id
                .clone()
                .context("applicationId não encontrado no build.gradle")?,
            namespace: detected.android_namespace.clone().unwrap_or_default(),
            display_name: detected.android_label.clone().unwrap_or_default(),
        },
        assets: AssetsSection::default(),
    };

    let text = toml::to_string_pretty(&manifest)?;
    fs::write(&manifest_path, format!("# Identidade do app. Edite aqui; `sinete verify` confere as superfícies.\n{text}"))
        .with_context(|| format!("não consegui escrever {}", manifest_path.display()))?;

    println!("sinete-app.toml escrito em {}", manifest_path.display());
    println!();
    report_conflicts(&detected);
    Ok(ExitCode::SUCCESS)
}

fn version(path: &Path, next: &str, build: Option<u64>, dry_run: bool) -> Result<ExitCode> {
    let semver = Regex::new(r"^\d+\.\d+\.\d+$")?;
    if !semver.is_match(next) {
        bail!("versão deve ser MAJOR.MINOR.PATCH (ex.: 1.2.0), recebi {next}");
    }

    let mut manifest = load_manifest(path)?;
    let old_version = manifest.app.version.clone();
    let old_build = manifest.app.build;
    let new_build = build.unwrap_or(old_build + 1);
    if new_build <= old_build {
        eprintln!("aviso: build {new_build} não é maior que o atual {old_build}");
    }

    let detected = detect(path)?;
    let mut touched = 0;

    if let Some(pbx) = &detected.ios_project {
        touched += replace_in(
            pbx,
            &[
                (r"MARKETING_VERSION = [^;]+;".into(), format!("MARKETING_VERSION = {next};")),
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
                (r#"versionName = "[^"]*""#.into(), format!(r#"versionName = "{next}""#)),
                (r"versionCode = \d+".into(), format!("versionCode = {new_build}")),
            ],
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
        .replacen(&format!("version = \"{old_version}\""), &format!("version = \"{next}\""), 1)
        .replacen(&format!("build = {old_build}"), &format!("build = {new_build}"), 1);
    if updated != raw {
        if !dry_run {
            fs::write(&manifest_path, &updated)?;
        }
        println!(
            "{} {}  versão {old_version} → {next}, build {old_build} → {new_build}",
            if dry_run { "dry  " } else { "write" },
            manifest_path.display()
        );
        touched += 1;
    }

    manifest.app.version = next.into();
    manifest.app.build = new_build;

    if touched == 0 {
        println!("nada a mudar: tudo já estava em {next} (build {new_build}).");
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
    println!("{} {}", if dry_run { "dry  " } else { "write" }, file.display());
    Ok(1)
}

fn verify(path: &Path, json: bool) -> Result<ExitCode> {
    let manifest = load_manifest(path).context("rode `sinete init` primeiro")?;
    let detected = detect(path)?;

    let checks = vec![
        check(
            "ios  bundle id",
            &manifest.ios.bundle_id,
            &detected.ios_bundle_id,
            &detected.ios_project,
        ),
        check(
            "ios  nome",
            &manifest.ios.display_name,
            &detected.ios_display_name,
            &detected.ios_info,
        ),
        check(
            "ios  versão",
            &manifest.app.version,
            &detected.ios_version,
            &detected.ios_project,
        ),
        check(
            "ios  build",
            &manifest.app.build.to_string(),
            &detected.ios_build,
            &detected.ios_project,
        ),
        check(
            "and  app id",
            &manifest.android.application_id,
            &detected.android_app_id,
            &detected.gradle,
        ),
        check(
            "and  namespace",
            &manifest.android.namespace,
            &detected.android_namespace,
            &detected.gradle,
        ),
        check(
            "and  nome",
            &manifest.android.display_name,
            &detected.android_label,
            &detected.strings,
        ),
        check(
            "and  versão",
            &manifest.app.version,
            &detected.android_version,
            &detected.gradle,
        ),
        check(
            "and  build",
            &manifest.app.build.to_string(),
            &detected.android_build,
            &detected.gradle,
        ),
    ];

    let mut checks = checks;
    if detected.ota.is_some() {
        checks.push(check(
            "ota  versão",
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

    let failures = checks.iter().filter(|check| !check.ok).count();

    if json {
        println!("{}", serde_json::to_string_pretty(&checks)?);
    } else {
        let surface_width = checks.iter().map(|check| check.surface.len()).max().unwrap_or(0) + 2;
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
            "superfície", "manifesto", "projeto", "estado", "fonte"
        );
        for check in &checks {
            println!(
                "{:<surface_width$} {:<manifest_width$} {:<project_width$} {:<6} {}",
                check.surface,
                check.manifest,
                check.project,
                if check.ok { "ok" } else { "DIFERE" },
                check.source
            );
        }
        println!();
        if failures == 0 {
            println!("{}/{} superfícies concordam.", checks.len(), checks.len());
        } else {
            println!("{failures} de {} superfícies divergem.", checks.len());
        }
    }

    if failures > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn check(surface: &str, expected: &str, actual: &Option<String>, source: &Option<PathBuf>) -> Check {
    let actual_text = actual.clone().unwrap_or_else(|| "(ausente)".into());
    Check {
        surface: surface.into(),
        manifest: expected.into(),
        ok: actual.as_deref() == Some(expected),
        project: actual_text,
        source: source
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(não encontrado)".into()),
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
        println!("versão: {} — o manifesto guarda uma só; `verify` acusa a diferença.", values.join(", "));
    }
    if detected
        .ios_display_name
        .as_deref()
        .map(|name| !name.contains(' '))
        .unwrap_or(false)
    {
        println!(
            "nome: '{}' parece o nome do scaffold; edite `app.name` para o nome do produto.",
            detected.ios_display_name.clone().unwrap_or_default()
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
        bail!(
            "nenhum projeto iOS nem Android em {} — sinete ainda fala NitroUI (ios/*.xcodeproj + android/app/build.gradle.kts)",
            path.display()
        );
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
