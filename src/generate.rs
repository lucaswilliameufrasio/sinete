use anyhow::{Context, Result, bail};
use image::{Rgba, RgbaImage};
use plist::Value;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n::t;
use crate::{Manifest, load_manifest};

const ICON_1024: u32 = 1024;
const LEGACY_LAUNCHER: &[(&str, u32)] = &[
    ("mipmap-mdpi", 48),
    ("mipmap-hdpi", 72),
    ("mipmap-xhdpi", 96),
    ("mipmap-xxhdpi", 144),
    ("mipmap-xxxhdpi", 192),
];

pub fn icons(path: &Path, mark: Option<PathBuf>, background: Option<String>) -> Result<()> {
    let (mark, bg) = resolve_assets(path, mark, background)?;

    let catalog = ios_catalog(path)?;
    let appicon = catalog.join("AppIcon.appiconset");
    fs::create_dir_all(&appicon)?;
    let mut icon = square(ICON_1024, bg);
    stamp(&mut icon, &mark, 0.72);
    icon.save(appicon.join("icon-1024.png"))?;
    fs::write(
        appicon.join("Contents.json"),
        r#"{
  "images": [
    { "filename": "icon-1024.png", "idiom": "universal", "platform": "ios", "size": "1024x1024" }
  ],
  "info": { "author": "xcode", "version": 1 }
}
"#,
    )?;
    println!("ios  {}", appicon.join("icon-1024.png").display());

    let res = android_res(path)?;
    for (density, size) in LEGACY_LAUNCHER {
        let directory = res.join(density);
        fs::create_dir_all(&directory)?;
        let mut launcher = square(*size, bg);
        stamp(&mut launcher, &mark, 0.7);
        launcher.save(directory.join("ic_launcher.png"))?;
        println!("and  {}", directory.join("ic_launcher.png").display());
    }

    let adaptive = res.join("mipmap-anydpi-v26/ic_launcher.xml");
    fs::create_dir_all(adaptive.parent().unwrap())?;
    fs::write(
        &adaptive,
        r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/ic_launcher_background" />
  <foreground android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
"#,
    )?;
    println!("and  {}", adaptive.display());

    let foreground_dir = res.join("drawable-xxxhdpi");
    fs::create_dir_all(&foreground_dir)?;
    let mut foreground = RgbaImage::from_pixel(432, 432, Rgba([0, 0, 0, 0]));
    stamp(&mut foreground, &mark, 0.62);
    foreground.save(foreground_dir.join("ic_launcher_foreground.png"))?;
    println!(
        "and  {}",
        foreground_dir.join("ic_launcher_foreground.png").display()
    );

    ensure_color(&res, "ic_launcher_background", &hex(bg))?;
    let manifest_path = android_manifest(path)?;
    let manifest = fs::read_to_string(&manifest_path)?;
    if !manifest.contains("android:icon=") {
        let updated = manifest.replacen(
            "<application ",
            "<application android:icon=\"@mipmap/ic_launcher\" ",
            1,
        );
        fs::write(&manifest_path, updated)?;
        println!(
            "and  {}",
            t("gen.icon_added").replace("{0}", &manifest_path.display().to_string())
        );
    }

    Ok(())
}

pub fn splash(path: &Path, mark: Option<PathBuf>, background: Option<String>) -> Result<()> {
    let (mark, bg) = resolve_assets(path, mark, background)?;

    // iOS: color + image in the asset catalog, referenced by UILaunchScreen.
    let catalog = ios_catalog(path)?;
    let colorset = catalog.join("Canvas.colorset");
    fs::create_dir_all(&colorset)?;
    fs::write(
        colorset.join("Contents.json"),
        format!(
            r#"{{
  "colors": [
    {{
      "color": {{
        "color-space": "srgb",
        "components": {{ "alpha": "1.000", "red": "0x{r:02X}", "green": "0x{g:02X}", "blue": "0x{b:02X}" }}
      }},
      "idiom": "universal"
    }}
  ],
  "info": {{ "author": "xcode", "version": 1 }}
}}
"#,
            r = bg[0],
            g = bg[1],
            b = bg[2]
        ),
    )?;
    println!("ios  {}", colorset.join("Contents.json").display());

    let imageset = catalog.join("LaunchLogo.imageset");
    fs::create_dir_all(&imageset)?;
    for (scale, size) in [("1x", 160u32), ("2x", 320), ("3x", 480)] {
        let mut image = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
        stamp(&mut image, &mark, 1.0);
        let name = format!("launch-logo@{scale}.png");
        image.save(imageset.join(&name))?;
        println!("ios  {}", imageset.join(&name).display());
    }
    fs::write(
        imageset.join("Contents.json"),
        r#"{
  "images": [
    { "filename": "launch-logo@1x.png", "idiom": "universal", "scale": "1x" },
    { "filename": "launch-logo@2x.png", "idiom": "universal", "scale": "2x" },
    { "filename": "launch-logo@3x.png", "idiom": "universal", "scale": "3x" }
  ],
  "info": { "author": "xcode", "version": 1 }
}
"#,
    )?;

    let info = ios_info(path)?;
    let mut root = Value::from_file(&info).context("Info.plist inválido")?;
    if let Some(dictionary) = root.as_dictionary_mut() {
        let mut launch = plist::Dictionary::new();
        launch.insert("UIColorName".into(), Value::String("Canvas".into()));
        launch.insert("UIImageName".into(), Value::String("LaunchLogo".into()));
        dictionary.insert("UILaunchScreen".into(), Value::Dictionary(launch));
    }
    root.to_file_xml(&info)?;
    println!(
        "ios  {}",
        t("gen.plist").replace("{0}", &info.display().to_string())
    );

    // Android: a 288dp mark and the two windowSplashScreen attributes.
    let res = android_res(path)?;
    let drawable = res.join("drawable-xxxhdpi");
    fs::create_dir_all(&drawable)?;
    let mut splash_mark = RgbaImage::from_pixel(1152, 1152, Rgba([0, 0, 0, 0]));
    stamp(&mut splash_mark, &mark, 0.72);
    splash_mark.save(drawable.join("splash_mark.png"))?;
    println!("and  {}", drawable.join("splash_mark.png").display());

    ensure_color(&res, "splash_background", &hex(bg))?;
    ensure_splash_theme(&res, &android_manifest(path)?)?;
    Ok(())
}

fn resolve_assets(
    path: &Path,
    mark: Option<PathBuf>,
    background: Option<String>,
) -> Result<(RgbaImage, Rgba<u8>)> {
    let manifest = load_manifest(path).unwrap_or_else(|_| Manifest::fallback());
    let mark_path = mark
        .or_else(|| manifest.assets.mark.clone().map(PathBuf::from))
        .context(t("gen.mark"))?;
    let image = image::open(&mark_path)
        .with_context(|| t("gen.mark_open").replace("{0}", &mark_path.display().to_string()))?
        .to_rgba8();
    let colour = hex_color(background.unwrap_or(manifest.assets.background))?;
    Ok((image, colour))
}

fn hex_color(value: String) -> Result<Rgba<u8>> {
    let text = value.trim().trim_start_matches('#');
    if text.len() != 6 {
        bail!("{}", t("gen.color").replace("{0}", &value));
    }
    let channel = |index: usize| {
        u8::from_str_radix(&text[index..index + 2], 16)
            .with_context(|| format!("cor inválida: {value}"))
    };
    Ok(Rgba([channel(0)?, channel(2)?, channel(4)?, 255]))
}

fn hex(colour: Rgba<u8>) -> String {
    format!("#{:02X}{:02X}{:02X}", colour[0], colour[1], colour[2])
}

fn square(size: u32, background: Rgba<u8>) -> RgbaImage {
    RgbaImage::from_pixel(size, size, background)
}

/// Draws the mark centred, filling `fraction` of the canvas.
fn stamp(canvas: &mut RgbaImage, mark: &RgbaImage, fraction: f32) {
    let size = (canvas.width() as f32 * fraction) as u32;
    let scaled = image::imageops::resize(mark, size, size, image::imageops::FilterType::Lanczos3);
    let x = ((canvas.width() - size) / 2) as i64;
    let y = ((canvas.height() - size) / 2) as i64;
    image::imageops::overlay(canvas, &scaled, x, y);
}

pub(crate) fn ios_dir(path: &Path) -> Result<PathBuf> {
    let ios = path.join("ios");
    if !ios.exists() {
        bail!(
            "{}",
            t("gen.no_ios").replace("{0}", &path.display().to_string())
        );
    }
    let mut fallback = None;
    for entry in fs::read_dir(&ios)? {
        let entry = entry?;
        let candidate = entry.path();
        if !candidate.is_dir() || candidate.extension().is_some() {
            // Skip *.xcodeproj and files.
            continue;
        }
        if candidate.join("Info.plist").exists() || candidate.join("Assets.xcassets").exists() {
            return Ok(candidate);
        }
        fallback.get_or_insert(candidate);
    }
    if let Some(directory) = fallback {
        return Ok(directory);
    }
    bail!(
        "{}",
        t("gen.no_app_folder").replace("{0}", &ios.display().to_string())
    )
}

fn ios_catalog(path: &Path) -> Result<PathBuf> {
    let app = ios_dir(path)?;
    let catalog = app.join("Assets.xcassets");
    if !catalog.exists() {
        bail!(
            "{}",
            t("gen.no_catalog").replace("{0}", &catalog.display().to_string())
        );
    }
    Ok(catalog)
}

fn ios_info(path: &Path) -> Result<PathBuf> {
    let app = ios_dir(path)?;
    let info = app.join("Info.plist");
    if !info.exists() {
        bail!(
            "{}",
            t("gen.no_manifest").replace("{0}", &info.display().to_string())
        );
    }
    Ok(info)
}

pub(crate) fn android_res(path: &Path) -> Result<PathBuf> {
    let res = path.join("android/app/src/main/res");
    if !res.exists() {
        bail!(
            "{}",
            t("gen.no_res").replace("{0}", &res.display().to_string())
        );
    }
    Ok(res)
}

fn android_manifest(path: &Path) -> Result<PathBuf> {
    let manifest = path.join("android/app/src/main/AndroidManifest.xml");
    if !manifest.exists() {
        bail!(
            "{}",
            t("gen.no_manifest").replace("{0}", &manifest.display().to_string())
        );
    }
    Ok(manifest)
}

fn ensure_color(res: &Path, name: &str, value: &str) -> Result<()> {
    let path = res.join("values/colors.xml");
    fs::create_dir_all(path.parent().unwrap())?;
    let mut text = if path.exists() {
        fs::read_to_string(&path)?
    } else {
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n</resources>\n".to_string()
    };
    if !text.contains(&format!("name=\"{name}\"")) {
        text = text.replacen(
            "</resources>",
            &format!("    <color name=\"{name}\">{value}</color>\n</resources>"),
            1,
        );
        fs::write(&path, text)?;
        println!("and  {} {}", name, path.display());
    }
    Ok(())
}

fn ensure_splash_theme(res: &Path, manifest_path: &Path) -> Result<()> {
    // A dedicated androidx splash theme is what makes the background cover the
    // whole window; the platform attributes alone only style the icon disc.
    let path = res.join("values/styles.xml");
    if !path.exists() {
        bail!(
            "{}",
            t("gen.no_res").replace("{0}", &path.display().to_string())
        );
    }
    let mut text = fs::read_to_string(&path)?;
    let legacy = Regex::new(r#"\s*<item name="android:windowSplashScreen[^>]*>[^<]*</item>"#)?;
    text = legacy.replace_all(&text, "").to_string();
    if !text.contains("NitroUISplashTheme") {
        text = text.replacen(
            "</resources>",
            r#"    <style name="NitroUISplashTheme" parent="Theme.SplashScreen">
        <item name="windowSplashScreenBackground">@color/splash_background</item>
        <item name="windowSplashScreenAnimatedIcon">@drawable/splash_mark</item>
        <item name="postSplashScreenTheme">@style/NitroUITheme</item>
    </style>
</resources>"#,
            1,
        );
        println!(
            "and  {}",
            t("gen.splash_theme").replace("{0}", &path.display().to_string())
        );
    }
    fs::write(&path, text)?;

    let mut manifest = fs::read_to_string(manifest_path)?;
    if !manifest.contains("NitroUISplashTheme") {
        let activity = Regex::new(r#"(<activity\s+android:name="\.MainActivity")"#)?;
        if !activity.is_match(&manifest) {
            bail!(
                "{}",
                t("gen.no_activity").replace("{0}", &manifest_path.display().to_string())
            );
        }
        manifest = activity
            .replace(&manifest, r#"$1 android:theme="@style/NitroUISplashTheme""#)
            .to_string();
        fs::write(manifest_path, &manifest)?;
        println!(
            "and  {}",
            t("gen.activity_theme").replace("{0}", &manifest_path.display().to_string())
        );
    }
    Ok(())
}
