mod camera;
mod photos;

use std::sync::Mutex;

use tauri::{AppHandle, Manager, RunEvent, State, ipc::Response};

use camera::Camera;

fn notify_error(error: &str) {
    let body = error.to_owned();
    // A notification daemon is optional. The command still returns the
    // error for the viewfinder or footer even if D-Bus is unavailable.
    tauri::async_runtime::spawn_blocking(move || {
        let _ = notify_rust::Notification::new()
            .appname("Camera")
            .summary("Camera")
            .body(&body)
            .icon("local.hyprland.camera")
            .hint(notify_rust::Hint::DesktopEntry(
                "local.hyprland.camera".into(),
            ))
            .show();
    });
}

#[derive(Default)]
struct CameraState(Mutex<Option<Camera>>);

#[tauri::command]
async fn start_camera(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let state = app.state::<CameraState>();
        let mut camera = state.0.lock().unwrap();

        // Retries share the same pipeline if the camera is already running.
        if camera.is_none() {
            *camera = Some(Camera::open()?);
        }
        Ok(())
    })
    .await
    .map_err(|_| "Could not start the camera.".to_string())?
    .inspect_err(|error| notify_error(error))
}

#[tauri::command]
fn preview(state: State<'_, CameraState>) -> Result<Response, String> {
    let mut camera = state.0.lock().unwrap();
    let result = camera.as_mut().ok_or("The camera is off.")?.next_frame();

    match result {
        Ok(frame) => Ok(Response::new(frame.unwrap_or_default())),
        Err(error) => {
            // Release the device before the UI offers to reconnect.
            *camera = None;
            notify_error(&error);
            Err(error)
        }
    }
}

#[tauri::command]
async fn take_photo(app: AppHandle) -> Result<String, String> {
    // Keep the lock out of the filesystem operation so preview can continue.
    let frame = {
        let state = app.state::<CameraState>();
        let camera = state.0.lock().unwrap();
        camera.as_ref().ok_or("The camera is off.")?.photo()?
    };
    let folder = photos::folder(&app).inspect_err(|error| notify_error(error))?;

    tauri::async_runtime::spawn_blocking(move || photos::save(&folder, &frame))
        .await
        .map_err(|_| "Could not save the photo.".to_string())?
        .inspect_err(|error| notify_error(error))
}

#[tauri::command]
async fn open_photos(app: AppHandle) -> Result<(), String> {
    let folder = photos::folder(&app).inspect_err(|error| notify_error(error))?;
    tauri::async_runtime::spawn_blocking(move || photos::open(&folder))
        .await
        .map_err(|_| "Could not open the photo folder.".to_string())?
        .inspect_err(|error| notify_error(error))
}

fn main() {
    tauri::Builder::default()
        .manage(CameraState::default())
        .invoke_handler(tauri::generate_handler![
            start_camera,
            preview,
            take_photo,
            open_photos
        ])
        .build(tauri::generate_context!())
        .expect("could not start the Camera app")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                // If the app closes during startup, the OS releases the device.
                if let Ok(mut camera) = app.state::<CameraState>().0.try_lock() {
                    *camera = None;
                }
            }
        });
}
