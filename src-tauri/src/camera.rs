use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gstreamer::{self as gst, prelude::*};
use gstreamer_app::AppSink;

const START_TIMEOUT: Duration = Duration::from_secs(4);
const FRAME_TIMEOUT: Duration = Duration::from_secs(3);

pub struct Camera {
    pipeline: gst::Pipeline,
    sink: AppSink,
    latest: Option<(Instant, Vec<u8>)>,
}

impl Camera {
    pub fn open() -> Result<Self, String> {
        gst::init().map_err(|_| "Could not start GStreamer.".to_string())?;

        let devices = video_devices()?;
        if devices.is_empty() {
            return Err("No webcam found. Connect a camera and try again.".into());
        }

        let mut first_error = None;
        for device in devices {
            match Self::open_device(&device) {
                Ok(camera) => return Ok(camera),
                Err(error) => {
                    eprintln!("{}: {error}", device.display());
                    first_error.get_or_insert(error);
                }
            }
        }

        Err(first_error.unwrap_or_else(|| "Could not open the webcam.".into()))
    }

    fn open_device(device: &Path) -> Result<Self, String> {
        // UVC webcams often deliver complete JPEGs. Pass them through so
        // saving a photo keeps the camera's original detail and metadata.
        Self::open_pipeline(device, "image/jpeg").or_else(|_| {
            // Keep support for cameras that need a raw or decoded video path.
            Self::open_pipeline(device, "decodebin ! videoconvert ! jpegenc quality=93")
        })
    }

    fn open_pipeline(device: &Path, frame_format: &str) -> Result<Self, String> {
        // Keep one JPEG queued so a slow webview never falls behind the camera.
        let pipeline = gst::parse::launch(&format!(
            "v4l2src name=webcam ! {frame_format} ! \
             appsink name=frames max-buffers=1 drop=true sync=false wait-on-eos=false"
        ))
        .map_err(|error| format!("Could not load the camera plugins. {error}"))?
        .downcast::<gst::Pipeline>()
        .expect("multiple GStreamer elements form a pipeline");

        pipeline
            .by_name("webcam")
            .expect("pipeline contains webcam source")
            .set_property("device", device.to_string_lossy().as_ref());
        let sink = pipeline
            .by_name("frames")
            .and_downcast::<AppSink>()
            .expect("pipeline contains appsink");

        // Construct the owner before starting the pipeline so every error
        // path below closes the device through Drop.
        let mut camera = Self {
            pipeline,
            sink,
            latest: None,
        };
        if camera.pipeline.set_state(gst::State::Playing).is_err() {
            return Err(camera
                .stream_error()
                .unwrap_or_else(|| "Could not start the webcam. It may be in use.".into()));
        }

        let started = Instant::now();
        while started.elapsed() < START_TIMEOUT {
            if let Some(frame) = camera.pull_jpeg(gst::ClockTime::from_mseconds(80))? {
                camera.latest = Some((Instant::now(), frame));
                return Ok(camera);
            }
            if let Some(error) = camera.stream_error() {
                return Err(error);
            }
        }
        Err("The webcam opened but sent no frames. Reconnect it and try again.".into())
    }

    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, String> {
        if let Some(error) = self.stream_error() {
            return Err(error);
        }

        if let Some(frame) = self.pull_jpeg(gst::ClockTime::ZERO)? {
            self.latest = Some((Instant::now(), frame.clone()));
            return Ok(Some(frame));
        }

        self.photo_ref()?;
        Ok(None)
    }

    pub fn photo(&self) -> Result<Vec<u8>, String> {
        if let Some(error) = self.stream_error() {
            return Err(error);
        }
        Ok(self.photo_ref()?.to_vec())
    }

    fn photo_ref(&self) -> Result<&[u8], String> {
        match &self.latest {
            Some((seen_at, frame)) if seen_at.elapsed() < FRAME_TIMEOUT => Ok(frame),
            _ => Err("The webcam stopped sending frames. Reconnect it and try again.".into()),
        }
    }

    fn pull_jpeg(&self, timeout: gst::ClockTime) -> Result<Option<Vec<u8>>, String> {
        let Some(sample) = self.sink.try_pull_sample(timeout) else {
            return Ok(None);
        };
        let frame = sample
            .buffer()
            .and_then(|buffer| buffer.map_readable().ok())
            .ok_or("Could not read a frame from the webcam.")?;
        Ok(Some(frame.as_slice().to_vec()))
    }

    fn stream_error(&self) -> Option<String> {
        // Drain state-change messages too, so the bus stays bounded.
        for message in self.pipeline.bus()?.iter() {
            match message.view() {
                gst::MessageView::Error(error) => {
                    eprintln!("GStreamer: {} {:?}", error.error(), error.debug());
                    let error = error.error();
                    return Some(if error.matches(gst::ResourceError::Busy) {
                        "The webcam is in use. Close the other camera app and try again.".into()
                    } else if error.matches(gst::ResourceError::NotAuthorized) {
                        "Camera access was denied. Check your webcam permissions and try again."
                            .into()
                    } else {
                        format!("Could not read from the webcam. {}", error.message())
                    });
                }
                gst::MessageView::Eos(_) => {
                    return Some("The webcam disconnected. Reconnect it and try again.".into());
                }
                _ => {}
            }
        }
        None
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn video_devices() -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir("/dev").map_err(|error| format!("Could not find webcams. {error}"))?;
    let mut devices: Vec<_> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let index = name.to_str()?.strip_prefix("video")?.parse::<u32>().ok()?;
            Some((index, entry.path()))
        })
        .collect();

    // V4L2 exposes metadata nodes alongside capture nodes. Try in device
    // order and let the pipeline validate that a node can actually stream.
    devices.sort_by_key(|(index, _)| *index);
    Ok(devices.into_iter().map(|(_, path)| path).collect())
}
