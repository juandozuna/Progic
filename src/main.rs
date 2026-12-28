#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
mod engine;
mod midi;
mod model;
mod session;

use model::Project;
use rfd::FileDialog;
use serde_json::{json, Value};
use session::{validate, Session};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{Manager, State};

type Result<T> = std::result::Result<T, String>;
struct Studio {
    session: Mutex<Session>,
    dirty: AtomicBool,
}
#[tauri::command]
fn dirty(studio: State<'_, Studio>, value: bool) {
    studio.dirty.store(value, Ordering::Release)
}

#[tauri::command]
async fn audio(
    studio: State<'_, Studio>,
    action: String,
    project: Option<Project>,
    beat: Option<f64>,
    pitch: Option<u8>,
    velocity: Option<f32>,
    instrument: Option<String>,
) -> Result<Value> {
    let mut s = studio.session.lock().map_err(|_| "Studio unavailable")?;
    let score = || {
        let p = project.ok_or("Missing project")?;
        validate(&p)?;
        Ok::<Project, String>(p)
    };
    match action.as_str() {
        "status" => return s.engine.status(),
        "play" => s.engine.play(score()?, beat.unwrap_or(0.))?,
        "update" => s.engine.update(score()?)?,
        "stop" => s.engine.stop()?,
        "preview" => s.engine.preview(
            instrument.unwrap_or_default(),
            pitch.unwrap_or(60),
            velocity.unwrap_or(0.7),
        )?,
        "record" => {
            let p = score()?;
            s.engine.record()?;
            if let Err(e) = s.engine.play(p, beat.unwrap_or(0.)) {
                let _ = s.engine.finish(&s.dir.path().join("interrupted.wav"));
                return Err(e);
            }
        }
        "finish" => {
            s.engine.stop()?;
            let a = s
                .engine
                .finish(&s.dir.path().join(format!("take-{}.wav", s.assets.len())))?;
            s.assets.insert(a.id.clone(), a.clone());
            return Ok(json!(a));
        }
        "new" => {
            s.engine.clear()?;
            *s = Session::new()?
        }
        _ => return Err("Unknown transport command".into()),
    }
    Ok(Value::Null)
}

#[tauri::command]
async fn file_action(
    app: tauri::AppHandle,
    action: String,
    project: Option<Project>,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let studio = app.state::<Studio>();
        let session = || {
            studio
                .session
                .lock()
                .map_err(|_| "Studio unavailable".to_string())
        };
        let choose = || FileDialog::new().add_filter("Progic project", &["progic"]);
        match action.as_str() {
            "open" => {
                let Some(path) = choose().pick_file() else {
                    return Ok(Value::Null);
                };
                let (next, p) = Session::open(&path)?;
                let payload = json!({"project":p,"assets":next.assets});
                *session()? = next;
                Ok(payload)
            }
            "import" => {
                let Some(paths) = FileDialog::new()
                    .add_filter(
                        "Audio or MIDI",
                        &[
                            "wav", "wave", "aif", "aiff", "flac", "ogg", "mp3", "m4a", "mid",
                            "midi",
                        ],
                    )
                    .pick_files()
                else {
                    return Ok(Value::Null);
                };
                let mut s = session()?;
                let mut data = Vec::new();
                for path in paths {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    let ext = path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase();
                    let size = path.metadata().map_err(|e| e.to_string())?.len();
                    if matches!(ext.as_str(), "mid" | "midi") {
                        if size > 16 * 1024 * 1024 {
                            return Err("MIDI file exceeds 16 MiB".into());
                        }
                        let tracks = midi::read(&std::fs::read(&path).map_err(|e| e.to_string())?)?;
                        data.push(json!({"tracks":tracks}));
                    } else {
                        if size > 1024 * 1024 * 1024 {
                            return Err("Audio source exceeds 1 GiB".into());
                        }
                        let copy = s
                            .dir
                            .path()
                            .join(format!("import-{}.{}", s.assets.len(), ext));
                        std::fs::copy(&path, &copy).map_err(|e| e.to_string())?;
                        let a = s.engine.load(&copy)?;
                        data.push(json!({"asset":a,"name":name}));
                        s.assets.insert(a.id.clone(), a);
                    }
                }
                Ok(json!(data))
            }
            "save" | "save_as" | "bounce" | "midi" => {
                let p = project.ok_or("Missing project")?;
                validate(&p)?;
                let name: String = p
                    .name
                    .chars()
                    .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
                    .take(80)
                    .collect();
                let name = if name.trim().is_empty() {
                    "Untitled"
                } else {
                    &name
                };
                let file = session()?.file.clone();
                let path = match action.as_str() {
                    "bounce" => FileDialog::new()
                        .add_filter("Stereo WAV", &["wav"])
                        .set_file_name(format!("{name}.wav"))
                        .save_file(),
                    "midi" => FileDialog::new()
                        .add_filter("MIDI File", &["mid"])
                        .set_file_name(format!("{name}.mid"))
                        .save_file(),
                    "save" if file.is_some() => file,
                    _ => choose().set_file_name(format!("{name}.progic")).save_file(),
                };
                let Some(path) = path else {
                    return Ok(Value::Null);
                };
                match action.as_str() {
                    "bounce" => session()?.engine.bounce(p, &path)?,
                    "midi" => midi::write(&p, &path)?,
                    _ => session()?.save(p, path)?,
                }
                Ok(json!(true))
            }
            _ => Err("Unknown file operation".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
/// Exercise the packaged webview, IPC serialization and offline render together.
/// A failed page load is caught by the timeout even if JS never starts.
#[tauri::command]
async fn studio_ready(app: tauri::AppHandle, project: Project) -> Result<()> {
    if !std::env::args().any(|s| s == "--check-studio") {
        return Ok(());
    }
    validate(&project)?;
    let session = Session::new()?;
    let path = session.dir.path().join("check.wav");
    session.engine.bounce(project, &path)?;
    let peak = session
        .engine
        .load(&path)?
        .peaks
        .into_iter()
        .fold(0.0f32, f32::max);
    if peak < 0.001 {
        return Err("No rendered output".into());
    }
    println!("Packaged studio ready, rendered peak {peak}");
    app.exit(0);
    Ok(())
}

fn main() {
    if std::env::args().any(|s| s == "--check-studio") {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(45));
            eprintln!("Studio did not initialize");
            std::process::exit(2);
        });
    }
    if std::env::args().any(|s| s == "--self-test") {
        session::self_test().expect("Offline studio test failed");
        println!("Progic self-test passed");
        return;
    }
    tauri::Builder::default()
        .manage(Studio {
            session: Mutex::new(Session::new().expect("Cannot create session")),
            dirty: AtomicBool::new(false),
        })
        .invoke_handler(tauri::generate_handler![
            audio,
            file_action,
            dirty,
            studio_ready
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<Studio>().dirty.load(Ordering::Acquire) {
                    api.prevent_close();
                    let w = window.clone();
                    std::thread::spawn(move || {
                        let choice = rfd::MessageDialog::new()
                            .set_title("Close Progic?")
                            .set_description("Unsaved changes and recordings will be lost.")
                            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                                "Discard".into(),
                                "Cancel".into(),
                            ))
                            .show();
                        if choice == rfd::MessageDialogResult::Custom("Discard".into())
                            || choice == rfd::MessageDialogResult::Ok
                        {
                            let _ = w.destroy();
                        }
                    });
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Unable to start Progic");
}
