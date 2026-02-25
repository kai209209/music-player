use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use lofty::prelude::*;
use lofty::file::TaggedFileExt;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(serde::Serialize)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub cover: Option<String>,
    pub lyrics: Option<String>,
    pub needs_conversion: Option<bool>,
    pub converted_path: Option<String>,
}

fn get_mime_type(pic: &lofty::picture::Picture) -> &'static str {
    match pic.mime_type() {
        Some(lofty::picture::MimeType::Jpeg) => "image/jpeg",
        Some(lofty::picture::MimeType::Png) => "image/png",
        Some(lofty::picture::MimeType::Gif) => "image/gif",
        Some(lofty::picture::MimeType::Bmp) => "image/bmp",
        _ => "image/jpeg",
    }
}

fn extract_lyrics_from_tag(tag: &lofty::tag::Tag) -> Option<String> {
    if let Some(item) = tag.get(&lofty::tag::ItemKey::Lyrics) {
        if let lofty::tag::ItemValue::Text(text) = item.value() {
            return Some(text.to_string());
        }
    }
    None
}

fn read_lrc_file(audio_path: &str) -> Option<String> {
    let path = Path::new(audio_path);
    let lrc_path = path.with_extension("lrc");
    
    if lrc_path.exists() {
        if let Ok(content) = fs::read_to_string(&lrc_path) {
            if !content.trim().is_empty() {
                return Some(content);
            }
        }
    }
    None
}

fn convert_ape_to_wav(ape_path: &str) -> Result<String, String> {
    let path = Path::new(ape_path);
    let stem = path.file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Invalid file path")?;
    
    let temp_dir = std::env::temp_dir();
    let wav_path = temp_dir.join(format!("{}_{}.wav", stem, uuid_simple()));
    let wav_path_str = wav_path.to_string_lossy().to_string();
    
    let output = Command::new("ffmpeg")
        .args([
            "-y",
            "-i", ape_path,
            "-acodec", "pcm_s16le",
            "-ar", "44100",
            "-ac", "2",
            &wav_path_str
        ])
        .output()
        .map_err(|e| format!("Failed to run ffmpeg: {}", e))?;
    
    if output.status.success() {
        Ok(wav_path_str)
    } else {
        let error = String::from_utf8_lossy(&output.stderr);
        Err(format!("FFmpeg conversion failed: {}", error))
    }
}

fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{:x}{:x}", duration.as_secs(), duration.subsec_nanos())
}

fn needs_conversion(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());
    
    matches!(ext.as_deref(), Some("ape"))
}

#[tauri::command]
fn get_audio_metadata(path: String) -> Result<AudioMetadata, String> {
    let tagged_file = lofty::read_from_path(&path)
        .map_err(|e| format!("Failed to read audio file: {}", e))?;

    let properties = tagged_file.properties();
    let duration = properties.duration().as_secs_f64();

    let tag = tagged_file.primary_tag()
        .or_else(|| tagged_file.first_tag());

    let (title, artist, album, lyrics) = if let Some(tag) = tag {
        let lyrics_from_tag = extract_lyrics_from_tag(tag);
        let lyrics_text = lyrics_from_tag.or_else(|| read_lrc_file(&path));
        (
            tag.title().map(|s| s.to_string()),
            tag.artist().map(|s| s.to_string()),
            tag.album().map(|s| s.to_string()),
            lyrics_text,
        )
    } else {
        let lyrics_text = read_lrc_file(&path);
        (None, None, None, lyrics_text)
    };

    let cover = if let Some(tag) = tag {
        tag.pictures().first().map(|pic| {
            let mime = get_mime_type(pic);
            format!("data:{};base64,{}", mime, BASE64.encode(pic.data()))
        })
    } else {
        None
    };

    let needs_ape_conversion = needs_conversion(&path);
    let converted = if needs_ape_conversion {
        match convert_ape_to_wav(&path) {
            Ok(wav_path) => Some(wav_path),
            Err(e) => {
                log::warn!("APE conversion failed: {}", e);
                None
            }
        }
    } else {
        None
    };

    Ok(AudioMetadata {
        title,
        artist,
        album,
        duration: Some(duration),
        cover,
        lyrics,
        needs_conversion: Some(needs_ape_conversion),
        converted_path: converted,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![get_audio_metadata])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
